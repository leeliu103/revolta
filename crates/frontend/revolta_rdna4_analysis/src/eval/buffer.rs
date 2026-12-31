//! Raw buffer loads and stores for a single lane.
//! A buffer resource defines the base address and bounds of each access to global memory.

use std::ops::Range;

use crate::ir::{BufferAddress, Sgpr, Vgpr};

use super::wave::WaveId;
use super::word::Word;
use super::{EvalError, Interpreter};

/// The fields of a buffer resource that an untyped raw access uses: the 48-bit base address
/// and the buffer's size in bytes, its `num_records`. Under out-of-bounds select 3 a raw
/// access's address and range check ignore the stride (RDNA 4 guide 9.4.1).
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

    /// Locate the bytes `bytes` of `lane`'s access, which lie inside the buffer only as a whole.
    fn buffer_range(
        &self,
        wave: WaveId,
        lane: usize,
        address: BufferAddress,
        bytes: Range<u64>,
    ) -> Result<BufferRange, EvalError> {
        let resource = self.buffer_resource(wave, address.rsrc)?;
        let registers = &self.waves[wave].registers;
        let vgpr_offset =
            registers.read_concrete_address_vgpr(&self.arena, lane, address.vgpr_offset)?;
        let access_offset = u64::from(vgpr_offset) + address.imm_offset.bytes();

        if access_offset + bytes.end > resource.size {
            return Ok(BufferRange::Outside);
        }
        let start = resource
            .base
            .checked_add(access_offset + bytes.start)
            .ok_or(EvalError::AddressOverflow)?;
        Ok(BufferRange::Inside(start))
    }

    /// Load one word per register of `dst`, pending until a wait on the load counter
    /// establishes the load's completion. gfx1201 checks the range of each word by itself: a
    /// word outside the buffer reads zero.
    pub(super) fn buffer_load(
        &mut self,
        wave: WaveId,
        lane: usize,
        address: BufferAddress,
        dst: &[Vgpr],
    ) -> Result<(), EvalError> {
        let mut values = Vec::with_capacity(dst.len());
        for word in 0..dst.len() as u64 {
            let bytes = 4 * word..4 * word + 4;
            values.push(match self.buffer_range(wave, lane, address, bytes)? {
                BufferRange::Inside(start) => self.global.load_dword(start, &mut self.arena)?,
                BufferRange::Outside => Word::Value(self.arena.int(0)),
            });
        }
        self.waves[wave]
            .registers
            .start_vector_load(lane, dst, &values)
    }

    /// The word of each register of `src` with its global address. gfx1201 checks the range of
    /// each word by itself: a word outside the buffer is not stored.
    pub(super) fn buffer_store_words(
        &self,
        wave: WaveId,
        lane: usize,
        address: BufferAddress,
        src: &[Vgpr],
    ) -> Result<Vec<(u64, Word)>, EvalError> {
        let mut words = Vec::new();
        for (word, &reg) in (0u64..).zip(src) {
            let bytes = 4 * word..4 * word + 4;
            let BufferRange::Inside(start) = self.buffer_range(wave, lane, address, bytes)? else {
                continue;
            };
            let value = self.waves[wave].registers.read_vgpr_word(lane, reg)?;
            words.push((start, value));
        }
        Ok(words)
    }
}
