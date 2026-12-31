//! Pipeline entry points for frontend execution, graph checks, and solving.

use revolta_common::launch::LaunchFile;
use revolta_common::logging::info;
use revolta_common::timing::timed;
use revolta_expr::SymbolicOutputs;
use revolta_expr::lower::Lowering;
use revolta_graph::{EventGraph, GraphConclusion, check_graph};

use crate::backend::{Backend, CanonicalBackend, CanonicalSolution, LeanBackend, LeanSolution};
use crate::error::{EquivalenceFailure, PipelineError};
use crate::frontend::FrontendError;
use crate::input::{KernelInput, LoadedKernel, SpecInput};
use crate::result::{AnalyzedKernel, KernelVerification, StageTimes, WorkgroupsAnalyzed};
use crate::spec::Spec;
use crate::stores::StoredElements;

/// Check a kernel for data races and synchronization errors without a spec.
pub fn verify_race(kernel_input: &KernelInput) -> Result<AnalyzedKernel, PipelineError> {
    let launch = kernel_input.launch_source.load()?;
    let mut run = LaunchRun::load(kernel_input, launch)?;

    loop {
        let analyzed_kernel = analyze_next_workgroup(&mut run, Lowering::Folded)?;
        if analyzed_kernel.workgroups.is_complete() {
            return Ok(analyzed_kernel);
        }
    }
}

pub fn verify_kernel_canonical(
    kernel_input: &KernelInput,
    spec_input: &SpecInput,
    backend: &CanonicalBackend,
) -> Result<KernelVerification<CanonicalSolution>, PipelineError> {
    verify_kernel(kernel_input, spec_input, backend)
}

pub fn verify_kernel_lean(
    kernel_input: &KernelInput,
    spec_input: &SpecInput,
    backend: &LeanBackend,
) -> Result<KernelVerification<LeanSolution>, PipelineError> {
    verify_kernel(kernel_input, spec_input, backend)
}

fn verify_kernel<B>(
    kernel_input: &KernelInput,
    spec_input: &SpecInput,
    backend: &B,
) -> Result<KernelVerification<B::Solution>, PipelineError>
where
    B: Backend,
    B::Error: Into<EquivalenceFailure>,
{
    let launch = kernel_input.launch_source.load()?;

    // Load the spec first so an invalid spec fails before running the kernel.
    let spec = spec_input.load(&launch)?;
    let mut run = LaunchRun::load(kernel_input, launch)?;

    // A spec states a launch's whole output, which no single workgroup of several has.
    let workgroups = run.workgroups.total;
    if workgroups != 1 {
        let message =
            format!("a spec is compared with one workgroup, and the launch has {workgroups}");
        return Err(PipelineError::Frontend(FrontendError::Launch(message)));
    }
    let mut analyzed_kernel = analyze_next_workgroup(&mut run, B::LOWERING)?;

    let (solve_result, solve_time) =
        timed(|| solve_against_spec(&mut analyzed_kernel.outputs, &spec, backend));

    match solve_result {
        Ok(solution) => Ok(KernelVerification {
            kernel: analyzed_kernel,
            solution,
            solve_time,
        }),
        Err(cause) => Err(PipelineError::EquivalenceFailed {
            kernel: Box::new(analyzed_kernel),
            cause,
        }),
    }
}

/// A launch whose workgroups are analyzed in turn and each on its own.
struct LaunchRun<'a> {
    kernel_input: &'a KernelInput,
    launch: LaunchFile,
    kernel: LoadedKernel,
    workgroups: WorkgroupsAnalyzed,
    stage_times: StageTimes,
    stored: StoredElements,
}

impl<'a> LaunchRun<'a> {
    fn load(kernel_input: &'a KernelInput, launch: LaunchFile) -> Result<Self, PipelineError> {
        let kernel = kernel_input.load(&launch)?;
        let total = kernel.isa.workgroups(&launch.config).map_err(|err| {
            PipelineError::from_frontend(&kernel_input.kernel_path, &kernel.source, err)
        })?;

        Ok(Self {
            kernel_input,
            launch,
            kernel,
            workgroups: WorkgroupsAnalyzed { analyzed: 0, total },
            stage_times: StageTimes::default(),
            stored: StoredElements::default(),
        })
    }
}

/// Execute the launch's next workgroup, check its graph and lower its outputs. The workgroup
/// must store no element that an earlier one stored.
fn analyze_next_workgroup(
    run: &mut LaunchRun,
    lowering: Lowering,
) -> Result<AnalyzedKernel, PipelineError> {
    let loaded = &run.kernel;
    let workgroup = run.workgroups.analyzed;
    let execution = loaded
        .isa
        .execute(
            &loaded.source,
            loaded.kernel_name.as_deref(),
            &run.launch.config,
            workgroup,
        )
        .map_err(|err| {
            PipelineError::from_frontend(&run.kernel_input.kernel_path, &loaded.source, err)
        })?;

    let graph: EventGraph = execution.graph;
    info!(
        "[analysis] event graph extracted: {} events, trace {}",
        graph.events().len(),
        graph.terminal()
    );

    let (graph_report, graph_time) = timed(|| check_graph(&graph));
    info!("[graph] checks done in {:.3}s", graph_time.as_secs_f64());

    // Only a gfx1201 launch has several workgroups, and of its runs only an aborted one has no
    // outputs to record: the graph check below rejects it.
    let stored = match &execution.outputs {
        Ok(full_outputs) => run.stored.record(workgroup, &full_outputs.outputs),
        Err(_) => Ok(()),
    };

    let (outputs, lift_time) = timed(|| match execution.outputs {
        Ok(full_outputs) => full_outputs
            .lower_as(lowering)
            .map_err(|err| err.to_string()),
        Err(reason) => Err(reason),
    });

    run.workgroups.analyzed += 1;
    run.stage_times += StageTimes {
        parse: execution.parse,
        execute: execution.execute,
        graph: graph_time,
        lift: lift_time,
    };
    let analyzed_kernel = AnalyzedKernel {
        isa: loaded.isa,
        source: loaded.source.clone(),
        workgroups: run.workgroups,
        outputs,
        graph,
        graph_report,
        stage_times: run.stage_times,
    };

    if analyzed_kernel.graph_report.conclusion() != GraphConclusion::Verified {
        return Err(PipelineError::GraphCheckFailed(Box::new(analyzed_kernel)));
    }

    match stored {
        Ok(()) => Ok(analyzed_kernel),
        Err(conflict) => Err(PipelineError::StoreConflict {
            kernel: Box::new(analyzed_kernel),
            conflict,
        }),
    }
}

fn solve_against_spec<B>(
    outputs: &mut Result<SymbolicOutputs, String>,
    spec: &Spec,
    backend: &B,
) -> Result<B::Solution, EquivalenceFailure>
where
    B: Backend,
    B::Error: Into<EquivalenceFailure>,
{
    let kernel_outputs = outputs
        .as_mut()
        .map_err(|reason| EquivalenceFailure::OutputsUnavailable(reason.clone()))?;

    // Check the full output-index footprint first so sampling cannot hide missing writes.
    spec.verify_output_indices(kernel_outputs)?;

    backend.solve(kernel_outputs, spec).map_err(Into::into)
}
