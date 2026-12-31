//! Parse, instantiate, unfold, and check output footprints for specifications.

use std::cell::OnceCell;
use std::collections::{BTreeSet, HashMap};
use std::fmt;

use revolta_expr::SymbolicOutputs;
use revolta_expr::lower::Lowering;
use revolta_spec::{InstantiateErrorKind, OutputSpec, ParseError, SpecEnv, SpecError};

use crate::stores::StoredElements;

#[derive(Debug)]
pub enum InvalidSpec {
    Instantiate(InstantiateErrorKind),
    NoOutputs,
}

// Parsed specification instantiated at concrete dimensions.
#[derive(Debug)]
pub(crate) struct Spec {
    env: SpecEnv,
    outputs: Vec<OutputSpec>,
    pub(crate) arrays: Vec<String>,

    /// The elements written in each output array, found by the first check against them.
    footprint: OnceCell<Vec<(String, BTreeSet<u64>)>>,
}

pub(crate) enum SpecBuildError {
    Parse(ParseError),
    Invalid(InvalidSpec),
}

pub(crate) enum IndexCheckError {
    Spec(SpecError),
    Mismatch {
        array: String,
        unwritten: Vec<u64>,
        unexpected: Vec<u64>,
    },
}

impl Spec {
    pub(crate) fn parse(
        spec_text: &str,
        dims: &HashMap<String, u64>,
    ) -> Result<Self, SpecBuildError> {
        let parsed = revolta_spec::parse_spec(spec_text).map_err(SpecBuildError::Parse)?;
        let (env, outputs) = revolta_spec::instantiate(&parsed, dims)
            .map_err(|err| SpecBuildError::Invalid(InvalidSpec::Instantiate(err)))?;

        let arrays: Vec<String> = outputs.iter().map(|output| output.array.clone()).collect();
        if arrays.is_empty() {
            return Err(SpecBuildError::Invalid(InvalidSpec::NoOutputs));
        }

        Ok(Self {
            env,
            outputs,
            arrays,
            footprint: OnceCell::new(),
        })
    }

    /// Check that `kernel`, one workgroup of a launch, stores only elements the spec writes
    /// and, given the elements the `whole_launch` stored, that every such element is among
    /// them.
    pub(crate) fn verify_output_indices(
        &self,
        kernel: &SymbolicOutputs,
        whole_launch: Option<&StoredElements>,
    ) -> Result<(), IndexCheckError> {
        for (array_name, expected) in self.footprint().map_err(IndexCheckError::Spec)? {
            let written: BTreeSet<u64> = kernel
                .outputs
                .iter()
                .find(|(array, _)| array == array_name)
                .into_iter()
                .flat_map(|(_, elements)| elements.iter().map(|&(index, _)| index))
                .collect();
            let unexpected: Vec<u64> = written.difference(expected).copied().collect();

            let unwritten: Vec<u64> = whole_launch.map_or(Vec::new(), |stored| {
                let stored: BTreeSet<u64> = stored.indices(array_name).collect();
                expected.difference(&stored).copied().collect()
            });

            if !unwritten.is_empty() || !unexpected.is_empty() {
                return Err(IndexCheckError::Mismatch {
                    array: array_name.clone(),
                    unwritten,
                    unexpected,
                });
            }
        }

        Ok(())
    }

    fn footprint(&self) -> Result<&[(String, BTreeSet<u64>)], SpecError> {
        if let Some(footprint) = self.footprint.get() {
            return Ok(footprint);
        }

        let written = revolta_spec::footprint(&self.outputs, &self.env)?;
        let as_sets = written
            .into_iter()
            .map(|(array, indices)| (array, BTreeSet::from_iter(indices)));
        Ok(self.footprint.get_or_init(|| as_sets.collect()))
    }

    /// The spec at the elements `kernel` wrote.
    pub(crate) fn unfold_at(
        &self,
        kernel: &SymbolicOutputs,
        lowering: Lowering,
    ) -> Result<SymbolicOutputs, SpecError> {
        let written = kernel.outputs.iter().map(|(array, elements)| {
            let indices = elements.iter().map(|&(index, _)| index);
            (array.clone(), indices.collect())
        });
        let written: Vec<(String, Vec<u64>)> = written.collect();

        Ok(revolta_spec::unfold_at(&self.outputs, &self.env, &written)?.lower_as(lowering)?)
    }
}

impl fmt::Display for InvalidSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Instantiate(err) => write!(f, "{err}"),
            Self::NoOutputs => write!(f, "spec declares no output equations to check"),
        }
    }
}

impl std::error::Error for InvalidSpec {}
