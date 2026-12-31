//! RDNA 4 kernel analysis for Revolta.

pub mod frontend;

mod ir;

pub use ir::{
    BinOp, GlobalAddress, GlobalLoadDst, GlobalStoreSrc, InstrId, LoweredInstr, LoweredKernel,
    ScalarLoadDst, Sgpr, Vgpr, Vop3Src,
};
