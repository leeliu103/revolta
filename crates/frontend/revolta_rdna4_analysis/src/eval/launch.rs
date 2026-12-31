//! The initial waves of a workgroup launched under the AMDHSA calling convention.

use std::collections::BTreeMap;

use id_collections::IdVec;
use revolta_expr::symbolic_full::ExprArena;

use crate::ir::{LoweredKernel, Sgpr, Vgpr};

use super::EvalError;
use super::wave::{LANES, WaveId, WaveRegisters, WaveState};

/// Launch inputs of the workgroup Revolta analyzes.
#[derive(Debug, Clone, Copy)]
pub struct WorkgroupLaunch {
    /// Address of the buffer containing the kernel's arguments.
    pub kernarg_address: u64,
    /// Number of work-items along X, Y, and Z in this workgroup.
    pub workgroup_size: (u32, u32, u32),
    /// This workgroup's X, Y, and Z coordinates in the grid.
    pub workgroup_id: (u32, u32, u32),
    /// Number of workgroups along X, Y, and Z in the grid.
    pub grid_size: (u32, u32, u32),
    /// LDS bytes the dispatch allocates past the descriptor's fixed group segment, as
    /// Triton's launcher allocates its kernels' shared memory.
    pub dynamic_lds_bytes: u32,
}

/// Create every wave of the workgroup at the kernel's first instruction, with the requested
/// launch registers written and other registers unwritten.
pub(crate) fn initialize_waves(
    kernel: &LoweredKernel,
    launch: &WorkgroupLaunch,
    arena: &mut ExprArena,
) -> Result<IdVec<WaveId, WaveState>, EvalError> {
    if !crate::lower::targets_gfx1201(&kernel.target) {
        return Err(EvalError::Launch {
            message: format!("unsupported target {:?}", kernel.target),
        });
    }
    // Validate the workgroup size. Its work-items lie along X, the one index a lane is given.
    let lanes = LANES as u32;
    let (workitems, size_y, size_z) = launch.workgroup_size;
    let full_waves = (lanes..=1024).contains(&workitems) && workitems.is_multiple_of(lanes);
    if (size_y, size_z) != (1, 1) || !full_waves {
        return Err(EvalError::Launch {
            message: "expected a workgroup of 32 to 1024 work-items along X in full waves".into(),
        });
    }

    // Validate that the selected workgroup is located inside a nonempty grid.
    let (x, y, z) = launch.workgroup_id;
    let (grid_x, grid_y, grid_z) = launch.grid_size;
    if x >= grid_x || y >= grid_y || z >= grid_z {
        return Err(EvalError::Launch {
            message: "expected a workgroup ID inside a grid with nonzero dimensions".into(),
        });
    }

    reject_unsupported_inputs(&kernel.descriptor)?;

    // Read a required setting and check its supported range.
    let setting = |name: &str, max: u64| -> Result<u64, EvalError> {
        match kernel.descriptor.get(name).copied() {
            Some(value) if value <= max => Ok(value),
            Some(value) => Err(EvalError::Launch {
                message: format!("unsupported .amdhsa_{name} {value}"),
            }),
            // Required settings need to be explicitly provided in the kernel descriptor.
            None => Err(EvalError::Launch {
                message: format!("missing .amdhsa_{name}"),
            }),
        }
    };

    if setting("wavefront_size32", 1)? != 1 {
        return Err(EvalError::Launch {
            message: "unsupported .amdhsa_wavefront_size32 0".into(),
        });
    }

    // Read which launch inputs and register counts the descriptor requests.
    let kernarg_enabled = setting("user_sgpr_kernarg_segment_ptr", 1)? != 0;
    let user_sgprs = setting("user_sgpr_count", 16)?;
    setting("system_vgpr_workitem_id", 0)?;

    // The ABI's user SGPRs before the argument pointer, then those after it, two each. The
    // dispatch and queue pointers and the dispatch ID are left unwritten: reading one fails.
    let enabled = |name: &str| match kernel.descriptor.get(name).copied() {
        None | Some(0) => Ok(0),
        Some(1) => Ok(2),
        Some(value) => Err(EvalError::Launch {
            message: format!("unsupported .amdhsa_{name} {value}"),
        }),
    };
    let before_kernarg = enabled("user_sgpr_dispatch_ptr")? + enabled("user_sgpr_queue_ptr")?;
    let after_kernarg = enabled("user_sgpr_dispatch_id")?;
    let kernarg_sgprs = if kernarg_enabled { 2 } else { 0 };
    // Preloaded arguments take the last user SGPRs. They stay unwritten: the compatibility
    // prologue LLVM emits before the kernel body loads the same dwords from the argument buffer.
    let preloaded = kernel
        .descriptor
        .get("user_sgpr_kernarg_preload_length")
        .copied()
        .unwrap_or(0);
    if preloaded != 0 && !kernarg_enabled {
        return Err(EvalError::Launch {
            message: "preloaded kernel arguments need the kernarg segment pointer".into(),
        });
    }
    if user_sgprs != before_kernarg + kernarg_sgprs + after_kernarg + preloaded {
        return Err(EvalError::Launch {
            message: ".amdhsa_user_sgpr_count must match the enabled user SGPRs".into(),
        });
    }
    let kernarg_sgpr = before_kernarg as u8;

    if kernarg_enabled && !launch.kernarg_address.is_multiple_of(16) {
        return Err(EvalError::Launch {
            message: "kernarg address must be 16-byte aligned".into(),
        });
    }

    let mut waves = Vec::new();
    for wave in (0..workitems / lanes).map(WaveId) {
        // Initialize scalar registers with the requested launch inputs.
        let mut registers = WaveRegisters::default();
        if kernarg_enabled {
            // Split the 64-bit address across two SGPRs, the low word first.
            let low = arena.int((launch.kernarg_address & u64::from(u32::MAX)) as i64);
            let high = arena.int((launch.kernarg_address >> 32) as i64);
            registers.write_sgpr(Sgpr(kernarg_sgpr), low)?;
            registers.write_sgpr(Sgpr(kernarg_sgpr + 1), high)?;
        }

        // gfx1201 hands over the workgroup's X in ttmp9, whichever IDs the descriptor enables.
        let x = arena.int(i64::from(x));
        registers.write_sgpr(Sgpr::TTMP9, x)?;

        // Initialize each lane's work-item index along X in v0.
        for lane in 0..LANES {
            let id = arena.int(i64::from(wave.0 * lanes + lane as u32));
            registers.write_vgpr(lane, Vgpr(0), id)?;
        }

        waves.push(WaveState::new(registers));
    }
    Ok(IdVec::from_vec(waves))
}

/// Reject a descriptor that enables a launch input or mode this initializer cannot provide.
/// Such a setting is accepted only when it is 0, i.e. explicitly disabled.
fn reject_unsupported_inputs(descriptor: &BTreeMap<String, u64>) -> Result<(), EvalError> {
    for (setting, &value) in descriptor {
        let unsupported = match setting.as_str() {
            // Read and checked by `initialize_waves`.
            "user_sgpr_count"
            | "user_sgpr_dispatch_ptr"
            | "user_sgpr_queue_ptr"
            | "user_sgpr_dispatch_id"
            | "user_sgpr_kernarg_segment_ptr"
            | "user_sgpr_kernarg_preload_length" => false,
            // Only the compatibility prologue reads it, as the offset of the dwords it loads.
            "user_sgpr_kernarg_preload_offset" => false,
            // gfx1201 passes the workgroup IDs in ttmp9 and ttmp7, not in SGPRs the descriptor
            // assigns.
            "system_sgpr_workgroup_id_x"
            | "system_sgpr_workgroup_id_y"
            | "system_sgpr_workgroup_id_z" => false,
            // Every other SGPR input, such as the private segment buffer or workgroup info.
            other => other.starts_with("user_sgpr_") || other.starts_with("system_sgpr_"),
        };
        if unsupported && value != 0 {
            return Err(EvalError::Launch {
                message: format!("unsupported .amdhsa_{setting} {value}"),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::parse::parse_kernel;
    use crate::ir::InstrId;
    use crate::lower::lower_kernel;

    const COPY: &str = include_str!("../../../../revolta_pipeline/tests/rdna4/success/copy.s");

    fn launch(workitems: u32) -> WorkgroupLaunch {
        WorkgroupLaunch {
            kernarg_address: 0x1000,
            workgroup_size: (workitems, 1, 1),
            workgroup_id: (0, 0, 0),
            grid_size: (1, 1, 1),
            dynamic_lds_bytes: 0,
        }
    }

    fn waves(
        source: &str,
        workitems: u32,
        arena: &mut ExprArena,
    ) -> Result<IdVec<WaveId, WaveState>, EvalError> {
        let kernel = lower_kernel(&parse_kernel(source, "copy").unwrap()).unwrap();
        initialize_waves(&kernel, &launch(workitems), arena)
    }

    fn launch_error(source: &str, workitems: u32) -> String {
        match waves(source, workitems, &mut ExprArena::new()).unwrap_err() {
            EvalError::Launch { message } => message,
            error => panic!("expected a launch error, found {error}"),
        }
    }

    #[test]
    fn initializes_the_copy_kernel() {
        let mut arena = ExprArena::new();
        let waves = waves(COPY, 64, &mut arena).unwrap();
        assert_eq!(waves.len(), 2);

        // The second wave holds work-items 32 to 63.
        let wave = &waves[WaveId(1)];
        assert_eq!(wave.pc, InstrId(0));

        let sgpr = |reg| wave.registers.read_sgpr(Sgpr(reg));
        assert_eq!(arena.as_int_const(sgpr(0).unwrap()), Some(0x1000));
        assert_eq!(arena.as_int_const(sgpr(1).unwrap()), Some(0));
        assert_eq!(sgpr(2), Err(EvalError::UninitializedSgpr(Sgpr(2))));

        let vgpr = |lane, reg| wave.registers.read_vgpr(lane, Vgpr(reg));
        assert_eq!(arena.as_int_const(vgpr(0, 0).unwrap()), Some(32));
        assert_eq!(arena.as_int_const(vgpr(31, 0).unwrap()), Some(63));
        assert_eq!(
            vgpr(0, 1),
            Err(EvalError::UninitializedVgpr {
                lane: 0,
                reg: Vgpr(1)
            })
        );
    }

    #[test]
    fn a_wave_starts_with_its_workgroups_x_in_ttmp9() {
        let kernel = lower_kernel(&parse_kernel(COPY, "copy").unwrap()).unwrap();
        let third = WorkgroupLaunch {
            workgroup_id: (2, 0, 0),
            grid_size: (3, 1, 1),
            ..launch(32)
        };
        let mut arena = ExprArena::new();

        let waves = initialize_waves(&kernel, &third, &mut arena).unwrap();
        let x = waves[WaveId(0)].registers.read_sgpr(Sgpr::TTMP9).unwrap();
        assert_eq!(arena.as_int_const(x), Some(2));
    }

    #[test]
    fn rejects_launches_it_cannot_provide() {
        let along_x = "expected a workgroup of 32 to 1024 work-items along X in full waves";
        assert_eq!(launch_error(COPY, 33), along_x);

        let kernel = lower_kernel(&parse_kernel(COPY, "copy").unwrap()).unwrap();
        let rows = WorkgroupLaunch {
            workgroup_size: (32, 2, 1),
            ..launch(32)
        };
        let refused = EvalError::Launch {
            message: along_x.into(),
        };
        let waves = initialize_waves(&kernel, &rows, &mut ExprArena::new());
        assert_eq!(waves.err(), Some(refused));

        let with_y = COPY.replace(
            ".amdhsa_system_vgpr_workitem_id 0",
            ".amdhsa_system_vgpr_workitem_id 1",
        );
        assert_eq!(
            launch_error(&with_y, 32),
            "unsupported .amdhsa_system_vgpr_workitem_id 1"
        );

        let wave64 = COPY.replace(".amdhsa_wavefront_size32 1", ".amdhsa_wavefront_size32 0");
        assert_eq!(
            launch_error(&wave64, 32),
            "unsupported .amdhsa_wavefront_size32 0"
        );

        let with_queue_ptr = COPY.replace(
            ".amdhsa_user_sgpr_queue_ptr 0",
            ".amdhsa_user_sgpr_queue_ptr 1",
        );
        assert_eq!(
            launch_error(&with_queue_ptr, 32),
            ".amdhsa_user_sgpr_count must match the enabled user SGPRs"
        );
    }
}
