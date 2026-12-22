//! RDNA 4 kernels expected to complete and verify: each fixture kernel's symbolic outputs,
//! compared with `rdna4/success/<name>.out`. Every test reads a run's outputs only once the
//! graph check concludes `Verified`.

use crate::common;

use common::rdna4::array;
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
