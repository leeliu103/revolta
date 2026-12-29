//! RDNA 4 kernels expected to complete and verify: each fixture kernel's symbolic outputs,
//! compared with `rdna4/success/<name>.out`. Every test reads a run's outputs only once the
//! graph check concludes `Verified`.

use crate::common;

use common::rdna4::{
    Rdna4Checked, array, array_of, check_rdna4, check_rdna4_launch, rdna4_fixture,
};
use revolta_rdna4_analysis::OutputType::{F32, U32};
use revolta_rdna4_analysis::frontend::ast::Operand;
use revolta_rdna4_analysis::frontend::parse::parse_kernel;
use revolta_rdna4_analysis::{
    ArrayDef, ArrayKind, Element, EvalError, InstrId, Terminal, Vgpr, WaveId, WorkgroupLaunch,
};

// Test nonzero X/Y/Z coordinates in every lane. `workgroup_y` does not enable Z, so LLVM
// stores all of ttmp7 as its Y: Y plus 65536 Z on gfx1201, here 3 + 65536 * 5.
#[test]
fn workgroup_ids_arrive_in_ttmp9_and_ttmp7() {
    let cases: [(&str, &[u32]); 5] = [
        ("workgroup_x", &[2]),
        ("workgroup_y", &[327683]),
        ("workgroup_z", &[5]),
        ("workgroup_xyz", &[2, 3, 5]),
        ("workgroup_xyz_user_sgprs", &[2, 3, 5]),
    ];
    for (name, expected) in cases {
        let actual = run_workgroup_id_kernel(name).verified_outputs();
        assert_eq!(actual.outputs.len(), 1);
        let (array, elements) = &actual.outputs[0];
        assert_eq!(array, "out");
        assert_eq!(elements.len(), expected.len() * 64);

        // Each coordinate must reach all 64 lanes, with no missing or extra stores.
        for (i, &(index, value)) in elements.iter().enumerate() {
            assert_eq!(index, i as u64);
            assert_eq!(
                actual.arena.as_int_const(value),
                Some(i64::from(expected[i / 64])),
                "{name}[{index}]"
            );
        }
    }
}

// Test that graph metadata records the full launch grid.
#[test]
fn workgroup_graph_records_launch_grid() {
    let run = run_workgroup_id_kernel("workgroup_xyz");
    assert_eq!(run.analysis.graph.provenance().grid_dim, (3, 4, 6));
}

/// Run a coordinate fixture in workgroup (2, 3, 5) with room for all three coordinates per lane,
/// and check its graph.
fn run_workgroup_id_kernel(name: &str) -> Rdna4Checked {
    let launch = WorkgroupLaunch {
        kernarg_address: 0x1000,
        workgroup_size: (64, 1, 1),
        workgroup_id: (2, 3, 5),
        grid_size: (3, 4, 6),
    };
    let out = array_of("out", 0x10000, 3 * 64, ArrayKind::Output(U32));
    let run = check_rdna4_launch(
        "success/workgroup_ids.s",
        rdna4_fixture!("success/workgroup_ids"),
        name,
        &launch,
        &out.base.to_le_bytes(),
        std::slice::from_ref(&out),
    );
    assert_eq!(run.analysis.terminal, Terminal::Completed, "{name}");
    run
}

#[test]
fn the_copy_kernel_writes_its_expected_outputs() {
    common::rdna4::check_run(
        "success/copy",
        &[
            array("in", 0x10000, ArrayKind::Input),
            array("out", 0x20000, ArrayKind::Output(F32)),
        ],
    );
}

#[test]
fn the_add_kernel_writes_its_expected_outputs() {
    common::rdna4::check_run(
        "success/add",
        &[
            array("a", 0x10000, ArrayKind::Input),
            array("b", 0x20000, ArrayKind::Input),
            array("out", 0x30000, ArrayKind::Output(F32)),
        ],
    );
}

#[test]
fn the_relu_kernel_writes_its_expected_outputs() {
    common::rdna4::check_run(
        "success/relu",
        &[
            array("a", 0x10000, ArrayKind::Input),
            array("out", 0x20000, ArrayKind::Output(F32)),
        ],
    );
}

// Test that each element of an 8 x 8 matrix is written to its transposed position.
#[test]
fn the_transpose_kernel_writes_its_expected_outputs() {
    common::rdna4::check_run(
        "success/transpose",
        &[
            array("a", 0x10000, ArrayKind::Input),
            array("out", 0x20000, ArrayKind::Output(F32)),
        ],
    );
}

// Test that the same stored bits become real constants in float outputs and words in integer outputs.
#[test]
fn constant_outputs_follow_their_declared_types() {
    common::rdna4::check_run(
        "success/output_constants",
        &[
            array("floats", 0x10000, ArrayKind::Output(F32)),
            array("words", 0x20000, ArrayKind::Output(U32)),
        ],
    );
}

// Test that each output sums 25 adjacent input values weighted by the shared filter.
#[test]
fn the_convolution_1d_kernel_writes_its_expected_outputs() {
    common::rdna4::check_run(
        "success/convolution_1d",
        &[
            array_of("input", 0x10000, 64 + 25 - 1, ArrayKind::Input),
            array_of("filter", 0x20000, 25, ArrayKind::Input),
            array("output", 0x30000, ArrayKind::Output(F32)),
        ],
    );
}

// Test that each output of the 8 x 8 image sums its 3 x 3 window of the 10 x 10 input,
// weighted by the shared filter.
#[test]
fn the_convolution_2d_kernel_writes_its_expected_outputs() {
    common::rdna4::check_run(
        "success/convolution_2d",
        &[
            array_of("input", 0x10000, 10 * 10, ArrayKind::Input),
            array_of("filter", 0x20000, 3 * 3, ArrayKind::Input),
            array("output", 0x30000, ArrayKind::Output(F32)),
        ],
    );
}

/// The elements of each 8 x 8 matrix; work-item `i` computes element `i` of the product.
const MATMUL_ELEMENTS: u32 = 8 * 8;

#[test]
fn the_matmul_kernel_writes_its_expected_outputs() {
    let len = u64::from(MATMUL_ELEMENTS);
    common::rdna4::check_run_on(
        "success/matmul",
        MATMUL_ELEMENTS,
        &[
            array_of("a", 0x10000, len, ArrayKind::Input),
            array_of("b", 0x20000, len, ArrayKind::Input),
            array_of("c", 0x30000, len, ArrayKind::Output(F32)),
        ],
    );
}

// Test that LLVM's denormal-safe exp2, which shifts small inputs by 64 and scales the result back
// by a selected exponent, is exp2 of the input over the reals.
#[test]
fn the_exp2_range_kernel_writes_its_expected_outputs() {
    common::rdna4::check_run(
        "success/exp2_range",
        &[
            array("a", 0x10000, ArrayKind::Input),
            array("out", 0x20000, ArrayKind::Output(F32)),
        ],
    );
}

// Test integer word comparisons of symbolic f32 values, which hold exactly when the reals are
// equal, against the expected outputs in word_compare_ops.out.
#[test]
fn the_word_compare_ops_kernel_writes_its_expected_outputs() {
    common::rdna4::check_run(
        "success/word_compare_ops",
        &[
            array("a", 0x10000, ArrayKind::Input),
            array("b", 0x20000, ArrayKind::Input),
            array_of("out", 0x30000, 4 * 64, ArrayKind::Output(F32)),
        ],
    );
}

// Test the conversions between f32 and 32-bit integers in both signednesses: words with the
// sign bit set, from a VGPR and an SGPR, and floats that truncate toward zero or clamp at each
// bound of the result's range.
#[test]
fn the_convert_ops_kernel_writes_its_expected_outputs() {
    common::rdna4::check_run(
        "success/convert_ops",
        &[
            array_of("floats", 0x10000, 64 * 4, ArrayKind::Output(F32)),
            array_of("words", 0x20000, 64 * 4, ArrayKind::Output(U32)),
        ],
    );
}

// Test eight independent 16-element softmax rows across four waves.
#[test]
fn the_softmax_kernel_writes_its_expected_outputs() {
    common::rdna4::check_run_on(
        "success/softmax",
        128,
        &[
            array_of("input", 0x10000, 128, ArrayKind::Input),
            array_of("output", 0x20000, 128, ArrayKind::Output(F32)),
        ],
    );
}

#[test]
fn the_sigmoid_kernel_writes_its_expected_outputs() {
    common::rdna4::check_run(
        "success/sigmoid",
        &[
            array("a", 0x10000, ArrayKind::Input),
            array("out", 0x20000, ArrayKind::Output(F32)),
        ],
    );
}

// Test `off` addresses: a global load through a VGPR address pair with a negative offset reads
// each lane's input element, and a buffer load without a lane offset reads input[3] everywhere.
#[test]
fn the_off_addresses_kernel_writes_its_expected_outputs() {
    common::rdna4::check_run(
        "success/off_addresses",
        &[
            array("input", 0x10000, ArrayKind::Input),
            array_of("out", 0x20000, 128, ArrayKind::Output(F32)),
        ],
    );
}

/// Each work-item writes integer and float results to separate rows of 64 elements.
const BIT_OPS_ROW: u64 = 64;

// Test concrete bit operations, including NOT in both encodings, and symbolic float arithmetic
// against independently calculated outputs for all 64 lanes.
#[test]
fn the_bit_ops_kernel_writes_its_expected_outputs() {
    common::rdna4::check_run(
        "success/bit_ops",
        &[
            array_of("a", 0x10000, 2 * 64, ArrayKind::Input),
            array("b", 0x20000, ArrayKind::Input),
            array_of("out", 0x30000, 64 * BIT_OPS_ROW, ArrayKind::Output(U32)),
            array_of(
                "float_out",
                0x40000,
                64 * BIT_OPS_ROW,
                ArrayKind::Output(F32),
            ),
        ],
    );
}

// Test signed arithmetic, comparisons of 64-bit values with equal low words,
// and a two-iteration scalar loop.
#[test]
fn the_scalar_ops_kernel_writes_its_expected_outputs() {
    let out = 0x10000_u64;
    let mut kernarg = out.to_le_bytes().to_vec();
    for value in [-(1_i32 << 30), -8] {
        kernarg.extend(value.to_le_bytes());
    }
    // The OR is 3 << 32; x and y differ only in their high words.
    for value in [1_u64 << 32, 2_u64 << 32, 3_u64 << 32] {
        kernarg.extend(value.to_le_bytes());
    }
    kernarg.extend(2_i32.to_le_bytes());
    common::rdna4::check_run_kernel(
        "success/scalar_ops",
        "scalar_ops",
        64,
        &kernarg,
        &[array_of("out", out, 64 * 8, ArrayKind::Output(U32))],
    );
}

/// Launch the scalar fixture with concrete arithmetic operands, comparison
/// words and loop count, and check its graph.
fn run_scalar_ops(signed: [i32; 2], words: [u64; 3], count: i32) -> Rdna4Checked {
    let out = 0x10000_u64;
    let mut kernarg = out.to_le_bytes().to_vec();
    for value in signed {
        kernarg.extend(value.to_le_bytes());
    }
    for value in words {
        kernarg.extend(value.to_le_bytes());
    }
    kernarg.extend(count.to_le_bytes());
    check_rdna4(
        "success/scalar_ops.s",
        rdna4_fixture!("success/scalar_ops"),
        "scalar_ops",
        64,
        &kernarg,
        &[array_of("out", out, 64 * 8, ArrayKind::Output(U32))],
    )
}

/// Check all six written words in every lane's row of a verified run, with no extra output
/// elements.
fn assert_scalar_rows(run: Rdna4Checked, expected: [u32; 6]) {
    let outputs = run.verified_outputs();
    assert_eq!(outputs.outputs.len(), 1);
    assert_eq!(outputs.outputs[0].0, "out");
    assert_eq!(outputs.outputs[0].1.len(), 64 * 6);
    for lane in 0..64 {
        for (column, word) in expected.iter().enumerate() {
            let index = lane * 8 + column as u64;
            let actual = outputs
                .element("out", index)
                .and_then(|id| outputs.arena.as_int_const(id));
            assert_eq!(actual, Some(i64::from(*word)), "out[{index}]");
        }
    }
}

// Test arithmetic boundaries, 64-bit comparisons and loop counts. The zero comparison
// adds one to the loop result only when x is zero, exercising both branch outcomes.
#[test]
fn scalar_ops_handles_boundary_arguments() {
    let kernel = parse_kernel(include_str!("success/scalar_ops.s"), "scalar_ops").unwrap();
    // Require the compiled fixture to retain both instruction forms under test.
    assert!(kernel.instructions.iter().any(|instr| {
        instr.opcode == "s_cmp_eq_u64" && instr.operands.last() == Some(&Operand::Imm(0))
    }));
    assert!(
        kernel
            .instructions
            .iter()
            .any(|instr| instr.opcode == "s_cbranch_scc0")
    );
    for (signed, words, count, expected) in [
        // Zero OR differs from a word with a nonzero high half; x = 0 adds one to the loop result.
        (
            [i32::MIN, -1],
            [0, 0, 1 << 32],
            1,
            [0, u32::MAX, 1, 0, 1, 27],
        ),
        // Equal full-width words and three iterations of the recurrence.
        (
            [i32::MAX, i32::MAX],
            [0x8000_0001_0000_0001; 3],
            3,
            [0x3fff_ffff, 0xc000_0000, i32::MAX as u32, 1, 1, 480_266],
        ),
        // Equal signed maximum operands; comparison words differ only in
        // their low halves.
        (
            [-8, 8],
            [0x1_0000_0001, 0x1_0000_0002, 0x1_0000_0003],
            2,
            [u32::MAX, 0, 0xffff_fff8, 1, 0, 693],
        ),
    ] {
        assert_scalar_rows(run_scalar_ops(signed, words, count), expected);
    }
}

// Test the scalar ALU results and the SCC each one leaves, every scalar comparison in both
// operand orders, bit comparisons, branches on VCC and EXEC, and 64-bit literal sources.
#[test]
fn the_scalar_alu_ops_kernel_writes_its_expected_outputs() {
    let out = 0x10000_u64;
    let mut kernarg = out.to_le_bytes().to_vec();
    // Two operands whose signed and unsigned orders differ, then two shift counts and bit indices.
    for value in [0xf0f0_f00f_u32, 0x1234_5678, 36, 32] {
        kernarg.extend(value.to_le_bytes());
    }
    for value in [0xf0f0_f0f0_0000_ffff_u64, 0x0ff0_0ff0_1234_5678] {
        kernarg.extend(value.to_le_bytes());
    }
    common::rdna4::check_run_kernel(
        "success/scalar_alu_ops",
        "scalar_alu_ops",
        64,
        &kernarg,
        &[array_of("out", out, 64 * 128, ArrayKind::Output(U32))],
    );
}

// Test that dscnt 1 completes every DS instruction in flight but the last, writes included, and
// that it does not count a scalar load in flight: the read issued after one stays pending.
#[test]
fn a_partial_ds_wait_completes_all_but_the_last_instructions() {
    let arrays = [
        array("input", 0x10000, ArrayKind::Input),
        array("output", 0x20000, ArrayKind::Output(F32)),
    ];
    let kernarg: Vec<u8> = arrays.iter().flat_map(|a| a.base.to_le_bytes()).collect();
    common::rdna4::check_run_kernel("success/lgkm_wait", "partial_wait", 64, &kernarg, &arrays);

    let expected = Terminal::Aborted {
        wave: WaveId(0),
        pc: InstrId(9),
        error: EvalError::PendingVgpr {
            lane: 0,
            reg: Vgpr(3),
        },
    };
    let kernel = "partial_wait_with_scalar_load";
    common::rdna4::check_rejected_kernel("success/lgkm_wait", kernel, &arrays, |result| {
        result.as_ref().is_ok_and(|run| run.terminal == expected)
    });
}

// Test a workgroup of 64 KiB of LDS, all that RDNA 4 allows: each lane reads back its neighbor's
// word from the end of it.
#[test]
fn the_large_lds_kernel_writes_its_expected_outputs() {
    common::rdna4::check_run(
        "success/large_lds",
        &[array("out", 0x10000, ArrayKind::Output(U32))],
    );
}

// Test that selects clamping against a constant are the max or min of their sources, against
// the expected outputs in clamp_ops.out.
#[test]
fn the_clamp_ops_kernel_writes_its_expected_outputs() {
    common::rdna4::check_run(
        "success/clamp_ops",
        &[
            array("a", 0x10000, ArrayKind::Input),
            array_of("out", 0x20000, 4 * 64, ArrayKind::Output(F32)),
        ],
    );
}

// Test 16-bit buffer loads and stores of bf16 elements, either half of a word: the kernel
// reverses its input against the expected outputs in bf16_buffer.out.
#[test]
fn the_bf16_buffer_kernel_writes_its_expected_outputs() {
    let bf16 = |name: &str, base, kind| ArrayDef {
        element: Element::Bf16,
        ..array(name, base, kind)
    };
    common::rdna4::check_run(
        "success/bf16_buffer",
        &[
            bf16("a", 0x10000, ArrayKind::Input),
            bf16("out", 0x20000, ArrayKind::Output(F32)),
        ],
    );
}

// Test that each f32 comparison keeps its symbolic predicate per lane in an SGPR mask,
// so a select on that mask reads as `(a op b) ? b : a`.
#[test]
fn the_compare_ops_kernel_writes_its_expected_outputs() {
    common::rdna4::check_run(
        "success/compare_ops",
        &[
            array("a", 0x10000, ArrayKind::Input),
            array("b", 0x20000, ArrayKind::Input),
            array_of("out", 0x30000, 64 * 12, ArrayKind::Output(F32)),
            array_of("out_e32", 0x40000, 64 * 12, ArrayKind::Output(F32)),
        ],
    );
}

// Test every 64-bit integer comparison in its e32 and e64 encodings across lanes whose values
// are below, equal to and above zero.
#[test]
fn the_compare64_ops_kernel_writes_its_expected_outputs() {
    common::rdna4::check_run(
        "success/compare64_ops",
        &[array_of("out", 0x10000, 64 * 32, ArrayKind::Output(U32))],
    );
}
