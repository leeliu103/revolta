//! Functional equivalence of compiled RDNA 4 kernels against mathematical specifications.

use std::collections::HashMap;

use revolta_equivalence::check::EquivCheckOptions;
use revolta_pipeline::{
    CanonicalBackend, CanonicalCheckError, CanonicalCoverage, CanonicalSolution,
    EquivalenceFailure, FrontendError, KernelVerification, LeanBackend, PipelineError, SpecInput,
    SpecSource, WorkgroupsAnalyzed, check_equivalence, verify_kernel_canonical, verify_kernel_lean,
};

use crate::common;

use common::rdna4::{
    GEMM_FP16_2X2_DIMS, GEMM_FP16_9X1_DIMS, GEMM_FP16_DIMS, copy_launch, rdna4_fixture,
    run_gemm_fp16, with_gemm_fp16_launch,
};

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

/// The f16 GEMM text `source` at `dims` through the pipeline: each workgroup's tile of C
/// against `GEMM_SPEC` on its first `sample` outputs (0 = all), once its run verified.
fn verify_gemm_fp16(
    source: &str,
    dims: [u64; 3],
    sample: u64,
) -> Result<KernelVerification<CanonicalSolution>, PipelineError> {
    let [m, n, k] = dims;
    let spec = SpecInput {
        source: SpecSource::SpecTextOrFilePath(GEMM_SPEC.to_string()),
        dims: HashMap::from([("M".into(), m), ("N".into(), n), ("K".into(), k)]),
    };
    let backend = CanonicalBackend::default().with_sample(sample);
    with_gemm_fp16_launch(source, dims, |launch| {
        verify_kernel_canonical(launch, &spec, &backend)
    })
}

// The first row of each workgroup's 256 x 128 tile, once the four workgroups stored every
// element of C between them, none twice: every element is checked by
// `rdna4_gemm_fp16_2x2_matches_its_specification_everywhere`.
#[test]
fn rdna4_gemm_fp16_2x2_matches_its_specification_on_the_first_row_of_each_tile() {
    let source = rdna4_fixture!("success/gemm_fp16_2x2");
    let verified = verify_gemm_fp16(source, GEMM_FP16_2X2_DIMS, 128).unwrap();

    let all = WorkgroupsAnalyzed {
        analyzed: 4,
        total: 4,
    };
    assert_eq!(verified.kernel.workgroups, all);
    let first_rows = CanonicalCoverage::Sampled {
        checked: 512,
        total: 131072,
    };
    assert_eq!(verified.solution.coverage, first_rows);
}

#[test]
#[ignore = "checks all 131,072 outputs; run with --ignored in release"]
fn rdna4_gemm_fp16_2x2_matches_its_specification_everywhere() {
    let source = rdna4_fixture!("success/gemm_fp16_2x2");
    let verified = verify_gemm_fp16(source, GEMM_FP16_2X2_DIMS, 0).unwrap();
    assert_eq!(
        verified.solution.coverage,
        CanonicalCoverage::Full { total: 131072 }
    );
}

// A tile's rows of B start 128 rows after the previous tile's: with 64 instead, the first
// tile column, whose offset is zero, still matches, and the third workgroup, the first of the
// second tile column, is refuted at its first element.
#[test]
fn rdna4_gemm_fp16_2x2_with_a_wrong_offset_into_b_is_refuted_in_the_tile_it_moves() {
    let offset = "\ts_lshl_b64 s[0:1], s[8:9], 17\n";
    let source = rdna4_fixture!("success/gemm_fp16_2x2");
    assert_eq!(source.matches(offset).count(), 1);

    let halved = source.replace(offset, "\ts_lshl_b64 s[0:1], s[8:9], 16\n");
    let error = verify_gemm_fp16(&halved, GEMM_FP16_2X2_DIMS, 1)
        .err()
        .unwrap();
    let PipelineError::EquivalenceFailed { kernel, cause } = error else {
        panic!("expected a difference from the spec, got {error}");
    };

    let until_third = WorkgroupsAnalyzed {
        analyzed: 3,
        total: 4,
    };
    assert_eq!(kernel.workgroups, until_third);
    let EquivalenceFailure::Canonical(CanonicalCheckError::Refuted { refuted, .. }) = cause else {
        panic!("expected a refuted element, got {cause}");
    };
    assert_eq!(refuted, [("C".to_string(), 128)]);
}

// The kernel orders its tiles in groups of eight row tiles: the ninth here is alone in the
// second group, and the ninth workgroup stores it, from row 2048 on. The first row of each
// tile; `rdna4_gemm_fp16_9x1_matches_its_specification_everywhere` checks every element.
#[test]
fn rdna4_gemm_fp16_9x1_matches_its_specification_on_the_first_row_of_each_tile() {
    let source = rdna4_fixture!("success/gemm_fp16_9x1");
    let verified = verify_gemm_fp16(source, GEMM_FP16_9X1_DIMS, 128).unwrap();

    let all = WorkgroupsAnalyzed {
        analyzed: 9,
        total: 9,
    };
    assert_eq!(verified.kernel.workgroups, all);
    let first_rows = CanonicalCoverage::Sampled {
        checked: 1152,
        total: 294912,
    };
    assert_eq!(verified.solution.coverage, first_rows);

    let ninth = verified.kernel.outputs.unwrap();
    let (first_stored, _) = ninth.outputs[0].1[0];
    assert_eq!(first_stored, 2048 * 128);
}

#[test]
#[ignore = "checks all 294,912 outputs; run with --ignored in release"]
fn rdna4_gemm_fp16_9x1_matches_its_specification_everywhere() {
    let source = rdna4_fixture!("success/gemm_fp16_9x1");
    let verified = verify_gemm_fp16(source, GEMM_FP16_9X1_DIMS, 0).unwrap();
    assert_eq!(
        verified.solution.coverage,
        CanonicalCoverage::Full { total: 294912 }
    );
}

const COPY_SPEC: &str = "dim N; array in[N]; array out[N]; out[i] = in[i];";

/// `spec` at `N = 192`, the words three workgroups of the copy-grid kernel store.
fn copy_grid_spec(spec: &str) -> SpecInput {
    SpecInput {
        source: SpecSource::SpecTextOrFilePath(spec.to_string()),
        dims: HashMap::from([("N".to_string(), 192)]),
    }
}

/// The copy-grid kernel on `workgroups` workgroups, each of which copies its own 64 words,
/// against `spec` on the first `sample` words of each workgroup (0 = all).
fn verify_copy_grid(
    workgroups: u32,
    spec: &str,
    sample: u64,
) -> Result<KernelVerification<CanonicalSolution>, PipelineError> {
    let launch = copy_launch("success/copy_grid", workgroups, 192);
    let backend = CanonicalBackend::default().with_sample(sample);
    verify_kernel_canonical(&launch, &copy_grid_spec(spec), &backend)
}

// Test that a launch of several workgroups is compared with its spec workgroup by workgroup,
// each at the words it stored.
#[test]
fn rdna4_copy_grid_matches_its_specification_on_every_workgroup() {
    let verified = verify_copy_grid(3, COPY_SPEC, 0).unwrap();
    let all = WorkgroupsAnalyzed {
        analyzed: 3,
        total: 3,
    };
    assert_eq!(verified.kernel.workgroups, all);
    assert_eq!(
        verified.solution.coverage,
        CanonicalCoverage::Full { total: 192 }
    );
}

// Test that a sample is taken of each workgroup's outputs: two words of each of the three.
#[test]
fn rdna4_copy_grid_is_sampled_on_every_workgroup() {
    let sampled = CanonicalCoverage::Sampled {
        checked: 6,
        total: 192,
    };
    let verified = verify_copy_grid(3, COPY_SPEC, 2).unwrap();
    assert_eq!(verified.solution.coverage, sampled);
}

// Test that the comparison ends at the first workgroup that differs from the spec: against a
// copy that reads `in[0]` from word 64 on, the words of the second workgroup are refuted.
#[test]
fn rdna4_copy_grid_differing_from_its_spec_in_one_workgroup_is_refuted() {
    let spec = "dim N; array in[N]; array out[N]; out[i] = where(i >= 64, in[0], in[i]);";
    let error = verify_copy_grid(3, spec, 0).err().unwrap();
    let PipelineError::EquivalenceFailed { kernel, cause } = error else {
        panic!("expected a difference from the spec, got {error}");
    };

    let until_second = WorkgroupsAnalyzed {
        analyzed: 2,
        total: 3,
    };
    assert_eq!(kernel.workgroups, until_second);
    let EquivalenceFailure::Canonical(CanonicalCheckError::Refuted { refuted, .. }) = cause else {
        panic!("expected refuted words, got {cause}");
    };
    let words = refuted.iter().map(|(_, index)| *index);
    assert!(words.eq(64..128));
}

// Test that words of the spec that no workgroup stores are reported once the last workgroup
// ran, whatever the sample: two workgroups store 128 of the 192 words.
#[test]
fn rdna4_copy_grid_on_too_few_workgroups_leaves_words_unwritten() {
    let error = verify_copy_grid(2, COPY_SPEC, 1).err().unwrap();
    let PipelineError::EquivalenceFailed { cause, .. } = error else {
        panic!("expected unwritten words, got {error}");
    };

    let EquivalenceFailure::IndexSetMismatch {
        unwritten,
        unexpected,
        ..
    } = cause
    else {
        panic!("expected unwritten words, got {cause}");
    };
    assert!(unwritten.into_iter().eq(128..192));
    assert!(unexpected.is_empty());
}

// Test that words a workgroup stores and the spec leaves unwritten are reported at that
// workgroup, whatever the sample: the second of three stores words 66 to 127 behind its sample.
#[test]
fn rdna4_copy_grid_storing_words_its_spec_leaves_unwritten_is_rejected() {
    let spec = "out[i] = where(i >= 66, where(i >= 128, in[i], unwritten), in[i]);";
    let spec = format!("dim N; array in[N]; array out[N]; {spec}");
    let error = verify_copy_grid(3, &spec, 2).err().unwrap();
    let PipelineError::EquivalenceFailed { kernel, cause } = error else {
        panic!("expected stray words, got {error}");
    };

    let until_second = WorkgroupsAnalyzed {
        analyzed: 2,
        total: 3,
    };
    assert_eq!(kernel.workgroups, until_second);
    let EquivalenceFailure::IndexSetMismatch {
        unwritten,
        unexpected,
        ..
    } = cause
    else {
        panic!("expected stray words, got {cause}");
    };
    assert!(unexpected.into_iter().eq(66..128));
    assert!(unwritten.is_empty());
}

// Test that the Lean backend refuses a launch of several workgroups: its module states the
// launch's whole output, which no workgroup of several stores.
#[test]
fn rdna4_copy_grid_on_several_workgroups_is_refused_by_the_lean_backend() {
    let launch = copy_launch("success/copy_grid", 3, 192);
    let backend = LeanBackend::new(None, None, None).unwrap();
    let error = verify_kernel_lean(&launch, &copy_grid_spec(COPY_SPEC), &backend)
        .err()
        .unwrap();

    let refusal = "the Lean backend takes one workgroup, and the launch has 3";
    assert!(matches!(
        error,
        PipelineError::Frontend(FrontendError::Launch(message)) if message == refusal
    ));
}
