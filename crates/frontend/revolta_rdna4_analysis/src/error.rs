//! Errors from executing RDNA 4 instructions.

use std::fmt;

use crate::ir::{Sgpr, Vgpr};

#[derive(Debug, PartialEq, Eq)]
pub enum EvalError {
    UninitializedSgpr(Sgpr),
    UninitializedVgpr { lane: usize, reg: Vgpr },
    PendingSgpr(Sgpr),
    PendingVgpr { lane: usize, reg: Vgpr },
    Launch { message: String },
}

// Stringify evaluation error types.
impl fmt::Display for EvalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UninitializedSgpr(reg) => write!(f, "uninitialized scalar register s{}", reg.0),
            Self::UninitializedVgpr { lane, reg } => {
                write!(f, "uninitialized vector register v{} in lane {lane}", reg.0)
            }
            Self::PendingSgpr(reg) => write!(f, "scalar register s{} has a pending load", reg.0),
            Self::PendingVgpr { lane, reg } => {
                write!(
                    f,
                    "vector register v{} in lane {lane} has a pending load",
                    reg.0
                )
            }
            Self::Launch { message } => write!(f, "invalid launch: {message}"),
        }
    }
}

impl std::error::Error for EvalError {}
