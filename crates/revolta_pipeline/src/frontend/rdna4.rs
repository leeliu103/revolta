//! Execute one workgroup of an AMD gfx1201 launch at a time and record its event graph. A
//! workgroup runs alike whatever the others store: it loads only input arrays, which no store
//! writes.

use revolta_common::logging::info;
use revolta_common::timing::timed;
use revolta_rdna4_analysis::frontend::parse::parse_kernel;
use revolta_rdna4_analysis::{Rdna4AnalysisConfig, Terminal, WorkgroupLaunch, analyze};
use serde_json::{Map, Value};

use super::{FrontendError, FrontendFailure, KernelExecution, select_kernel_name};

/// Whether an AMD assembly source is a gfx1201 kernel, which this frontend executes.
pub(super) fn accepts(source: &str) -> bool {
    revolta_rdna4_analysis::declares_gfx1201(source)
}

/// How many workgroups the launch's grid has: a row along X, each numbered by its X.
pub(super) fn workgroups(launch: &Map<String, Value>) -> Result<u32, FrontendFailure> {
    let config = Rdna4AnalysisConfig::from_launch(launch).map_err(FrontendError::Launch)?;
    Ok(config.launch.grid_size.0)
}

/// The default kernel is the source's only `.amdhsa_kernel` descriptor.
pub(super) fn execute(
    source: &str,
    kernel: Option<&str>,
    launch: &Map<String, Value>,
    workgroup: u32,
) -> Result<KernelExecution, FrontendFailure> {
    let config = Rdna4AnalysisConfig::from_launch(launch).map_err(FrontendError::Launch)?;
    let workgroup_id = (workgroup, 0, 0);
    let workgroup_launch = WorkgroupLaunch {
        workgroup_id,
        ..config.launch
    };
    let selected_kernel = select_kernel_name(kernel, || parse_kernel_descriptors(source))?;

    let (parsed_kernel, parse) = timed(|| parse_kernel(source, &selected_kernel));
    let parsed_kernel = parsed_kernel.map_err(|message| FrontendFailure::Parse {
        title: "RDNA 4 assembly parse error".into(),
        message: Some(message),
        span: None,
    })?;

    let (wg_x, wg_y, wg_z) = config.launch.workgroup_size;
    info!(
        "[analysis] RDNA 4 kernel '{selected_kernel}': running workgroup {workgroup} \
         ({wg_x}x{wg_y}x{wg_z} work-items) and extracting its event graph"
    );

    let (analysis, execute) = timed(|| {
        analyze(
            &parsed_kernel,
            &workgroup_launch,
            &config.kernarg,
            &config.arrays,
        )
    });
    let analysis = analysis.map_err(|e| FrontendError::Analysis(e.to_string()))?;

    let outputs = analysis
        .symbolic_outputs
        .ok_or_else(|| match &analysis.terminal {
            Terminal::Aborted { wave, pc, error } => {
                let opcode = parsed_kernel
                    .instructions
                    .get(pc.0 as usize)
                    .map_or("?", |instruction| instruction.opcode.as_str());

                format!(
                    "wave {} aborted at instruction {} ({opcode}): {error}",
                    wave.0, pc.0
                )
            }
            Terminal::Completed => "the run completed without outputs".into(),
        });

    Ok(KernelExecution {
        outputs,
        graph: analysis.graph,
        parse,
        execute,
    })
}

fn parse_kernel_descriptors(source: &str) -> Vec<String> {
    source
        .lines()
        .filter_map(|line| {
            let (directive, name) = line.trim().split_once(char::is_whitespace)?;
            (directive == ".amdhsa_kernel").then(|| name.trim().to_string())
        })
        .collect()
}
