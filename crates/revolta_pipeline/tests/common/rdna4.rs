//! RDNA 4 test helpers require a verified graph before returning outputs for snapshots or
//! specs. Snapshot files contain one `array[index] = expr` line; `REVOLTA_BLESS=1` rewrites
//! them.

use std::fmt::Write as _;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use revolta_expr::SymbolicOutputs;
use revolta_graph::{GraphConclusion, GraphReport, check_graph};
use revolta_pipeline::{KernelInput, LaunchSource};
use revolta_rdna4_analysis::frontend::parse::parse_kernel;
use revolta_rdna4_analysis::{
    AnalysisResult, ArrayDef, ArrayKind, Element, Terminal, WorkgroupLaunch, analyze,
};
use serde_json::json;

/// The source text of the RDNA 4 test kernel `tests/rdna4/<name>.s`.
#[allow(unused_macros)]
macro_rules! rdna4_fixture {
    ($name:literal) => {
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/rdna4/",
            $name,
            ".s"
        ))
    };
}
#[allow(unused_imports)]
pub(crate) use rdna4_fixture;

/// One RDNA 4 kernel through the analysis stage and the graph branch.
pub struct Rdna4Checked {
    pub analysis: AnalysisResult,
    pub report: GraphReport,
}

impl Rdna4Checked {
    /// The run's outputs, which a test may compare only once the graph check concluded
    /// `Verified` (so the run completed), the rule every PTX kernel's outputs meet too.
    pub fn verified_outputs(self) -> SymbolicOutputs {
        let conclusion = self.report.conclusion();
        assert_eq!(
            conclusion,
            GraphConclusion::Verified,
            "the graph check did not verify the kernel"
        );
        self.analysis
            .symbolic_outputs
            .expect("a verified run completed, so its outputs read back")
            .lower()
            .unwrap()
    }
}

/// Run `kernel` of `source` (the fixture `file`) on the workgroup `launch` selects, with
/// `kernarg` as its argument buffer, then check its graph; panics if the run cannot start.
pub fn check_rdna4_launch(
    file: &str,
    source: &str,
    kernel: &str,
    launch: &WorkgroupLaunch,
    kernarg: &[u8],
    arrays: &[ArrayDef],
) -> Rdna4Checked {
    let parsed = parse_kernel(source, kernel).unwrap_or_else(|e| panic!("{file}: {e}"));
    let analysis = analyze(&parsed, launch, kernarg, arrays)
        .unwrap_or_else(|e| panic!("{file}: analysis cannot start: {e}"));
    let report = check_graph(&analysis.graph);
    Rdna4Checked { analysis, report }
}

const KERNARG_ADDRESS: u64 = 0x1000;
pub const WORKITEMS: u32 = 64;

/// An array of one word per work-item of `check_run`'s workgroup.
pub fn array(name: &str, base: u64, kind: ArrayKind) -> ArrayDef {
    ArrayDef {
        name: name.into(),
        base,
        len: u64::from(WORKITEMS),
        kind,
        element: Element::Word,
    }
}

/// Run the kernel `tests/rdna4/<name>.s` is named after (its file stem) on one workgroup, with
/// `arrays` in global memory and their bases as the kernel's pointer arguments, in order. Once
/// its graph verifies, compare its outputs with `<name>.out`.
pub fn check_run(name: &str, arrays: &[ArrayDef]) {
    check_run_kernel(name, kernel_of(name), WORKITEMS, &kernarg(arrays), arrays);
}

/// The copy kernel `tests/rdna4/<name>.s` as the pipeline launches it, every workgroup in turn:
/// on `workgroups` workgroups of `WORKITEMS` work-items, with `words` words in each of its
/// arrays `in` and `out`.
pub fn copy_launch(name: &str, workgroups: u32, words: u64) -> KernelInput {
    let launch = json!({
        "block": WORKITEMS,
        "grid": [workgroups],
        "arrays": [
            {"name": "in", "kind": "in", "dtype": "f32", "shape": [words]},
            {"name": "out", "kind": "out", "dtype": "f32", "shape": [words]},
        ],
        "params": [{"ptr": "in"}, {"ptr": "out"}],
    });

    KernelInput {
        kernel_path: fixture(name).with_extension("s"),
        kernel_name: None,
        launch_source: LaunchSource::InlineJson(launch.to_string()),
    }
}

/// The kernel a fixture is named after: the last component of `success/copy`.
fn kernel_of(fixture: &str) -> &str {
    fixture.rsplit('/').next().unwrap_or(fixture)
}

fn kernarg(arrays: &[ArrayDef]) -> Vec<u8> {
    arrays.iter().flat_map(|a| a.base.to_le_bytes()).collect()
}

/// Run kernel `kernel` of `tests/rdna4/<fixture>.s` on a workgroup of `workitems` work-items
/// along X, with `kernarg` as its argument buffer. Once its graph verifies, compare its outputs
/// with `<fixture>.out`.
pub fn check_run_kernel(
    fixture: &str,
    kernel: &str,
    workitems: u32,
    kernarg: &[u8],
    arrays: &[ArrayDef],
) {
    let result = run(fixture, kernel, workitems, kernarg, arrays);
    report(fixture, result.is_ok());
    if let Err(error) = result {
        panic!("{fixture}: {error}");
    }
}

/// Written to stderr directly, past the test harness's output capture.
fn report(name: &str, passed: bool) {
    let (verdict, color) = if passed {
        ("PASS", "32")
    } else {
        ("FAIL", "31")
    };
    let mut stderr = std::io::stderr();
    let line = if stderr.is_terminal() {
        format!("\x1b[{color}m{verdict}\x1b[0m {name}\n")
    } else {
        format!("{verdict} {name}\n")
    };
    stderr.write_all(line.as_bytes()).unwrap();
}

/// `tests/rdna4/<name>`, without an extension.
pub fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/rdna4")
        .join(name)
}

fn run(
    name: &str,
    kernel: &str,
    workitems: u32,
    kernarg: &[u8],
    arrays: &[ArrayDef],
) -> Result<(), String> {
    let outputs = run_outputs(name, kernel, workitems, kernarg, arrays)?;
    let mut actual = String::new();
    for (array, elements) in &outputs.outputs {
        for &(index, value) in elements {
            let expr = outputs.arena.display_expr(value);
            writeln!(actual, "{array}[{index}] = {expr}").unwrap();
        }
    }
    expect_file(&fixture(name).with_extension("out"), &actual)
}

fn run_outputs(
    name: &str,
    kernel: &str,
    workitems: u32,
    kernarg: &[u8],
    arrays: &[ArrayDef],
) -> Result<SymbolicOutputs, String> {
    let source =
        std::fs::read_to_string(fixture(name).with_extension("s")).map_err(|e| e.to_string())?;
    let kernel = parse_kernel(&source, kernel).map_err(|e| e.to_string())?;

    let launch = WorkgroupLaunch {
        kernarg_address: KERNARG_ADDRESS,
        workgroup_size: (workitems, 1, 1),
        workgroup_id: (0, 0, 0),
        grid_size: (1, 1, 1),
        dynamic_lds_bytes: 0,
    };
    let result = analyze(&kernel, &launch, kernarg, arrays).map_err(|e| e.to_string())?;

    if let Terminal::Aborted { wave, pc, error } = &result.terminal {
        return Err(format!(
            "wave {} aborted at instruction {} ({}): {error}",
            wave.0, pc.0, kernel.instructions[pc.0 as usize].opcode
        ));
    }
    // Reject unverified runs before their outputs can be compared or blessed.
    let conclusion = check_graph(&result.graph).conclusion();
    if conclusion != GraphConclusion::Verified {
        return Err(format!(
            "the graph check did not verify the kernel: {conclusion:?}"
        ));
    }
    result
        .symbolic_outputs
        .map(|outputs| outputs.lower().unwrap())
        .ok_or("no symbolic outputs".into())
}

/// Compare `actual` with the file at `path`, or rewrite the file under `REVOLTA_BLESS=1`.
fn expect_file(path: &Path, actual: &str) -> Result<(), String> {
    if std::env::var_os("REVOLTA_BLESS").is_some_and(|v| v == "1") {
        return std::fs::write(path, actual).map_err(|e| format!("write {}: {e}", path.display()));
    }

    let expected = std::fs::read_to_string(path).map_err(|e| {
        format!(
            "read {}: {e} (rerun with REVOLTA_BLESS=1 to create it)",
            path.display()
        )
    })?;

    if actual != expected {
        return Err(format!(
            "outputs differ from {} (rerun with REVOLTA_BLESS=1 to accept)",
            path.display()
        ));
    }
    Ok(())
}

/// Run `source`, the text of the copy kernel `tests/rdna4/success/copy.s`, on its workgroup of
/// two waves, with a word of `in` and of `out` for each work-item.
pub fn run_copy(source: &str) -> Rdna4Checked {
    let arrays = [
        array("in", 0x10000, ArrayKind::Input),
        array("out", 0x20000, ArrayKind::Output),
    ];
    let launch = WorkgroupLaunch {
        kernarg_address: KERNARG_ADDRESS,
        workgroup_size: (WORKITEMS, 1, 1),
        workgroup_id: (0, 0, 0),
        grid_size: (1, 1, 1),
        dynamic_lds_bytes: 0,
    };
    let kernarg = kernarg(&arrays);
    check_rdna4_launch("success/copy.s", source, "copy", &launch, &kernarg, &arrays)
}

pub const GEMM_FP16_DIMS: [u64; 3] = [256, 128, 512];
pub const GEMM_FP16_2X2_DIMS: [u64; 3] = [512, 256, 512];
pub const GEMM_FP16_9X1_DIMS: [u64; 3] = [2304, 128, 512];

/// Run `source`, the text of the f16 GEMM `tests/rdna4/success/gemm_fp16.s`, on its workgroup
/// of eight waves: `C[M, N] = A[M, K] @ B[N, K]^T` at `GEMM_FP16_DIMS`, with B shared through
/// the LDS across the workgroup barrier.
pub fn run_gemm_fp16(source: &str) -> Rdna4Checked {
    let [m, n, k] = GEMM_FP16_DIMS;
    let arrays = [
        ("A", 0x100000, m * k, ArrayKind::Input),
        ("B", 0x200000, n * k, ArrayKind::Input),
        ("C", 0x300000, m * n, ArrayKind::Output),
    ]
    .map(|(name, base, len, kind)| ArrayDef {
        name: name.into(),
        base,
        len,
        kind,
        element: Element::F16,
    });

    let launch = WorkgroupLaunch {
        kernarg_address: KERNARG_ADDRESS,
        workgroup_size: (256, 1, 1),
        workgroup_id: (0, 0, 0),
        grid_size: (1, 1, 1),
        dynamic_lds_bytes: 32768,
    };
    check_rdna4_launch(
        "success/gemm_fp16.s",
        source,
        "pattern_gemm",
        &launch,
        &kernarg(&arrays),
        &arrays,
    )
}

/// Run `verify` on the f16 GEMM text `source` as the pipeline launches it, in a fresh file as
/// the pipeline reads a kernel from one: `C[M, N] = A[M, K] @ B[N, K]^T` at `[m, n, k]`, with
/// one workgroup of eight waves for each tile of `GEMM_FP16_DIMS`' rows and columns of C.
pub fn with_gemm_fp16_launch<T>(
    source: &str,
    [m, n, k]: [u64; 3],
    verify: impl FnOnce(&KernelInput) -> T,
) -> T {
    static LAUNCHES: AtomicUsize = AtomicUsize::new(0);
    let [tile_m, tile_n, _] = GEMM_FP16_DIMS;
    let launch = json!({
        "block": 256,
        "grid": [(m / tile_m) * (n / tile_n)],
        "dynamic_shared_bytes": 32768,
        "arrays": [
            {"name": "A", "kind": "in", "dtype": "f16", "shape": [m, k]},
            {"name": "B", "kind": "in", "dtype": "f16", "shape": [n, k]},
            {"name": "C", "kind": "out", "dtype": "f16", "shape": [m, n]},
        ],
        "params": [{"ptr": "A"}, {"ptr": "B"}, {"ptr": "C"}],
    });

    let dir = std::env::temp_dir().join(format!(
        "revolta-rdna4-{}-{}",
        std::process::id(),
        LAUNCHES.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let kernel_path = dir.join("gemm_fp16.s");
    std::fs::write(&kernel_path, source).unwrap();

    let input = KernelInput {
        kernel_path,
        kernel_name: None,
        launch_source: LaunchSource::InlineJson(launch.to_string()),
    };
    let result = verify(&input);
    std::fs::remove_dir_all(&dir).unwrap();
    result
}

/// The last LDS store of each of the f16 GEMM's two barrier exchanges. Behind it the wave waits
/// for its stores (`s_wait_dscnt 0x0`), signals the barrier and waits for the other waves.
const GEMM_FP16_LAST_STORES: [&str; 2] = [
    "ds_store_b128 v175, v[144:147] offset:1536",
    "ds_store_b128 v175, v[234:237] offset:17920",
];

/// The f16 GEMM's text without the instruction `line` of its barrier exchange `exchange`.
pub fn gemm_fp16_without(exchange: usize, line: &str) -> String {
    let source = rdna4_fixture!("success/gemm_fp16");
    let store = GEMM_FP16_LAST_STORES[exchange];
    let as_built =
        format!("\t{store}\n\ts_wait_dscnt 0x0\n\ts_barrier_signal -1\n\ts_barrier_wait -1\n");
    let changed = as_built.replace(&format!("\t{line}\n"), "");

    assert_eq!(source.matches(&as_built).count(), 1, "exchange {exchange}");
    assert_ne!(changed, as_built, "exchange {exchange} has no {line}");
    source.replace(&as_built, &changed)
}
