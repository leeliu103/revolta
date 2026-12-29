//! RDNA 4 kernel analysis for Revolta.

pub mod frontend;

mod analysis;
mod error;
mod eval;
mod ir;
mod launch;
mod lower;

pub use analysis::{AnalysisError, AnalysisResult, Rdna4AnalysisConfig, analyze};
pub use eval::{
    ArrayDef, ArrayKind, BarrierMisuse, Element, EvalError, LdsLaneAccess, LdsRace, OutputType,
    Terminal, WaveId, WorkgroupLaunch,
};
pub use ir::{
    BinOp, BranchCondition, BufferAddress, BufferImmOffset, BufferLoadDst, BufferStoreSrc, CmpOp,
    CmpPredicate, DsLoadDst, DsStoreData, DualHalf, GlobalAddress, GlobalLoadDst, GlobalStoreSrc,
    InstrId, LaneMask, LoweredInstr, LoweredKernel, ScalarCmp64Op, ScalarCmpOp, ScalarLoadDst,
    ScalarOp32, ScalarOp64, ScalarSrc, ScalarSrc64, Sgpr, Signedness, TernaryOp, UnaryOp, Vgpr,
    Vop3Src,
};
pub use lower::{LowerError, declares_gfx1201, lower_kernel};
