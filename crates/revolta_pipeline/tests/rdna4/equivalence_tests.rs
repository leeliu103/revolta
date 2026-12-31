//! Functional equivalence of compiled RDNA 4 kernels against mathematical specifications.

use std::collections::HashMap;

use revolta_equivalence::check::EquivCheckOptions;
use revolta_pipeline::{
    CanonicalBackend, CanonicalCheckError, CanonicalCoverage, FrontendError, PipelineError,
    SpecInput, SpecSource, check_equivalence, verify_kernel_canonical,
};

use crate::common;

use common::rdna4::{GEMM_FP16_DIMS, copy_launch, rdna4_fixture, run_gemm_fp16};

const GEMM_SPEC: &str =
    include_str!("../../../backend/revolta_equivalence/tests/specs/matmul_transposed.spec");

/// The compiled f16 GEMM against `spec`'s `C` on its first `sample` outputs (0 = all), once
/// its run verified.
fn check_gemm_fp16(spec: &str, sample: u64) -> Result<CanonicalCoverage, CanonicalCheckError> {
    let actual = run_gemm_fp16(rdna4_fixture!("success/gemm_fp16")).verified_outputs();

    // Derive the reference from the specification, independently of the kernel execution.
    let [m, n, k] = GEMM_FP16_DIMS;
    let dims = HashMap::from([("M".into(), m), ("N".into(), n), ("K".into(), k)]);
    let reference = revolta_spec::extract_expressions_from_spec(spec, &dims)
        .unwrap()
        .lower()
        .unwrap();

    let options = EquivCheckOptions {
        sample,
        ..EquivCheckOptions::default()
    };
    check_equivalence(&reference, &actual, &["C".into()], &options)
}

// The first row of outputs: every element of the 256 x 128 output is checked by
// `rdna4_gemm_fp16_matches_its_specification_everywhere`, which takes minutes in a debug build.
#[test]
fn rdna4_gemm_fp16_matches_its_specification_on_its_first_row() {
    assert_eq!(
        check_gemm_fp16(GEMM_SPEC, 128).unwrap(),
        CanonicalCoverage::Sampled {
            checked: 128,
            total: 32768,
        }
    );
}

#[test]
#[ignore = "checks all 32,768 outputs; run with --ignored in release"]
fn rdna4_gemm_fp16_matches_its_specification_everywhere() {
    assert_eq!(
        check_gemm_fp16(GEMM_SPEC, 0).unwrap(),
        CanonicalCoverage::Full { total: 32768 }
    );
}

// The kernel reads B as N rows of K elements: against `C = A @ B`, which reads the same
// elements as K rows of N, its first output is refuted.
#[test]
fn rdna4_gemm_fp16_against_the_product_with_b_untransposed_is_refuted() {
    let untransposed = include_str!("../../../backend/revolta_equivalence/tests/specs/matmul.spec");
    let verdict = check_gemm_fp16(untransposed, 1);
    assert!(
        matches!(
            &verdict,
            Err(CanonicalCheckError::Refuted { refuted, .. }) if !refuted.is_empty()
        ),
        "expected a confirmed difference, got {verdict:?}"
    );
}

// Test that a spec is refused for a launch of several workgroups: it states the launch's
// whole output, which no workgroup of several stores.
#[test]
fn rdna4_copy_grid_on_several_workgroups_is_refused_a_spec() {
    let launch = copy_launch("success/copy_grid", 3, 192);
    let copy = "dim N; array in[N]; array out[N]; out[i] = in[i];";
    let spec = SpecInput {
        source: SpecSource::SpecTextOrFilePath(copy.to_string()),
        dims: HashMap::from([("N".to_string(), 192)]),
    };
    let error = verify_kernel_canonical(&launch, &spec, &CanonicalBackend::default())
        .err()
        .unwrap();

    let refusal = "a spec is compared with one workgroup, and the launch has 3";
    assert!(matches!(
        error,
        PipelineError::Frontend(FrontendError::Launch(message)) if message == refusal
    ));
}
