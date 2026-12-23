//! Functional equivalence of compiled RDNA 4 kernels against mathematical specifications.

use std::collections::HashMap;

use revolta_equivalence::check::EquivCheckOptions;
use revolta_pipeline::{CanonicalCheckError, CanonicalCoverage, check_equivalence};
use revolta_rdna4_analysis::OutputType::F32;
use revolta_rdna4_analysis::{ArrayDef, ArrayKind};

use crate::common;

use common::rdna4::{check_rdna4, rdna4_fixture};

const INPUT_BASE: u64 = 0x10000;
const OUTPUT_BASE: u64 = 0x20000;

fn check_softmax(workitems: u32, dims: [u64; 2]) -> Result<CanonicalCoverage, CanonicalCheckError> {
    // Run the compiled kernel, which normalizes groups of sixteen, at this workgroup size.
    let arrays = [
        ("input", INPUT_BASE, ArrayKind::Input),
        ("output", OUTPUT_BASE, ArrayKind::Output(F32)),
    ]
    .map(|(name, base, kind)| ArrayDef {
        name: name.into(),
        base,
        len: u64::from(workitems),
        kind,
    });
    let kernarg = [INPUT_BASE, OUTPUT_BASE].map(u64::to_le_bytes).concat();
    let actual = check_rdna4(
        "success/softmax.s",
        rdna4_fixture!("success/softmax"),
        "softmax",
        workitems,
        &kernarg,
        &arrays,
    )
    .verified_outputs();

    // The reference defines each row's maximum and sum independently of the lane exchanges.
    let [rows, columns] = dims;
    let dims = HashMap::from([("R".into(), rows), ("C".into(), columns)]);
    let spec = include_str!("../../../backend/revolta_equivalence/tests/specs/row_softmax.spec");
    let reference = revolta_spec::extract_expressions_from_spec(spec, &dims)
        .unwrap()
        .lower()
        .unwrap();
    check_equivalence(
        &reference,
        &actual,
        &["output".into()],
        &EquivCheckOptions::default(),
    )
}

// Test that every softmax row agrees with the formula across two, four, and eight waves.
#[test]
fn rdna4_softmax_matches_its_specification() {
    for rows in [4, 8, 16] {
        let workitems = rows * 16;
        let outputs = u64::from(workitems);
        assert_eq!(
            check_softmax(workitems, [u64::from(rows), 16]).unwrap(),
            CanonicalCoverage::Full { total: outputs },
            "{rows} softmax rows"
        );
    }
}

// Test that normalizing groups of eight instead of sixteen is refuted for the same 128 outputs.
#[test]
fn rdna4_softmax_with_wrong_row_width_is_refuted() {
    let verdict = check_softmax(128, [16, 8]);
    assert!(
        matches!(
            &verdict,
            Err(CanonicalCheckError::Refuted { refuted, .. }) if !refuted.is_empty()
        ),
        "expected a confirmed difference, got {verdict:?}"
    );
}
