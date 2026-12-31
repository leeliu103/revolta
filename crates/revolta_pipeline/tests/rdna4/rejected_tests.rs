//! RDNA 4 kernels the analysis must reject, each with its expected execution error.

use crate::common;

use common::rdna4::{copy_launch, gemm_fp16_without, run_gemm_fp16};
use revolta_pipeline::{PipelineError, WorkgroupsAnalyzed, verify_race};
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

// Test that a launch is rejected at its first workgroup that aborts: with the words of two
// workgroups in each array, the third of four workgroups loads the word behind `in`, which
// a launch file places at 0x10000.
#[test]
fn copy_grid_workgroup_beyond_its_arrays_is_rejected() {
    let error = verify_race(&copy_launch("success/copy_grid", 4, 128)).unwrap_err();
    let PipelineError::GraphCheckFailed(kernel) = error else {
        panic!("expected a graph check failure, got {error}");
    };

    let until_third = WorkgroupsAnalyzed {
        analyzed: 3,
        total: 4,
    };
    assert_eq!(kernel.workgroups, until_third);
    let abort = "wave 0 aborted at instruction 7 (global_load_b32): 4-byte read at 0x10200 is \
                 not an element of an input array";
    assert_eq!(kernel.outputs.unwrap_err(), abort);
}
