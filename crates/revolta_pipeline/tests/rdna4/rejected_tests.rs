//! RDNA 4 kernels the analysis must reject, each with its expected lowering or execution error.

use crate::common;

use common::rdna4::array;
use revolta_rdna4_analysis::OutputType::F32;
use revolta_rdna4_analysis::{AnalysisResult, ArrayKind, EvalError, Terminal};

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
