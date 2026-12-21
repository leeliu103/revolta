//! RDNA 4 kernel analysis for Revolta.

pub mod frontend;

mod analysis;
mod error;
mod eval;
mod ir;
mod lower;

pub use analysis::{AnalysisError, AnalysisResult, analyze};
pub use eval::{
    ArrayDef, ArrayKind, EvalError, GlobalMemory, Interpreter, Terminal, WaveId, WaveRegisters,
    WaveState, WorkgroupLaunch, initialize_waves,
};
pub use ir::{
    BinOp, GlobalAddress, GlobalLoadDst, GlobalStoreSrc, InstrId, LoweredInstr, LoweredKernel,
    ScalarLoadDst, Sgpr, Vgpr, Vop3Src,
};
pub use lower::{LowerError, lower_kernel};
