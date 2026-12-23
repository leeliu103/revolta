//! Functional equivalence of compiled RDNA 4 kernels against mathematical specifications.

use std::collections::HashMap;

use revolta_equivalence::check::EquivCheckOptions;
use revolta_pipeline::{CanonicalCheckError, CanonicalCoverage, check_equivalence};
use revolta_rdna4_analysis::OutputType::F32;
use revolta_rdna4_analysis::{ArrayDef, ArrayKind};

use crate::common;

use common::rdna4::{
    GEMM_A_BASE as A_BASE, GEMM_B_BASE as B_BASE, GEMM_C_BASE as C_BASE, check_rdna4, gemm_arrays,
    rdna4_fixture,
};
const MATMUL_SPEC: &str =
    include_str!("../../../backend/revolta_equivalence/tests/specs/matmul.spec");

const INPUT_BASE: u64 = 0x10000;
const OUTPUT_BASE: u64 = 0x20000;

/// Kernel `kernel_name` of `source` (the fixture `file`) against `spec`'s `C = A @ B` at dims
/// `[M, N, K]`, once its run verified.
fn check_gemm(
    file: &str,
    source: &str,
    kernel_name: &str,
    workitems: u32,
    dims: [u64; 3],
    kernarg: &[u8],
    spec: &str,
) -> Result<CanonicalCoverage, CanonicalCheckError> {
    let [m, n, k] = dims;
    let arrays = gemm_arrays(dims);
    let actual =
        check_rdna4(file, source, kernel_name, workitems, kernarg, &arrays).verified_outputs();

    // Derive the reference from the specification, independently of the kernel execution.
    let dims = HashMap::from([("M".into(), m), ("N".into(), n), ("K".into(), k)]);
    let reference = revolta_spec::extract_expressions_from_spec(spec, &dims)
        .unwrap()
        .lower()
        .unwrap();

    check_equivalence(
        &reference,
        &actual,
        &["C".into()],
        &EquivCheckOptions::default(),
    )
}

fn check_matmul(input_bases: [u64; 2]) -> Result<CanonicalCoverage, CanonicalCheckError> {
    let kernarg = [input_bases[0], input_bases[1], C_BASE]
        .map(u64::to_le_bytes)
        .concat();
    check_gemm(
        "success/matmul.s",
        rdna4_fixture!("success/matmul"),
        "matmul",
        64,
        [8, 8, 8],
        &kernarg,
        MATMUL_SPEC,
    )
}

// Test that every output of the compiled matmul agrees with C = A @ B.
#[test]
fn rdna4_matmul_matches_its_specification() {
    assert_eq!(
        check_matmul([A_BASE, B_BASE]).unwrap(),
        CanonicalCoverage::Full { total: 64 }
    );
}

// Test that swapping the input pointers is refuted, even though the output indices match.
#[test]
fn rdna4_matmul_with_swapped_input_arguments_is_refuted() {
    // Keep the array names fixed: this invocation computes B @ A instead of A @ B.
    let verdict = check_matmul([B_BASE, A_BASE]);
    assert!(
        matches!(
            &verdict,
            Err(CanonicalCheckError::Refuted { refuted, .. }) if !refuted.is_empty()
        ),
        "expected a confirmed difference, got {verdict:?}"
    );
}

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
