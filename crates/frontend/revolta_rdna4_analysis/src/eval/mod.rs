//! Symbolic execution of RDNA 4 instructions.

mod arithm;
mod buffer;
mod global;
mod interp;
mod launch;
mod record;
mod scalar;
mod wave;
mod word;

pub use crate::error::EvalError;
pub use global::{ArrayDef, ArrayKind, Element};
pub(crate) use interp::Interpreter;
pub use interp::Terminal;
pub use launch::WorkgroupLaunch;
pub use wave::WaveId;
