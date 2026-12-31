//! RDNA 4 kernels expected to complete and verify: each fixture kernel's symbolic outputs,
//! compared with `rdna4/success/<name>.out`, and launches of several workgroups through the
//! pipeline. Every test reads a run's outputs only once the graph check concludes `Verified`.

use crate::common;

use common::rdna4::{array, copy_launch};
use revolta_pipeline::{WorkgroupsAnalyzed, verify_race};
use revolta_rdna4_analysis::ArrayKind;

#[test]
fn the_copy_kernel_writes_its_expected_outputs() {
    common::rdna4::check_run(
        "success/copy",
        &[
            array("in", 0x10000, ArrayKind::Input),
            array("out", 0x20000, ArrayKind::Output),
        ],
    );
}

// Test that every workgroup of a launch is analyzed: each of the three copies its own 64 words,
// and the outputs returned are those of the last one.
#[test]
fn the_copy_grid_kernel_verifies_on_every_workgroup() {
    let analyzed = verify_race(&copy_launch("success/copy_grid", 3, 192)).unwrap();
    let all = WorkgroupsAnalyzed {
        analyzed: 3,
        total: 3,
    };
    assert_eq!(analyzed.workgroups, all);

    let outputs = analyzed.outputs.unwrap();
    let stored = outputs.outputs[0].1.iter().map(|&(index, _)| index);
    assert!(stored.eq(128..192));
}
