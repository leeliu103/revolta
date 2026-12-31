//! Result types returned by race verification and solver backends.

use std::fmt;
use std::ops::AddAssign;
use std::time::Duration;

use revolta_expr::SymbolicOutputs;
use revolta_graph::{EventGraph, GraphReport};

use crate::frontend::Isa;

pub struct AnalyzedKernel {
    pub isa: Isa,

    /// Original kernel source text, used to map event spans back to source lines.
    pub source: String,

    /// The outputs and the graph are those of the last workgroup analyzed.
    pub workgroups: WorkgroupsAnalyzed,

    pub outputs: Result<SymbolicOutputs, String>,

    /// Only a prefix if execution aborted.
    pub graph: EventGraph,

    pub graph_report: GraphReport,
    pub stage_times: StageTimes,
}

pub struct KernelVerification<S> {
    pub kernel: AnalyzedKernel,
    pub solution: S,
    pub solve_time: Duration,
}

/// How many workgroups of a launch have been analyzed, in turn and each on its own, out of
/// those its frontend runs. The analysis ends at the first workgroup that fails a check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkgroupsAnalyzed {
    pub analyzed: u32,
    pub total: u32,
}

impl WorkgroupsAnalyzed {
    /// Whether the launch's last workgroup has been analyzed.
    pub fn is_complete(self) -> bool {
        self.analyzed >= self.total
    }

    /// The workgroup analyzed last: workgroups are numbered from 0 and analyzed in that order.
    pub fn last_analyzed(self) -> u32 {
        self.analyzed.saturating_sub(1)
    }
}

/// Time spent in each stage before solving (`execute` includes frontend IR lowering), summed
/// over the workgroups analyzed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StageTimes {
    pub parse: Duration,
    pub execute: Duration,
    pub graph: Duration,
    pub lift: Duration,
}

impl AddAssign for StageTimes {
    fn add_assign(&mut self, later: Self) {
        self.parse += later.parse;
        self.execute += later.execute;
        self.graph += later.graph;
        self.lift += later.lift;
    }
}

impl fmt::Debug for AnalyzedKernel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} kernel", self.isa)
    }
}
