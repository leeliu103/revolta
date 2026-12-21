//! Symbolic execution of RDNA 4 instructions.

mod wave;

pub use crate::error::EvalError;
pub use wave::{WaveId, WaveRegisters, WaveState};
