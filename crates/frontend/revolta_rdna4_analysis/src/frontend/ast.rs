//! The parsed form of one compiled RDNA 4 kernel.

use std::collections::BTreeMap;

/// One kernel extracted from assembly produced by Clang.
#[derive(Debug, Clone)]
pub struct Kernel {
    pub name: String,
    /// The `.amdgcn_target` string.
    pub target: String,
    /// The kernel body in order.
    pub instructions: Vec<Instruction>,
    /// Each label of the body and the index of the instruction it precedes.
    pub labels: BTreeMap<String, usize>,
    /// The numeric `.amdhsa_*` settings of the kernel descriptor, keyed without the prefix.
    pub descriptor: BTreeMap<String, u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instruction {
    pub opcode: String,
    pub operands: Vec<Operand>,
    /// The second half of a dual instruction, written after `::` on the same line.
    pub second: Option<Box<Instruction>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegFile {
    Scalar,
    Vector,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operand {
    /// Inclusive register range; a single register has `first == last`.
    Reg {
        file: RegFile,
        first: u32,
        last: u32,
    },
    /// The low 16 bits of one VGPR, written `v3.l`.
    LowHalf(u32),
    /// A trap temporary register, `ttmp0` to `ttmp15`.
    Ttmp(u8),
    /// The low half of the vector condition code: one bit per lane of a 32-lane wave.
    VccLo,
    /// The `null` register: what an instruction writes to it is discarded.
    Null,
    /// An integer literal.
    Imm(i64),
    /// One of the inline float constants ±0.5, ±1.0, ±2.0 and ±4.0, as its f32 bits.
    InlineFloat(u32),
    /// A memory instruction's `offset:n` byte offset, which may be negative.
    Offset(i64),
    /// A memory instruction's `off` in place of an address register.
    Off,
    /// A buffer instruction's `offen` flag: its address VGPR is a byte offset.
    Offen,
    /// A branch target.
    Label(String),
}
