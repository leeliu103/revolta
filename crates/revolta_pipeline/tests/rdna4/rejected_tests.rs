//! RDNA 4 kernels the analysis must reject: invalid launches and values it does not model, each
//! with its expected lowering or execution error.

use crate::common;

use common::rdna4::{array, array_of};
use revolta_rdna4_analysis::OutputType::{F32, U32};
use revolta_rdna4_analysis::frontend::parse::parse_kernel;
use revolta_rdna4_analysis::{
    AnalysisError, AnalysisResult, ArrayKind, EvalError, Terminal, WorkgroupLaunch, analyze,
};

// Test rejection of empty grids and selected workgroups outside the grid.
#[test]
fn invalid_workgroup_launches_are_rejected() {
    let kernel = parse_kernel(include_str!("success/workgroup_ids.s"), "workgroup_xyz").unwrap();
    let out = array_of("out", 0x10000, 192, ArrayKind::Output(U32));
    for (grid_size, workgroup_id) in [
        ((0, 1, 1), (0, 0, 0)),
        ((1, 0, 1), (0, 0, 0)),
        ((1, 1, 0), (0, 0, 0)),
        ((3, 4, 6), (3, 0, 0)),
        ((3, 4, 6), (0, 4, 0)),
        ((3, 4, 6), (0, 0, 6)),
    ] {
        let launch = WorkgroupLaunch {
            kernarg_address: 0x1000,
            workgroup_size: (64, 1, 1),
            workgroup_id,
            grid_size,
        };
        let result = analyze(
            &kernel,
            &launch,
            &out.base.to_le_bytes(),
            std::slice::from_ref(&out),
        );
        assert!(
            matches!(result, Err(AnalysisError::Eval(EvalError::Launch { .. }))),
            "expected launch rejection for grid {grid_size:?}, workgroup {workgroup_id:?}"
        );
    }
}

// Test that storing a NaN bit pattern to a float output aborts instead of exporting a real value.
#[test]
fn nan_float_outputs_are_rejected() {
    let arrays = [array("out", 0x10000, ArrayKind::Output(F32))];
    common::rdna4::check_rejected_kernel(
        "success/output_constants",
        "nan_output",
        &arrays,
        |result| {
            matches!(
                result,
                Ok(AnalysisResult {
                    terminal: Terminal::Aborted {
                        error: EvalError::InvalidFloatOutput { address: 0x10000 },
                        ..
                    },
                    symbolic_outputs: None,
                    ..
                })
            )
        },
    );
}
