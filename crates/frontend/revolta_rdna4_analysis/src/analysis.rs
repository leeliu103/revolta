//! The analysis stage: one execution of a selected workgroup of one kernel, and how it ended.

use std::fmt;

use revolta_expr::FullOutputs;

use crate::eval::{ArrayDef, EvalError, Interpreter, Terminal, WorkgroupLaunch};
use crate::frontend::ast::Kernel;
use crate::lower::{LowerError, lower_kernel};

/// Errors that prevent the execution from starting at all.
#[derive(Debug)]
pub enum AnalysisError {
    Lower(LowerError),
    Eval(EvalError),
}

impl fmt::Display for AnalysisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Lower(e) => write!(f, "lowering failed: {e}"),
            Self::Eval(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for AnalysisError {}

impl From<LowerError> for AnalysisError {
    fn from(e: LowerError) -> Self {
        Self::Lower(e)
    }
}

impl From<EvalError> for AnalysisError {
    fn from(e: EvalError) -> Self {
        Self::Eval(e)
    }
}

/// The analysis stage's result.
#[derive(Debug)]
pub struct AnalysisResult {
    pub terminal: Terminal,
    /// Written output values; absent if execution aborted.
    pub symbolic_outputs: Option<FullOutputs>,
}

/// What one analysis of a kernel runs under: the workgroup launch, the argument buffer at
/// `launch.kernarg_address` and the arrays in global memory.
#[derive(Debug, Clone)]
pub struct Rdna4AnalysisConfig {
    pub launch: WorkgroupLaunch,
    pub kernarg: Vec<u8>,
    pub arrays: Vec<ArrayDef>,
}

/// Lower `kernel` and run the selected workgroup under `launch`, with `kernarg` at
/// `launch.kernarg_address` and `arrays` in global memory.
pub fn analyze(
    kernel: &Kernel,
    launch: &WorkgroupLaunch,
    kernarg: &[u8],
    arrays: &[ArrayDef],
) -> Result<AnalysisResult, AnalysisError> {
    let lowered = lower_kernel(kernel)?;
    let mut interp = Interpreter::new(&lowered, launch, kernarg, arrays)?;
    let terminal = interp.run(&lowered);

    let symbolic_outputs = match terminal {
        Terminal::Completed => Some(interp.finish()),
        Terminal::Aborted { .. } => None,
    };
    Ok(AnalysisResult {
        terminal,
        symbolic_outputs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::ArrayKind;
    use crate::frontend::parse::parse_kernel;

    const COPY: &str = include_str!("../../../revolta_pipeline/tests/rdna4/success/copy.s");

    const LAUNCH: WorkgroupLaunch = WorkgroupLaunch {
        kernarg_address: 0x1000,
        workgroup_size: (64, 1, 1),
        workgroup_id: (0, 0, 0),
        grid_size: (1, 1, 1),
    };

    /// The copy kernel's arguments: the addresses of `in`, 0x2000, and of `out`, 0x3000.
    const KERNARG: [u8; 16] = [0, 0x20, 0, 0, 0, 0, 0, 0, 0, 0x30, 0, 0, 0, 0, 0, 0];

    fn arrays(out_base: u64) -> [ArrayDef; 2] {
        let array = |name: &str, base, kind| ArrayDef {
            name: name.into(),
            base,
            len: 64,
            kind,
        };
        [
            array("in", 0x2000, ArrayKind::Input),
            array("out", out_base, ArrayKind::Output),
        ]
    }

    fn analyze_copy(source: &str, out_base: u64) -> Result<AnalysisResult, AnalysisError> {
        let kernel = parse_kernel(source, "copy").unwrap();
        analyze(&kernel, &LAUNCH, &KERNARG, &arrays(out_base))
    }

    #[test]
    fn analyzes_the_copy_kernel() {
        let result = analyze_copy(COPY, 0x3000).unwrap();
        let outputs = result
            .symbolic_outputs
            .expect("a completed run has outputs");
        let [(name, elements)] = outputs.outputs.as_slice() else {
            panic!("expected one output array");
        };

        let printed = |&(index, value)| (index, outputs.arena.display_expr(value));
        let printed: Vec<_> = elements.iter().map(printed).collect();
        let expected: Vec<_> = (0..64).map(|i| (i, format!("in[{i}]"))).collect();

        assert_eq!(result.terminal, Terminal::Completed);
        assert_eq!((name.as_str(), printed), ("out", expected));
    }

    #[test]
    fn an_aborted_run_has_no_outputs() {
        let without_wait = COPY.replace("s_wait_loadcnt 0x0", "");
        let result = analyze_copy(&without_wait, 0x3000).unwrap();

        assert!(matches!(result.terminal, Terminal::Aborted { .. }));
        assert!(result.symbolic_outputs.is_none());
    }

    #[test]
    fn reports_what_prevents_the_run_from_starting() {
        let other_target = COPY.replace("gfx1201", "gfx950");
        let unlowered = analyze_copy(&other_target, 0x3000).unwrap_err();
        assert!(matches!(unlowered, AnalysisError::Lower(_)));

        // The output array overlaps the input array.
        let unlaunched = analyze_copy(COPY, 0x2080).unwrap_err();
        assert!(matches!(unlaunched, AnalysisError::Eval(_)));
    }
}
