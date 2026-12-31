//! Typed RDNA 4 instructions between lowering and execution.

use std::collections::BTreeMap;

use id_collections::{IdVec, id_type};

/// An instruction's position in its kernel body.
#[id_type]
pub struct InstrId(pub u32);

#[derive(Debug, Clone)]
pub struct LoweredKernel {
    pub name: String,
    pub target: String,
    pub instructions: IdVec<InstrId, LoweredInstr>,
    pub descriptor: BTreeMap<String, u64>,
}

/// A physical 32-bit scalar register; tuples retain their constituent registers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sgpr(pub u8);

impl Sgpr {
    /// ttmp8 and ttmp9, at their operand encodings 116 and 117, past the general-purpose
    /// SGPRs. A wave starts with its workgroup's X in ttmp9, and with its index in the
    /// workgroup in bits 29:25 of ttmp8.
    pub const TTMP8: Sgpr = Sgpr(116);
    pub const TTMP9: Sgpr = Sgpr(117);
}

/// A physical 32-bit vector register, with a separate value in each lane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Vgpr(pub u8);

/// A VOP3 source: a VGPR, an SGPR, or a constant whose 32 bits are the operand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vop3Src {
    Vgpr(Vgpr),
    Sgpr(Sgpr),
    Inline(u32),
}

/// The source of a scalar ALU instruction: an SGPR or a constant whose 32 bits are the operand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScalarSrc {
    Sgpr(Sgpr),
    Const(u32),
}

/// A 64-bit scalar ALU source: an aligned SGPR pair or a constant (a sign-extended inline
/// integer, or a 32-bit literal with a clear sign bit).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScalarSrc64 {
    Sgprs([Sgpr; 2]),
    Const(u64),
}

/// A 32-bit scalar ALU operation of two sources over words, with its effect on SCC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScalarOp32 {
    /// SCC is the signed overflow.
    AddI32,
    /// SCC is the signed overflow.
    SubI32,
    /// The low word of the product; SCC is unchanged.
    MulI32,
    /// The high word of the unsigned product; SCC is unchanged.
    MulHiU32,
    /// Signed minimum; SCC is whether src0 < src1.
    MinI32,
    /// Unsigned minimum; SCC is whether src0 < src1.
    MinU32,
    /// SCC is whether the result is nonzero, as for every op below.
    AndB32,
    XorB32,
    /// `src0 << src1`, using the count's low five bits.
    LShlB32,
    /// The logical `src0 >> src1`.
    LShrB32,
    /// The arithmetic `src0 >> src1`.
    AShrI32,
    /// The field of `src0` at bit `src1[4:0]`, `src1[22:16]` bits wide.
    BfeU32,
    /// `SCC ? src0 : src1`; SCC is unchanged.
    CSelectB32,
}

/// A scalar operation of one 32-bit source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScalarUnaryOp32 {
    /// `|src|`, signed; SCC is whether the result is nonzero.
    AbsI32,
}

/// A scalar operation of one source that reads or writes an f32; SCC is unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScalarUnaryOpF32 {
    /// The u32 source as an f32.
    CvtF32U32,
    /// The f32 source truncated toward zero and clamped to the u32 range.
    CvtU32F32,
    /// `1 / src`, the reciprocal integer division expansions use.
    RcpF32,
}

/// A 64-bit scalar shift; the count uses its low six bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScalarShift64 {
    LShlB64,
}

/// A scalar comparison of two words, which writes SCC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScalarCmpOp {
    LgU32,
    GeU32,
}

/// The condition of a conditional branch, which is uniform across the wave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BranchCondition {
    /// SCC is set.
    Scc1,
}

/// The SGPRs a scalar load writes, one per 32 bits: an aligned tuple of two or four.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScalarLoadDst {
    B64([Sgpr; 2]),
    B128([Sgpr; 4]),
}

/// The VGPRs a global load writes, one per 32 bits: a single VGPR.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlobalLoadDst {
    B32(Vgpr),
}

impl GlobalLoadDst {
    pub fn regs(&self) -> &[Vgpr] {
        match self {
            Self::B32(reg) => std::slice::from_ref(reg),
        }
    }
}

/// The VGPRs a global store reads, one per 32 bits: a single VGPR.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlobalStoreSrc {
    B32(Vgpr),
}

impl GlobalStoreSrc {
    pub fn regs(self) -> Vec<Vgpr> {
        match self {
            Self::B32(reg) => vec![reg],
        }
    }
}

/// The VGPRs a buffer load writes, one per 32 bits: a tuple of four.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BufferLoadDst {
    B128([Vgpr; 4]),
}

impl BufferLoadDst {
    pub fn regs(&self) -> &[Vgpr] {
        match self {
            Self::B128(regs) => regs,
        }
    }
}

/// The VGPRs a buffer store reads, one per 32 bits: a tuple of four.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BufferStoreSrc {
    B128([Vgpr; 4]),
}

impl BufferStoreSrc {
    pub fn regs(&self) -> &[Vgpr] {
        match self {
            Self::B128(regs) => regs,
        }
    }
}

/// The VGPRs a DS store reads at one address, one per 32 bits: a tuple of four.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DsStoreData {
    B128([Vgpr; 4]),
}

impl DsStoreData {
    pub fn regs(self) -> Vec<Vgpr> {
        match self {
            Self::B128(regs) => regs.to_vec(),
        }
    }
}

/// The VGPRs a DS load writes from one address, one per 32 bits: a tuple of four.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DsLoadDst {
    B128([Vgpr; 4]),
}

impl DsLoadDst {
    pub fn regs(&self) -> &[Vgpr] {
        match self {
            Self::B128(regs) => regs,
        }
    }
}

/// A global instruction's address in each lane: an SGPR-pair base plus a 32-bit VGPR offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlobalAddress {
    pub vaddr: Vgpr,
    pub saddr: [Sgpr; 2],
}

/// A raw buffer instruction's address in each lane: the byte offset in the lane's VGPR plus
/// the instruction's immediate byte offset, within the buffer the four-SGPR resource
/// describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BufferAddress {
    pub vgpr_offset: Vgpr,
    pub rsrc: [Sgpr; 4],
    pub imm_offset: BufferImmOffset,
}

/// A buffer instruction's unsigned 23-bit immediate byte offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BufferImmOffset(u32);

impl BufferImmOffset {
    pub const ZERO: Self = Self(0);

    pub fn new(bytes: i64) -> Option<Self> {
        u32::try_from(bytes)
            .ok()
            .filter(|bytes| *bytes <= 0x7f_ffff)
            .map(Self)
    }

    pub fn bytes(self) -> u64 {
        u64::from(self.0)
    }
}

/// A VOP2 operation of two sources, which reads its operands as words. Shifts use the count's
/// low five bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    And32,
    Or32,
    Xor32,
    /// `src1 << src0`.
    LShlRev32,
    /// The logical `src1 >> src0`.
    LShrRev32,
    /// The low word of `src0 + src1`.
    AddU32,
}

/// A 16-bit half of a 32-bit word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WordHalf {
    Low,
    High,
}

/// A VOP1 operation of one source, which reads it as a word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Mov32,
}

/// A VOP3 operation of three sources, which reads its operands as words. Shift counts and the
/// field offset and width use their low five bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TernaryOp {
    /// `(src0 << src1) | src2`.
    LShlOr32,
    /// `(src0 & src1) | src2`.
    AndOr32,
    /// Bit-field extract `(src0 >> src1) & ((1 << src2) - 1)`, sign-extended from its top bit.
    BfeI32,
}

/// One half of a dual instruction: an operation and the VGPR it writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DualHalf {
    Unary {
        op: UnaryOp,
        dst: Vgpr,
        src: Vop3Src,
    },
    Bin {
        op: BinOp,
        dst: Vgpr,
        src0: Vop3Src,
        src1: Vop3Src,
    },
}

impl DualHalf {
    pub fn dst(&self) -> Vgpr {
        match *self {
            Self::Unary { dst, .. } | Self::Bin { dst, .. } => dst,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoweredInstr {
    ScalarLoad {
        dst: ScalarLoadDst,
        base: [Sgpr; 2],
        offset: u32,
    },
    MovScalar32 {
        dst: Sgpr,
        src: ScalarSrc,
    },
    ScalarOp32 {
        op: ScalarOp32,
        dst: Sgpr,
        src0: ScalarSrc,
        src1: ScalarSrc,
    },
    /// `dst = op src`.
    ScalarUnary32 {
        op: ScalarUnaryOp32,
        dst: Sgpr,
        src: ScalarSrc,
    },
    /// `dst = op src`.
    ScalarUnaryF32 {
        op: ScalarUnaryOpF32,
        dst: Sgpr,
        src: ScalarSrc,
    },
    /// `dst = src0 * src1` over f32 values; SCC is unchanged.
    ScalarMulF32 {
        dst: Sgpr,
        src0: ScalarSrc,
        src1: ScalarSrc,
    },
    /// `dst = src0 + src1` over 64-bit words, wrapping; SCC is unchanged.
    AddScalar64 {
        dst: [Sgpr; 2],
        src0: ScalarSrc64,
        src1: ScalarSrc64,
    },
    /// `dst = src op shift`; SCC is whether the result is nonzero.
    ShiftScalar64 {
        op: ScalarShift64,
        dst: [Sgpr; 2],
        src: ScalarSrc64,
        shift: ScalarSrc,
    },
    ScalarCmp {
        op: ScalarCmpOp,
        src0: ScalarSrc,
        src1: ScalarSrc,
    },
    CondBranch {
        condition: BranchCondition,
        target: InstrId,
    },
    /// `dst = src0 op src1` in each lane.
    BinOp {
        op: BinOp,
        dst: Vgpr,
        src0: Vop3Src,
        src1: Vop3Src,
    },
    /// `dst = op src` in each lane.
    UnaryOp {
        op: UnaryOp,
        dst: Vgpr,
        src: Vop3Src,
    },
    /// The f32 `src` as an f16 in one half of `dst` in each lane; the other half stays.
    CvtF16F32 {
        dst: Vgpr,
        half: WordHalf,
        src: Vgpr,
    },
    /// `dst = op(src0, src1, src2)` in each lane.
    TernaryOp {
        op: TernaryOp,
        dst: Vgpr,
        srcs: [Vop3Src; 3],
    },
    /// Two operations issued as one instruction: in each lane both halves read their sources
    /// before either writes.
    Dual {
        halves: [DualHalf; 2],
    },
    /// `v_wmma_f32_16x16x16_f16`: `dst = src_a * src_b + src_c` over the 16x16 matrices that a
    /// wave's lanes hold together, f16 `src_a` and `src_b` and f32 `src_c` and `dst`.
    Wmma16x16x16F16 {
        dst: [Vgpr; 8],
        src_a: [Vgpr; 4],
        src_b: [Vgpr; 4],
        src_c: [Vgpr; 8],
    },
    GlobalLoad {
        dst: GlobalLoadDst,
        address: GlobalAddress,
    },
    GlobalStore {
        src: GlobalStoreSrc,
        address: GlobalAddress,
    },
    /// Words out of the buffer's range read as zero.
    BufferLoad {
        dst: BufferLoadDst,
        address: BufferAddress,
    },
    /// Words out of the buffer's range are not stored.
    BufferStore {
        src: BufferStoreSrc,
        address: BufferAddress,
    },
    /// Each lane stores `data` in the LDS at its address VGPR plus the byte `offset`.
    DsStore {
        addr: Vgpr,
        offset: u16,
        data: DsStoreData,
    },
    /// Each lane loads `dst` from the LDS at its address VGPR plus the byte `offset`.
    DsLoad {
        dst: DsLoadDst,
        addr: Vgpr,
        offset: u16,
    },
    /// An omitted counter is unconstrained, not an implicit wait for zero.
    WaitCnt {
        loadcnt: Option<u8>,
        dscnt: Option<u8>,
        kmcnt: Option<u8>,
    },
    /// `s_barrier_signal -1`: the wave arrives at the workgroup barrier and runs on.
    BarrierSignal,
    /// `s_barrier_wait -1`: waits until every wave of the workgroup that has not exited signaled
    /// the barrier since this wave's own signal.
    BarrierWait,
    /// A hint to the hardware or a wait for a hazard, which execution does not model.
    Nop,
    /// `s_sendmsg sendmsg(MSG_DEALLOC_VGPRS)`: the wave gives up its VGPRs, and may only end.
    DeallocVgprs,
    EndPgm,
}

impl LoweredInstr {
    /// The instruction's family, as the event graph's provenance names it.
    pub fn name(&self) -> &'static str {
        match self {
            Self::ScalarLoad { .. } => "s_load",
            Self::MovScalar32 { .. } => "s_mov_b32",
            Self::ScalarOp32 { .. } => "scalar op",
            Self::ScalarUnary32 { .. } => "scalar op (1 source)",
            Self::ScalarUnaryF32 { .. } => "scalar float op (1 source)",
            Self::ScalarMulF32 { .. } => "s_mul_f32",
            Self::AddScalar64 { .. } => "s_add_nc_u64",
            Self::ShiftScalar64 { .. } => "scalar shift (64-bit)",
            Self::ScalarCmp { .. } => "s_cmp",
            Self::CondBranch { .. } => "s_cbranch",
            Self::BinOp { .. } => "vector op",
            Self::UnaryOp { .. } => "vector op (1 source)",
            Self::CvtF16F32 { .. } => "v_cvt_f16_f32",
            Self::TernaryOp { .. } => "vector op (3 sources)",
            Self::Dual { .. } => "vector op (dual)",
            Self::Wmma16x16x16F16 { .. } => "v_wmma_f32_16x16x16_f16",
            Self::GlobalLoad { .. } => "global_load",
            Self::BufferLoad { .. } => "buffer_load",
            Self::GlobalStore { .. } => "global_store",
            Self::BufferStore { .. } => "buffer_store",
            Self::DsStore { .. } => "ds_store",
            Self::DsLoad { .. } => "ds_load",
            Self::WaitCnt { .. } => "s_wait",
            Self::BarrierSignal => "s_barrier_signal",
            Self::BarrierWait => "s_barrier_wait",
            Self::Nop => "s_nop",
            Self::DeallocVgprs => "s_sendmsg",
            Self::EndPgm => "s_endpgm",
        }
    }
}
