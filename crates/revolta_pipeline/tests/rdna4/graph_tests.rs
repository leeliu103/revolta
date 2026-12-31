//! RDNA 4 kernels' event graphs through the graph branch. Each wave is a graph thread; each DS
//! instruction is an async operation that branches off its wave at issue and joins it at the
//! wait on `dscnt` that completes it; each store to global memory is an async operation that
//! no wait joins; each barrier phase gathers the waves' signals into a generation that their
//! waits resume from. Race-free kernels must conclude `Verified`, and racy ones must fail the
//! memory-conflict check with the expected pair of accesses; a launch whose workgroups store
//! one output element must fail with that element and the pair of workgroups.

use crate::common;

use revolta_graph::AccessMode::{Read, Write};
use revolta_graph::{ConflictKind, GraphConclusion, Space};
use revolta_pipeline::{PipelineError, StoreConflict, WorkgroupsAnalyzed, verify_race};
use revolta_rdna4_analysis::Terminal;

use common::rdna4::{
    GEMM_FP16_2X2_DIMS, Rdna4Checked, copy_launch, gemm_fp16_without, rdna4_fixture, run_copy,
    run_gemm_fp16, with_gemm_fp16_launch,
};

/// Run the copy kernel on 1024 bytes of LDS with `lines` in front of its store, `v2` holding
/// the offset of the lane's 16 bytes and `v3` that of its lane in the other wave.
fn run_exchange(lines: &[&str]) -> Rdna4Checked {
    let store = "global_store_b32 v0, v1, s[2:3]";
    let addresses = ["v_lshl_or_b32 v2, v0, 2, 0", "v_xor_b32_e32 v3, 512, v2"];
    let lines = [&addresses, lines, &[store]].concat();

    let source = rdna4_fixture!("success/copy")
        .replace(
            "group_segment_fixed_size 0",
            "group_segment_fixed_size 1024",
        )
        .replace(store, &lines.join("\n\t"));
    run_copy(&source)
}

/// Element 0 of `out`, once the graph check verified `run`.
fn first_output(run: Rdna4Checked) -> String {
    let outputs = run.verified_outputs();
    outputs.arena.display_expr(outputs.outputs[0].1[0].1)
}

/// The pairs of waves whose accesses conflict in `run`, the earlier access's wave first, once
/// the graph check rejected the completed run for conflicts of `kind` alone, each in `space`
/// between effects of `op`.
fn races(run: &Rdna4Checked, kind: ConflictKind, space: Space, op: &str) -> Vec<(u32, u32)> {
    let graph = &run.analysis.graph;
    let pairs = run.report.conflicts.violations();
    assert_eq!(run.analysis.terminal, Terminal::Completed);
    assert_eq!(run.report.conclusion(), GraphConclusion::Rejected);

    let mut waves = Vec::new();
    for c in pairs {
        let (earlier, later) = (common::side(graph, c.earlier), common::side(graph, c.later));
        assert_eq!((c.kind, c.location.space()), (kind, space));
        assert_eq!((earlier.op, later.op), (Some(op), Some(op)));
        waves.push((earlier.thread, later.thread));
    }

    waves.sort_unstable();
    waves.dedup();
    waves
}

// Test that a wave's LDS store behind the barrier follows the other wave's store in front of
// it, and that the two race without the barrier or with the first in flight at its signal.
#[test]
fn a_store_behind_the_barrier_follows_the_other_waves_store_in_front_of_it() {
    let (own, others, done) = (
        "ds_store_b128 v2, v[0:3]",
        "ds_store_b128 v3, v[0:3]",
        "s_wait_dscnt 0x0",
    );
    let (signal, wait) = ("s_barrier_signal -1", "s_barrier_wait -1");

    // Each wave overwrites the words the other wave stored.
    let lines = [own, done, signal, wait, others, done];
    assert_eq!(first_output(run_exchange(&lines)), "in[0]");
    // The wave runs on between its signal and its wait.
    let between = "v_mov_b32_e32 v4, v0";
    let apart = [own, done, signal, between, wait, others, done];
    assert_eq!(first_output(run_exchange(&apart)), "in[0]");

    // Without the barrier the stores race, and so does a store still in flight at the
    // signal, also when it completes in front of the wait.
    let stores = |lines: &[&str]| {
        let run = run_exchange(lines);
        races(&run, ConflictKind::WriteWrite, Space::Shared, "ds")
    };
    assert_eq!(stores(&[own, done, others, done]), [(0, 1)]);

    let in_flight = [
        vec![own, signal, wait, others, done],
        vec![own, signal, done, wait, others, done],
        vec![signal, own, done, wait, others, done],
    ];
    for lines in in_flight {
        assert_eq!(stores(&lines), [(0, 1), (1, 0)]);
    }
}

// Test that waves exchange words through the LDS across the barrier, and that a store in
// flight at its wave's signal races the other wave's load of its words.
#[test]
fn waves_exchange_lds_words_across_the_barrier() {
    let (store, load, done) = (
        "ds_store_b128 v2, v[0:3]",
        "ds_load_b128 v[4:7], v3",
        "s_wait_dscnt 0x0",
    );
    let (signal, wait) = ("s_barrier_signal -1", "s_barrier_wait -1");
    let read = "v_mov_b32_e32 v1, v5";

    // Work-item 0 reads the words work-item 32 stored.
    let lines = [store, done, signal, wait, load, done, read];
    assert_eq!(first_output(run_exchange(&lines)), "in[32]");

    // A store still in flight at the signal races the other wave's load, also when it
    // completes in front of the wait.
    let in_flight = [
        vec![store, signal, wait, load, done, read],
        vec![store, signal, done, wait, load, done, read],
        vec![signal, store, done, wait, load, done, read],
    ];
    for lines in in_flight {
        let run = run_exchange(&lines);
        let waves = races(&run, ConflictKind::WriteRead, Space::Shared, "ds");
        assert_eq!(waves, [(0, 1), (1, 0)]);
    }
}

// Test that a wave loads what it stored with no wait between: the LDS performs a wave's two
// instructions in issue order.
#[test]
fn a_wave_loads_what_it_stored_without_a_wait_between() {
    let (store, load, done) = (
        "ds_store_b128 v2, v[0:3]",
        "ds_load_b128 v[4:7], v2",
        "s_wait_dscnt 0x0",
    );
    let read = "v_mov_b32_e32 v1, v5";

    let run = run_exchange(&[store, load, done, read]);
    assert_eq!(first_output(run), "in[0]");
}

// Test that a store to global memory races every other store to its word, as no wait
// completes a store: the store of another wave and, stricter than gfx1201, which keeps a
// wave's stores to one address in order, the store of its own wave.
#[test]
fn a_store_races_every_other_store_to_its_word() {
    let store = "global_store_b32 v0, v1, s[2:3]";
    let stores = |lines: &[&str]| {
        let source = rdna4_fixture!("success/copy").replace(store, &lines.join("\n\t"));
        let run = run_copy(&source);
        races(&run, ConflictKind::WriteWrite, Space::Global, "store")
    };

    // v2 is the offset of the lane's word in the second wave, which stores that word too.
    let other = "v_or_b32_e32 v2, 128, v0\n\tglobal_store_b32 v2, v1, s[2:3]";
    assert_eq!(stores(&[other, store]), [(0, 1), (1, 1)]);

    assert_eq!(stores(&[store, store]), [(0, 0), (1, 1)]);
}

// Test that the GEMM races once a wave signals a barrier with its LDS stores still in flight:
// without the s_wait_dscnt of either exchange, a store races another wave's load of its word
// behind that barrier.
#[test]
fn gemm_fp16_stores_in_flight_at_a_barrier_race_other_waves_loads() {
    for exchange in 0..2 {
        let run = run_gemm_fp16(&gemm_fp16_without(exchange, "s_wait_dscnt 0x0"));
        let graph = &run.analysis.graph;
        let pairs = run.report.conflicts.violations();

        let store_races_a_load = pairs.iter().any(|c| {
            let (earlier, later) = (common::side(graph, c.earlier), common::side(graph, c.later));
            c.kind == ConflictKind::WriteRead
                && c.location.space() == Space::Shared
                && (earlier.mode, earlier.op) == (Write, Some("ds"))
                && (later.mode, later.op) == (Read, Some("ds"))
        });
        assert!(
            store_races_a_load,
            "exchange {exchange}: expected an LDS store racing a load among {} conflicts",
            pairs.len()
        );
        assert!(
            pairs
                .iter()
                .all(|c| common::side(graph, c.earlier).thread
                    != common::side(graph, c.later).thread),
            "exchange {exchange}: a wave's DS instructions run in issue order"
        );
        assert_eq!(
            run.report.conclusion(),
            GraphConclusion::Rejected,
            "exchange {exchange}"
        );
    }
}

// Test that the GEMM races once two waves store one output element: with the offset of each
// wave's first store kept inside the first 16 rows of C, every wave stores the same tile, and
// no wait orders one wave's store with another's.
#[test]
fn gemm_fp16_stores_of_two_waves_to_one_output_race() {
    let store = "\tbuffer_store_b128 v[8:11], v4, s[0:3], null offen\n";
    let source = rdna4_fixture!("success/gemm_fp16");
    let folded = format!("\tv_and_b32_e32 v4, 0xfff, v4\n{store}");
    assert_eq!(source.matches(store).count(), 1);

    let run = run_gemm_fp16(&source.replace(store, &folded));
    let waves = races(&run, ConflictKind::WriteWrite, Space::Global, "store");
    assert!(!waves.is_empty());
    assert!(waves.iter().all(|(earlier, later)| earlier != later));
}

// Test that two workgroups storing one output element are rejected: the copy kernel indexes
// its arrays by the work-item alone, so each workgroup stores the same 64 words, and the
// second one meets the first at the first word.
#[test]
fn copy_stores_of_two_workgroups_to_one_output_conflict() {
    let error = verify_race(&copy_launch("success/copy", 3, 64)).unwrap_err();
    let PipelineError::StoreConflict { kernel, conflict } = error else {
        panic!("expected a store conflict, got {error}");
    };

    let expected = StoreConflict {
        array: "out".into(),
        index: 0,
        workgroups: [0, 1],
    };
    assert_eq!(conflict, expected);
    let until_second = WorkgroupsAnalyzed {
        analyzed: 2,
        total: 3,
    };
    assert_eq!(kernel.workgroups, until_second);
}

// Test that the 2 x 2-tile GEMM is rejected once its workgroups store one tile: with each
// workgroup's index in its group taken as zero, all four compute the first tile, and the
// second workgroup stores the first's elements.
#[test]
fn gemm_fp16_2x2_stores_of_two_workgroups_to_one_tile_conflict() {
    let index = "\ts_sub_co_i32 s15, ttmp9, s2\n";
    let source = rdna4_fixture!("success/gemm_fp16_2x2");
    assert_eq!(source.matches(index).count(), 1);

    let first_tile = source.replace(index, "\ts_sub_co_i32 s15, s2, s2\n");
    let error = with_gemm_fp16_launch(&first_tile, GEMM_FP16_2X2_DIMS, verify_race).unwrap_err();
    let PipelineError::StoreConflict { conflict, .. } = error else {
        panic!("expected a store conflict, got {error}");
    };

    let expected = StoreConflict {
        array: "C".into(),
        index: 0,
        workgroups: [0, 1],
    };
    assert_eq!(conflict, expected);
}
