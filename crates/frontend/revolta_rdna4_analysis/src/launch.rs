//! `Rdna4AnalysisConfig::from_launch`: the RDNA 4 keys of a JSON launch file (`revolta
//! verify-race --config FILE`), after `revolta_common::launch::LaunchFile` took the keys every
//! ISA shares (`description`, `kernel`, `spec`, `dims`).
//!
//! ```json
//! {
//!   "block": 64,
//!   "grid": [2, 1, 1],
//!   "dynamic_shared_bytes": 0,
//!   "arrays": [
//!     {"name": "a",   "kind": "in",  "dtype": "f32", "shape": [64]},
//!     {"name": "out", "kind": "out", "dtype": "f16", "shape": [64]}
//!   ],
//!   "params": [{"ptr": "a"}, {"ptr": "out"}, {"name": "n", "int": 64}]
//! }
//! ```
//!
//! Only `block`, the workgroup, is required. `grid` is a row of workgroups along X, each of
//! which is analyzed on its own: a kernel is handed only its workgroup's X, so workgroups that
//! differ in Y or Z would run alike. An array is `in` or `out`, its elements 32-bit words,
//! each output word read as an f32, or f16 values when its `dtype` is `f16`, laid out as
//! `revolta_common::launch` says. The parameters fill the argument buffer at `0x1000` as clang
//! lays out kernel arguments, each at the next offset aligned to its size: a 64-bit array base
//! (`ptr`), a 32-bit integer (`int`) or an f32 (`float`).

use revolta_common::launch::{self, ArrayKind as LaunchKind, Dims, ParamValue, PlacedArray};
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::analysis::Rdna4AnalysisConfig;
use crate::eval::{ArrayDef, ArrayKind, Element, WorkgroupLaunch};

/// Where the kernel argument buffer sits: below the first array a launch file lays out.
const KERNARG_ADDRESS: u64 = 0x1000;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLaunch {
    block: Dims,
    grid: Option<Dims>,
    #[serde(default)]
    dynamic_shared_bytes: u64,
    #[serde(default)]
    arrays: Vec<launch::Array>,
    #[serde(default)]
    params: Vec<launch::Param>,
}

impl Rdna4AnalysisConfig {
    /// The config of a launch file's RDNA 4 keys (see the module docs for the format).
    pub fn from_launch(launch: &Map<String, Value>) -> Result<Self, String> {
        let raw: RawLaunch = launch::parse_config(launch)?;

        let workgroup_size = raw.block.resolve("block")?;
        let grid_size = raw
            .grid
            .map_or(Ok((1, 1, 1)), |grid| grid.resolve("grid"))?;
        if !matches!(grid_size, (1.., 1, 1)) {
            return Err("`grid` must be one or more workgroups along X".to_string());
        }
        let dynamic_lds_bytes = u32::try_from(raw.dynamic_shared_bytes)
            .map_err(|_| "`dynamic_shared_bytes` does not fit 32 bits".to_string())?;

        let arrays: Vec<ArrayDef> = launch::lay_out(raw.arrays)?
            .into_iter()
            .map(array)
            .collect::<Result<_, _>>()?;

        let mut kernarg = Vec::new();
        for (position, value) in launch::resolve_params(raw.params)?.into_iter().enumerate() {
            let bytes =
                argument(&arrays, value).map_err(|e| format!("parameter {position}: {e}"))?;
            kernarg.resize(kernarg.len().next_multiple_of(bytes.len()), 0);
            kernarg.extend(bytes);
        }

        let launch = WorkgroupLaunch {
            kernarg_address: KERNARG_ADDRESS,
            workgroup_size,
            workgroup_id: (0, 0, 0),
            grid_size,
            dynamic_lds_bytes,
        };

        Ok(Rdna4AnalysisConfig {
            launch,
            kernarg,
            arrays,
        })
    }
}

fn array(array: PlacedArray) -> Result<ArrayDef, String> {
    let kind = match (array.kind, array.contents) {
        (LaunchKind::In, Some(_)) => {
            return Err(format!(
                "array '{}' has `contents`; RDNA 4 inputs are symbolic",
                array.name
            ));
        }
        (LaunchKind::In, None) => ArrayKind::Input,
        (LaunchKind::Out, _) => ArrayKind::Output,
        (LaunchKind::Inout | LaunchKind::Index, _) => {
            return Err(format!("array '{}' must be `in` or `out`", array.name));
        }
    };

    // Only the dtype says which 16-bit float a two-byte element is.
    let element = match (array.elem_width, array.dtype.as_deref()) {
        (4, _) => Element::Word,
        (2, Some("f16" | "fp16")) => Element::F16,
        (width, _) => {
            return Err(format!(
                "array '{}' has {width}-byte elements; RDNA 4 arrays hold 32-bit words or f16",
                array.name
            ));
        }
    };

    Ok(ArrayDef {
        name: array.name,
        base: array.base,
        len: array.len,
        kind,
        element,
    })
}

/// The bytes of one kernel argument: a 64-bit array base, a 32-bit integer or an f32.
fn argument(arrays: &[ArrayDef], value: ParamValue) -> Result<Vec<u8>, String> {
    match value {
        ParamValue::Ptr(name) => arrays
            .iter()
            .find(|array| array.name == name)
            .map(|array| array.base.to_le_bytes().to_vec())
            .ok_or_else(|| format!("`ptr` '{name}' names no array")),
        ParamValue::Int(value) => i32::try_from(value)
            .map(|value| value.to_le_bytes().to_vec())
            .map_err(|_| format!("`int` {value} does not fit a 32-bit argument")),
        ParamValue::Float(value) => {
            let single = value as f32;

            if f64::from(single) == value {
                Ok(single.to_le_bytes().to_vec())
            } else {
                Err(format!("`float` {value} is not exactly an f32"))
            }
        }
        ParamValue::Sym(name) => Err(format!(
            "`sym` '{name}' has no bytes: RDNA 4 kernel arguments are concrete"
        )),
        ParamValue::Struct(_) => Err("RDNA 4 kernels take no `struct` parameters".into()),
    }
}

#[cfg(test)]
mod tests {
    use revolta_common::launch::LaunchFile;

    use super::*;

    fn config(text: &str) -> Result<Rdna4AnalysisConfig, String> {
        Rdna4AnalysisConfig::from_launch(&LaunchFile::from_json(text)?.config)
    }

    #[test]
    fn reads_the_documented_example() {
        let config = config(
            r#"{"kernel": "k", "block": 64, "grid": [2], "dynamic_shared_bytes": 32768,
                "arrays": [
                    {"name": "a", "kind": "in", "dtype": "f32", "shape": [64]},
                    {"name": "out", "kind": "out", "dtype": "f16", "shape": [64]}
                ],
                "params": [{"ptr": "a"}, {"int": 64}, {"ptr": "out"}, {"float": 0.5}]}"#,
        )
        .unwrap();

        assert_eq!(config.launch.workgroup_size, (64, 1, 1));
        assert_eq!(config.launch.grid_size, (2, 1, 1));
        assert_eq!(config.launch.dynamic_lds_bytes, 32768);
        assert_eq!(config.arrays[1].kind, ArrayKind::Output);
        assert_eq!(config.arrays[1].element, Element::F16);

        let mut expected = config.arrays[0].base.to_le_bytes().to_vec();
        expected.extend(64i32.to_le_bytes());
        expected.extend([0; 4]);
        expected.extend(config.arrays[1].base.to_le_bytes());
        expected.extend(0.5f32.to_le_bytes());
        assert_eq!(config.kernarg, expected);

        let error = |text: &str| super::tests::config(text).unwrap_err();

        assert!(error(r#"{"block": 64, "globals": {"G": 1}}"#).contains("unknown field `globals`"));
        assert!(
            error(r#"{"block": 64, "arrays": [{"name": "a", "kind": "inout", "dtype": "f32", "len": 1}]}"#)
                .contains("array 'a' must be `in` or `out`")
        );
        assert!(
            error(r#"{"block": 64, "arrays": [{"name": "a", "kind": "in", "dtype": "bf16", "len": 1}]}"#)
                .contains("array 'a' has 2-byte elements; RDNA 4 arrays hold 32-bit words or f16")
        );
        assert!(
            error(r#"{"block": 64, "params": [{"sym": "alpha"}]}"#)
                .contains("parameter 0: `sym` 'alpha' has no bytes")
        );
        for grid in ["[0]", "[2, 2]", "[2, 1, 2]"] {
            let launch = format!(r#"{{"block": 64, "grid": {grid}}}"#);
            assert!(error(&launch).contains("`grid` must be one or more workgroups along X"));
        }
    }
}
