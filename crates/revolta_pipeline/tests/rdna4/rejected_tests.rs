//! RDNA 4 kernels the analysis must reject, each with its expected execution error.

use crate::common;

use common::rdna4::{gemm_fp16_without, run_gemm_fp16};
use revolta_rdna4_analysis::{EvalError, InstrId, Terminal, WaveId};

// Test that the GEMM without the s_barrier_wait of either exchange is rejected: a wave that
// does not wait for the others loads an LDS word no wave has stored yet, with the first
// ds_load_b128 behind that barrier (instruction 213 or 388).
#[test]
fn gemm_fp16_loads_behind_an_unwaited_barrier_are_rejected() {
    for (exchange, wave, pc, address) in [(0, 0, 213, 0x40), (1, 7, 388, 0x4000)] {
        let run = run_gemm_fp16(&gemm_fp16_without(exchange, "s_barrier_wait -1"));
        let expected = Terminal::Aborted {
            wave: WaveId(wave),
            pc: InstrId(pc),
            error: EvalError::UninitializedLds { address },
        };
        assert_eq!(run.analysis.terminal, expected, "exchange {exchange}");
        assert!(
            run.analysis.symbolic_outputs.is_none(),
            "exchange {exchange}"
        );
    }
}
