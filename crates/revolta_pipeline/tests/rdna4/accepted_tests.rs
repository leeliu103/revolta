//! RDNA 4 kernels expected to complete and verify: each fixture kernel's symbolic outputs,
//! compared with `rdna4/success/<name>.out`. Every test reads a run's outputs only once the
//! graph check concludes `Verified`.

use crate::common;

use common::rdna4::{array, array_of};
use revolta_rdna4_analysis::ArrayKind;
use revolta_rdna4_analysis::OutputType::{F32, U32};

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
