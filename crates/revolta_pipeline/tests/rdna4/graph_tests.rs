//! RDNA 4 kernels' event graphs through the graph branch. Each wave is a graph thread; each DS
//! instruction is an async operation that branches off its wave at issue and joins it at the
//! wait on `dscnt` that completes it; each barrier phase gathers the waves' signals into a
//! generation that their waits resume from. Race-free kernels must conclude `Verified`, and
//! racy ones must fail the memory-conflict check with the expected pair of waves.

use crate::common;

use revolta_graph::AccessMode::{Read, Write};
use revolta_graph::ConflictKind;
use revolta_graph::GraphConclusion;
use revolta_graph::{GenerationCounter, Space, SyncObjectKind};
use revolta_rdna4_analysis::ArrayKind::{Input, Output};
use revolta_rdna4_analysis::OutputType::F32;
use revolta_rdna4_analysis::{ArrayDef, ArrayKind, Element};

use common::Side;
use common::rdna4::{Rdna4Checked, check_rdna4, rdna4_fixture};

/// Four waves over 128-word `input` and `output` arrays, the kernel's two pointer arguments.
fn run_lds_sync(kernel: &str) -> Rdna4Checked {
    let arrays = [("input", 0x10000, Input), ("output", 0x20000, Output(F32))].map(
        |(name, base, kind): (&str, u64, ArrayKind)| ArrayDef {
            name: name.into(),
            base,
            len: 128,
            kind,
            element: Element::Word,
        },
    );
    let kernarg: Vec<u8> = arrays.iter().flat_map(|a| a.base.to_le_bytes()).collect();
    check_rdna4(
        "success/lds_sync.s",
        rdna4_fixture!("success/lds_sync"),
        kernel,
        128,
        &kernarg,
        &arrays,
    )
}

/// A wave's DS access.
fn ds(wave: u32, mode: revolta_graph::AccessMode) -> Side {
    Side::effect(wave, mode, "ds")
}

#[test]
fn the_workgroup_barrier_reuses_a_counter_and_wave_waits_do_not() {
    let run = run_lds_sync("two_rounds");
    let graph = &run.analysis.graph;
    let barrier = graph
        .objects()
        .values()
        .find(|object| matches!(object.kind, SyncObjectKind::PhasedBarrier { .. }))
        .expect("a workgroup barrier");
    assert_eq!(barrier.counter, GenerationCounter::Reusable);

    let waits: Vec<_> = graph
        .objects()
        .values()
        .filter(|object| matches!(object.kind, SyncObjectKind::AsyncGroupWait { .. }))
        .collect();
    assert!(!waits.is_empty());
    assert!(
        waits
            .iter()
            .all(|object| object.counter == GenerationCounter::None)
    );
}

#[test]
fn the_dump_identifies_lds_accesses_by_wave() {
    let run = run_lds_sync("exchange");
    assert_eq!(run.report.conclusion(), GraphConclusion::Verified);
    assert_eq!(run.analysis.graph.threads(), 4);

    let dump = run.analysis.graph.dump();
    assert!(dump.contains("threads are waves of 32\n"));
    assert!(dump.contains("write ordinary shared by t0 "));
    assert!(dump.contains("read ordinary shared by t1 "));
    assert!(dump.contains(r#"wait-groups t0 family="s_wait_dscnt""#));
    assert!(!dump.contains("bulk_wait_scope="));
    assert!(!dump.contains("pending_tx="));
    assert!(!dump.contains(" proxy="));
    assert!(!dump.contains(" operand_role="));
}

// Test that LDS exchanges verify when waits complete the accesses before each barrier.
#[test]
fn lds_accesses_ordered_by_waits_and_barriers_are_verified() {
    for kernel in ["exchange", "two_rounds"] {
        let run = run_lds_sync(kernel);
        assert_eq!(
            run.report.conclusion(),
            GraphConclusion::Verified,
            "{kernel}"
        );
        assert!(run.analysis.symbolic_outputs.is_some(), "{kernel}");
    }
}

// Test that a read of another wave's word races its write when no barrier orders them, when the
// barrier comes before the wait that completes the write, and when a wave overwrites a word
// before the barrier that would keep the other wave's read ahead of it.
#[test]
fn lds_accesses_no_wait_and_barrier_order_race() {
    for (kernel, earlier, later) in [
        ("no_barrier", ds(0, Write), ds(2, Read)),
        ("barrier_without_wait", ds(2, Write), ds(0, Read)),
        ("overwrite_without_barrier", ds(0, Write), ds(2, Read)),
    ] {
        let run = run_lds_sync(kernel);
        let graph = &run.analysis.graph;
        let pairs = run.report.conflicts.violations();
        assert!(
            pairs.iter().any(|c| c.kind == ConflictKind::WriteRead
                && c.location.space() == Space::Shared
                && common::side(graph, c.earlier) == earlier
                && common::side(graph, c.later) == later),
            "{kernel}: expected an LDS write of {earlier:?} racing a read of {later:?}, got \
             {:?}",
            run.report.conflicts
        );
        assert!(
            pairs
                .iter()
                .all(|c| common::side(graph, c.earlier).thread
                    != common::side(graph, c.later).thread),
            "{kernel}: a wave's DS instructions run in issue order, got {pairs:?}"
        );
        assert_eq!(
            run.report.conclusion(),
            GraphConclusion::Rejected,
            "{kernel}"
        );
    }
}

// Test that a barrier alone leaves an LDS read racing another wave's overwrite, while a
// wait before that barrier orders the read and makes the same exchange verify.
#[test]
fn lds_reads_must_complete_before_the_reuse_barrier() {
    let waited = run_lds_sync("read_wait_before_reuse_barrier");
    assert_eq!(waited.report.conclusion(), GraphConclusion::Verified);

    let run = run_lds_sync("read_pending_across_reuse_barrier");
    assert!(run.analysis.symbolic_outputs.is_some());
    assert_eq!(run.report.conclusion(), GraphConclusion::Rejected);
    let graph = &run.analysis.graph;
    assert!(
        run.report.conflicts.violations().iter().any(|conflict| {
            conflict.kind == ConflictKind::ReadWrite
                && conflict.location.space() == Space::Shared
                && common::side(graph, conflict.earlier) == ds(0, Read)
                && common::side(graph, conflict.later) == ds(2, Write)
        }),
        "expected wave 0's pending LDS read to race wave 2's overwrite: {:?}",
        run.report.conflicts
    );
}

// Test that a completed kernel with an LDS race cannot supply snapshot outputs. The helper
// must reject its graph before reading or blessing an expected-output file.
#[test]
#[should_panic(expected = "the graph check did not verify the kernel: Rejected")]
fn snapshots_reject_completed_kernels_with_lds_races() {
    let arrays = [
        common::rdna4::array_of("input", 0x10000, 128, Input),
        common::rdna4::array_of("output", 0x20000, 128, Output(F32)),
    ];
    let kernarg: Vec<u8> = arrays.iter().flat_map(|a| a.base.to_le_bytes()).collect();
    common::rdna4::check_run_kernel(
        "success/lds_sync",
        "read_pending_across_reuse_barrier",
        128,
        &kernarg,
        &arrays,
    );
}
