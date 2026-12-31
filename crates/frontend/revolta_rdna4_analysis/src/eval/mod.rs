//! Symbolic execution of RDNA 4 instructions.

mod arithm;
mod barrier;
mod buffer;
mod declarations;
mod ds;
mod global;
mod interp;
mod launch;
mod lds;
mod record;
mod scalar;
mod store;
mod wave;
mod wmma;
mod word;

pub use crate::error::{BarrierMisuse, EvalError};
pub use global::{ArrayDef, ArrayKind, Element};
pub(crate) use interp::Interpreter;
pub use interp::Terminal;
pub use launch::WorkgroupLaunch;
pub use lds::{LdsLaneAccess, LdsRace};
pub use wave::WaveId;
