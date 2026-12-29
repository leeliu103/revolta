//! Raw buffer loads and stores for a single lane.
//! A buffer resource defines the base address and bounds of each access to global memory.

use revolta_expr::symbolic_full::Real;

use crate::ir::{BufferAddress, ScalarSrc, Sgpr, Vgpr};

use super::wave::WaveId;
use super::word::Word;
use super::{EvalError, Interpreter};

/// The fields of a buffer resource that an untyped raw access uses: the 48-bit base address
/// and the buffer's size in bytes, its `num_records`. Under out-of-bounds select 3 a raw
/// access's address and range check ignore the stride (RDNA 4 ISA §9.4.1).
struct BufferResource {
    base: u64,
    size: u64,
}

/// Where a lane's access lies relative to the buffer.
enum BufferRange {
    /// The global address of its first byte.
    Inside(u64),
    Outside,
}

impl Interpreter<'_> {
    /// Decode the resource in four SGPRs, rejecting a swizzled or thread-indexed one, any
    /// out-of-bounds select but 3 and an unbound format, which this model does not cover.
    fn buffer_resource(&self, wave: WaveId, rsrc: [Sgpr; 4]) -> Result<BufferResource, EvalError> {
        let registers = &self.waves[wave].registers;
        let base_low = registers.read_sgpr_word(&self.arena, rsrc[0])?;
        let word1 = registers.read_sgpr_word(&self.arena, rsrc[1])?;
        let num_records = registers.read_sgpr_word(&self.arena, rsrc[2])?;
        let word3 = registers.read_sgpr_word(&self.arena, rsrc[3])?;

        // Word 1 contains the upper address bits, stride, and the two swizzle bits.
        let base_high = word1 & 0xffff;
        let swizzle_enabled = (word1 >> 30) != 0;
        let add_tid_enabled = ((word3 >> 23) & 1) != 0;
        let oob_select = (word3 >> 28) & 3;
        let format = (word3 >> 12) & 0x3f;

        let unsupported = |reason| Err(EvalError::UnsupportedBufferResource { reason });
        if swizzle_enabled {
            return unsupported("swizzling enabled");
        }
        if add_tid_enabled {
            return unsupported("ADD_TID_ENABLE set");
        }
        if oob_select != 3 {
            return unsupported("OOB_SELECT is not 3");
        }
        if format == 0 {
            return unsupported("FORMAT is 0");
        }

        Ok(BufferResource {
            base: u64::from(base_low) | (u64::from(base_high) << 32),
            size: u64::from(num_records),
        })
    }

    /// Locate `lane`'s access of `access_size` bytes, two or four, which lies inside only as a
    /// whole.
    fn buffer_range(
        &self,
        wave: WaveId,
        lane: usize,
        address: BufferAddress,
        access_size: u64,
    ) -> Result<BufferRange, EvalError> {
        let resource = self.buffer_resource(wave, address.rsrc)?;
        let registers = &self.waves[wave].registers;
        let vgpr_offset = match address.vgpr_offset {
            Some(reg) => registers.read_concrete_address_vgpr(&self.arena, lane, reg)?,
            None => 0,
        };
        let soffset = match address.soffset {
            ScalarSrc::Sgpr(reg) => registers.read_sgpr_word(&self.arena, reg)?,
            ScalarSrc::Const(bits) => bits,
        };
        let buffer_offset =
            u64::from(vgpr_offset) + u64::from(soffset) + address.imm_offset.bytes();

        if buffer_offset + access_size > resource.size {
            return Ok(BufferRange::Outside);
        }
        let start = resource
            .base
            .checked_add(buffer_offset)
            .ok_or(EvalError::AddressOverflow)?;
        Ok(BufferRange::Inside(start))
    }

    /// Load 16 bits zero-extended: a bf16 element as the low half of a word whose high half is
    /// +0; zero outside the buffer.
    pub(super) fn buffer_load_u16(
        &mut self,
        wave: WaveId,
        lane: usize,
        address: BufferAddress,
        dst: Vgpr,
    ) -> Result<(), EvalError> {
        let value = match self.buffer_range(wave, lane, address, 2)? {
            BufferRange::Inside(start) => Word::Bf16 {
                low: self.global.load_bf16(start, &mut self.arena)?,
                high: self.arena.real(Real::zero()),
            },
            BufferRange::Outside => Word::Value(self.arena.int(0)),
        };
        self.waves[wave]
            .registers
            .start_vector_load(lane, &[dst], &[value])
    }

    /// Load one word into `dst`, zero outside the buffer, pending until a wait on the load
    /// counter establishes the load's completion.
    pub(super) fn buffer_load(
        &mut self,
        wave: WaveId,
        lane: usize,
        address: BufferAddress,
        dst: Vgpr,
    ) -> Result<(), EvalError> {
        let value = match self.buffer_range(wave, lane, address, 4)? {
            BufferRange::Inside(start) => self.global.load_dword(start, &mut self.arena)?,
            BufferRange::Outside => Word::Value(self.arena.int(0)),
        };
        self.waves[wave]
            .registers
            .start_vector_load(lane, &[dst], &[value])
    }

    /// Store the low bf16 half of `src` as one element of a bf16 output; nothing outside the
    /// buffer.
    pub(super) fn buffer_store_b16(
        &mut self,
        wave: WaveId,
        lane: usize,
        address: BufferAddress,
        src: Vgpr,
    ) -> Result<(), EvalError> {
        let BufferRange::Inside(start) = self.buffer_range(wave, lane, address, 2)? else {
            return Ok(());
        };
        let word = self.waves[wave].registers.read_vgpr_word(lane, src)?;
        let [low, _] = word
            .bf16_halves(&mut self.arena)
            .ok_or(EvalError::InvalidBf16Output { address: start })?;
        self.global.store_bf16(start, low)
    }
}
