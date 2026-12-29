//! Errors from executing RDNA 4 instructions.

use std::fmt;

use crate::eval::LdsRace;
use crate::ir::{Sgpr, Vgpr};

/// A use of the workgroup barrier outside "each wave signals once, then waits" (RDNA 4 guide
/// 5.6), which the model does not follow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarrierMisuse {
    /// A second `s_barrier_signal` with no `s_barrier_wait` since the first.
    SignalTwice,
    /// An `s_barrier_wait` with no `s_barrier_signal` since the wave's last wait.
    WaitWithoutSignal,
    /// A wave exits on a signal it did not wait for, and a wave waits for that signal's phase
    /// or a later one.
    SignalThenExit,
}

#[derive(Debug, PartialEq, Eq)]
pub enum EvalError {
    UninitializedSgpr(Sgpr),
    UninitializedVgpr { lane: usize, reg: Vgpr },
    UninitializedVcc { lane: usize },
    UninitializedScc,
    SymbolicWord { lane: usize },
    SymbolicSgpr(Sgpr),
    SymbolicVcc { lane: usize },
    InvalidFloatVgpr { lane: usize, reg: Vgpr },
    Bf16Halves { lane: usize, reg: Vgpr },
    InvalidFloatSgpr(Sgpr),
    InvalidFloatConstant(u32),
    LdsAccess { address: u64, size: u32 },
    UninitializedLds { address: u32 },
    LdsRace(LdsRace),
    PendingSgpr(Sgpr),
    PendingVgpr { lane: usize, reg: Vgpr },
    InvalidAddressRegister(Sgpr),
    InvalidAddressVgpr { lane: usize, reg: Vgpr },
    AddressOverflow,
    UnsupportedBufferResource { reason: &'static str },
    KernargRead { address: u64 },
    GlobalRead { address: u64 },
    GlobalWrite { address: u64 },
    InvalidFloatOutput { address: u64 },
    InvalidIntegerOutput { address: u64 },
    InvalidBf16Output { address: u64 },
    BarrierMisuse(BarrierMisuse),
    UnsupportedInstruction,
    MissingEndPgm,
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
            Self::UninitializedVcc { lane } => write!(f, "uninitialized VCC bit in lane {lane}"),
            Self::UninitializedScc => write!(f, "uninitialized SCC"),
            Self::SymbolicWord { lane } => {
                write!(
                    f,
                    "integer operand in lane {lane} must be a concrete 32-bit word"
                )
            }
            Self::SymbolicSgpr(reg) => {
                write!(
                    f,
                    "scalar register s{} must contain a concrete 32-bit word",
                    reg.0
                )
            }
            Self::SymbolicVcc { lane } => {
                write!(
                    f,
                    "VCC bit in lane {lane} must be concrete to form a lane mask"
                )
            }
            Self::InvalidFloatVgpr { lane, reg } => {
                write!(
                    f,
                    "f32 operand v{} in lane {lane} must not be a NaN or wider than 32 bits",
                    reg.0
                )
            }
            Self::Bf16Halves { lane, reg } => write!(
                f,
                "v{} in lane {lane} holds two bf16 halves, which this instruction does not read",
                reg.0
            ),
            Self::InvalidFloatSgpr(reg) => {
                write!(
                    f,
                    "scalar register s{} must hold an f32 other than a NaN",
                    reg.0
                )
            }
            Self::InvalidFloatConstant(bits) => {
                write!(f, "f32 constant {bits:#x} must not be a NaN")
            }
            Self::LdsAccess { address, size } => {
                write!(
                    f,
                    "LDS access at {address:#x} is misaligned or outside the {size}-byte allocation"
                )
            }
            Self::UninitializedLds { address } => {
                write!(f, "LDS read at {address:#x} of a word no wave has written")
            }
            Self::LdsRace(race) => write!(f, "{race}"),
            Self::PendingSgpr(reg) => write!(f, "scalar register s{} has a pending load", reg.0),
            Self::PendingVgpr { lane, reg } => {
                write!(
                    f,
                    "vector register v{} in lane {lane} has a pending load",
                    reg.0
                )
            }
            Self::InvalidAddressRegister(reg) => {
                write!(
                    f,
                    "address register s{} must contain a concrete 32-bit word",
                    reg.0
                )
            }
            Self::InvalidAddressVgpr { lane, reg } => {
                write!(
                    f,
                    "address register v{} in lane {lane} must contain a concrete 32-bit word",
                    reg.0
                )
            }
            Self::AddressOverflow => write!(f, "memory address overflows 64 bits"),
            Self::UnsupportedBufferResource { reason } => {
                write!(f, "unsupported buffer resource: {reason}")
            }
            Self::KernargRead { address } => {
                write!(
                    f,
                    "scalar read at {address:#x} is outside the kernel argument buffer"
                )
            }
            Self::GlobalRead { address } => {
                write!(
                    f,
                    "4-byte read at {address:#x} is not an element of an input array"
                )
            }
            Self::GlobalWrite { address } => {
                write!(
                    f,
                    "4-byte write at {address:#x} is not an element of an output array"
                )
            }
            Self::InvalidFloatOutput { address } => {
                write!(
                    f,
                    "f32 output at {address:#x} must not be a NaN or wider than 32 bits"
                )
            }
            Self::InvalidIntegerOutput { address } => {
                write!(
                    f,
                    "u32 output at {address:#x} must be a concrete 32-bit word"
                )
            }
            Self::InvalidBf16Output { address } => write!(
                f,
                "the word stored to the bf16 output at {address:#x} is not two bf16 values"
            ),
            Self::BarrierMisuse(BarrierMisuse::SignalTwice) => {
                write!(
                    f,
                    "s_barrier_signal signals again before the wave waited for its previous signal"
                )
            }
            Self::BarrierMisuse(BarrierMisuse::WaitWithoutSignal) => {
                write!(
                    f,
                    "s_barrier_wait has no preceding s_barrier_signal of its wave to wait for"
                )
            }
            Self::BarrierMisuse(BarrierMisuse::SignalThenExit) => {
                write!(
                    f,
                    "a wave exits on an s_barrier_signal it did not wait for while a wave waits \
                     at the barrier, which can leave the barrier unusable"
                )
            }
            Self::UnsupportedInstruction => write!(f, "unsupported instruction"),
            Self::MissingEndPgm => {
                write!(
                    f,
                    "execution ran past the last instruction without s_endpgm"
                )
            }
            Self::Launch { message } => write!(f, "invalid launch: {message}"),
        }
    }
}

impl std::error::Error for EvalError {}
