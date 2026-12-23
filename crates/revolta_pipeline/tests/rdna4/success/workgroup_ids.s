	.amdgcn_target "amdgcn-amd-amdhsa--gfx1201"
	.amdhsa_code_object_version 6
	.text
	.protected	workgroup_x             ; -- Begin function workgroup_x
	.globl	workgroup_x
	.p2align	8
	.type	workgroup_x,@function
workgroup_x:                            ; @workgroup_x
	.cfi_startproc
; %bb.0:
	.cfi_escape 0x0f, 0x04, 0x30, 0x36, 0xe9, 0x02 ; CFA is 0 in private_wave aspace
	.cfi_undefined 16
	s_load_b64 s[0:1], s[0:1], 0x0
	v_dual_mov_b32 v1, ttmp9 :: v_dual_lshlrev_b32 v0, 2, v0
	s_wait_kmcnt 0x0
	global_store_b32 v0, v1, s[0:1]
	s_endpgm
.Lfunc_end0:
	.size	workgroup_x, .Lfunc_end0-workgroup_x
	.cfi_endproc
	.section	.rodata,"a",@progbits
	.p2align	6, 0x0
	.amdhsa_kernel workgroup_x
		.amdhsa_group_segment_fixed_size 0
		.amdhsa_private_segment_fixed_size 0
		.amdhsa_kernarg_size 8
		.amdhsa_user_sgpr_count 2
		.amdhsa_user_sgpr_dispatch_ptr 0
		.amdhsa_user_sgpr_queue_ptr 0
		.amdhsa_user_sgpr_kernarg_segment_ptr 1
		.amdhsa_user_sgpr_dispatch_id 0
		.amdhsa_user_sgpr_private_segment_size 0
		.amdhsa_wavefront_size32 1
		.amdhsa_uses_dynamic_stack 0
		.amdhsa_enable_private_segment 0
		.amdhsa_system_sgpr_workgroup_id_x 1
		.amdhsa_system_sgpr_workgroup_id_y 0
		.amdhsa_system_sgpr_workgroup_id_z 0
		.amdhsa_system_sgpr_workgroup_info 0
		.amdhsa_system_vgpr_workitem_id 0
		.amdhsa_next_free_vgpr 2
		.amdhsa_next_free_sgpr 2
		.amdhsa_reserve_vcc 0
		.amdhsa_float_round_mode_32 0
		.amdhsa_float_round_mode_16_64 0
		.amdhsa_float_denorm_mode_32 3
		.amdhsa_float_denorm_mode_16_64 3
		.amdhsa_fp16_overflow 0
		.amdhsa_workgroup_processor_mode 1
		.amdhsa_memory_ordered 1
		.amdhsa_forward_progress 1
		.amdhsa_inst_pref_size ((instprefsize(.Lfunc_end0-workgroup_x)<<4)&4080)>>4
		.amdhsa_round_robin_scheduling 0
		.amdhsa_exception_fp_ieee_invalid_op 0
		.amdhsa_exception_fp_denorm_src 0
		.amdhsa_exception_fp_ieee_div_zero 0
		.amdhsa_exception_fp_ieee_overflow 0
		.amdhsa_exception_fp_ieee_underflow 0
		.amdhsa_exception_fp_ieee_inexact 0
		.amdhsa_exception_int_div_zero 0
	.end_amdhsa_kernel
	.text
                                        ; -- End function
	.set .Lworkgroup_x.num_vgpr, 2
	.set .Lworkgroup_x.num_agpr, 0
	.set .Lworkgroup_x.numbered_sgpr, 2
	.set .Lworkgroup_x.num_named_barrier, 0
	.set .Lworkgroup_x.private_seg_size, 0
	.set .Lworkgroup_x.uses_vcc, 0
	.set .Lworkgroup_x.uses_flat_scratch, 0
	.set .Lworkgroup_x.has_dyn_sized_stack, 0
	.set .Lworkgroup_x.has_recursion, 0
	.set .Lworkgroup_x.has_indirect_call, 0
	.section	.AMDGPU.csdata,"",@progbits
; Kernel info:
; codeLenInByte = 36
; TotalNumSgprs: 2
; NumVgprs: 2
; ScratchSize: 0
; MemoryBound: 0
; FloatMode: 240
; IeeeMode: 1
; LDSByteSize: 0 bytes/workgroup (compile time only)
; SGPRBlocks: 0
; VGPRBlocks: 0
; NumSGPRsForWavesPerEU: 2
; NumVGPRsForWavesPerEU: 2
; Occupancy: 16
; WaveLimiterHint : 0
; COMPUTE_PGM_RSRC2:SCRATCH_EN: 0
; COMPUTE_PGM_RSRC2:USER_SGPR: 2
; COMPUTE_PGM_RSRC2:TRAP_HANDLER: 0
; COMPUTE_PGM_RSRC2:TGID_X_EN: 1
; COMPUTE_PGM_RSRC2:TGID_Y_EN: 0
; COMPUTE_PGM_RSRC2:TGID_Z_EN: 0
; COMPUTE_PGM_RSRC2:TIDIG_COMP_CNT: 0
	.text
	.protected	__clang_ocl_kern_imp_workgroup_x ; -- Begin function __clang_ocl_kern_imp_workgroup_x
	.globl	__clang_ocl_kern_imp_workgroup_x
	.p2align	7
	.type	__clang_ocl_kern_imp_workgroup_x,@function
__clang_ocl_kern_imp_workgroup_x:       ; @__clang_ocl_kern_imp_workgroup_x
	.cfi_startproc
; %bb.0:
	.cfi_escape 0x0f, 0x09, 0x90, 0x40, 0x94, 0x04, 0x35, 0x24, 0x36, 0xe9, 0x02 ; 
	.cfi_llvm_register_pair 16, 62, 32, 63, 32
	.cfi_undefined 1536
	.cfi_undefined 1537
	.cfi_undefined 1538
	.cfi_undefined 1539
	s_wait_loadcnt_dscnt 0x0
	s_wait_expcnt 0x0
	s_wait_samplecnt 0x0
	s_wait_bvhcnt 0x0
	s_wait_kmcnt 0x0
	v_dual_mov_b32 v2, ttmp9 :: v_dual_and_b32 v3, 0x3ff, v31
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)
	v_lshlrev_b32_e32 v3, 2, v3
	v_add_co_u32 v0, vcc_lo, v0, v3
	s_wait_alu depctr_va_vcc(0)
	v_add_co_ci_u32_e64 v1, null, 0, v1, vcc_lo
	global_store_b32 v[0:1], v2, off
	s_setpc_b64 s[30:31]
.Lfunc_end1:
	.size	__clang_ocl_kern_imp_workgroup_x, .Lfunc_end1-__clang_ocl_kern_imp_workgroup_x
	.cfi_endproc
                                        ; -- End function
	.set .L__clang_ocl_kern_imp_workgroup_x.num_vgpr, 32
	.set .L__clang_ocl_kern_imp_workgroup_x.num_agpr, 0
	.set .L__clang_ocl_kern_imp_workgroup_x.numbered_sgpr, 32
	.set .L__clang_ocl_kern_imp_workgroup_x.num_named_barrier, 0
	.set .L__clang_ocl_kern_imp_workgroup_x.private_seg_size, 0
	.set .L__clang_ocl_kern_imp_workgroup_x.uses_vcc, 1
	.set .L__clang_ocl_kern_imp_workgroup_x.uses_flat_scratch, 0
	.set .L__clang_ocl_kern_imp_workgroup_x.has_dyn_sized_stack, 0
	.set .L__clang_ocl_kern_imp_workgroup_x.has_recursion, 0
	.set .L__clang_ocl_kern_imp_workgroup_x.has_indirect_call, 0
	.section	.AMDGPU.csdata,"",@progbits
; Function info:
; codeLenInByte = 76
; TotalNumSgprs: 34
; NumVgprs: 32
; ScratchSize: 0
; MemoryBound: 0
	.text
	.protected	workgroup_y             ; -- Begin function workgroup_y
	.globl	workgroup_y
	.p2align	8
	.type	workgroup_y,@function
workgroup_y:                            ; @workgroup_y
	.cfi_startproc
; %bb.0:
	.cfi_escape 0x0f, 0x04, 0x30, 0x36, 0xe9, 0x02 ; CFA is 0 in private_wave aspace
	.cfi_undefined 16
	s_load_b64 s[0:1], s[0:1], 0x0
	v_dual_mov_b32 v1, ttmp7 :: v_dual_lshlrev_b32 v0, 2, v0
	s_wait_kmcnt 0x0
	global_store_b32 v0, v1, s[0:1]
	s_endpgm
.Lfunc_end2:
	.size	workgroup_y, .Lfunc_end2-workgroup_y
	.cfi_endproc
	.section	.rodata,"a",@progbits
	.p2align	6, 0x0
	.amdhsa_kernel workgroup_y
		.amdhsa_group_segment_fixed_size 0
		.amdhsa_private_segment_fixed_size 0
		.amdhsa_kernarg_size 8
		.amdhsa_user_sgpr_count 2
		.amdhsa_user_sgpr_dispatch_ptr 0
		.amdhsa_user_sgpr_queue_ptr 0
		.amdhsa_user_sgpr_kernarg_segment_ptr 1
		.amdhsa_user_sgpr_dispatch_id 0
		.amdhsa_user_sgpr_private_segment_size 0
		.amdhsa_wavefront_size32 1
		.amdhsa_uses_dynamic_stack 0
		.amdhsa_enable_private_segment 0
		.amdhsa_system_sgpr_workgroup_id_x 1
		.amdhsa_system_sgpr_workgroup_id_y 1
		.amdhsa_system_sgpr_workgroup_id_z 0
		.amdhsa_system_sgpr_workgroup_info 0
		.amdhsa_system_vgpr_workitem_id 0
		.amdhsa_next_free_vgpr 2
		.amdhsa_next_free_sgpr 2
		.amdhsa_reserve_vcc 0
		.amdhsa_float_round_mode_32 0
		.amdhsa_float_round_mode_16_64 0
		.amdhsa_float_denorm_mode_32 3
		.amdhsa_float_denorm_mode_16_64 3
		.amdhsa_fp16_overflow 0
		.amdhsa_workgroup_processor_mode 1
		.amdhsa_memory_ordered 1
		.amdhsa_forward_progress 1
		.amdhsa_inst_pref_size ((instprefsize(.Lfunc_end2-workgroup_y)<<4)&4080)>>4
		.amdhsa_round_robin_scheduling 0
		.amdhsa_exception_fp_ieee_invalid_op 0
		.amdhsa_exception_fp_denorm_src 0
		.amdhsa_exception_fp_ieee_div_zero 0
		.amdhsa_exception_fp_ieee_overflow 0
		.amdhsa_exception_fp_ieee_underflow 0
		.amdhsa_exception_fp_ieee_inexact 0
		.amdhsa_exception_int_div_zero 0
	.end_amdhsa_kernel
	.text
                                        ; -- End function
	.set .Lworkgroup_y.num_vgpr, 2
	.set .Lworkgroup_y.num_agpr, 0
	.set .Lworkgroup_y.numbered_sgpr, 2
	.set .Lworkgroup_y.num_named_barrier, 0
	.set .Lworkgroup_y.private_seg_size, 0
	.set .Lworkgroup_y.uses_vcc, 0
	.set .Lworkgroup_y.uses_flat_scratch, 0
	.set .Lworkgroup_y.has_dyn_sized_stack, 0
	.set .Lworkgroup_y.has_recursion, 0
	.set .Lworkgroup_y.has_indirect_call, 0
	.section	.AMDGPU.csdata,"",@progbits
; Kernel info:
; codeLenInByte = 36
; TotalNumSgprs: 2
; NumVgprs: 2
; ScratchSize: 0
; MemoryBound: 0
; FloatMode: 240
; IeeeMode: 1
; LDSByteSize: 0 bytes/workgroup (compile time only)
; SGPRBlocks: 0
; VGPRBlocks: 0
; NumSGPRsForWavesPerEU: 2
; NumVGPRsForWavesPerEU: 2
; Occupancy: 16
; WaveLimiterHint : 0
; COMPUTE_PGM_RSRC2:SCRATCH_EN: 0
; COMPUTE_PGM_RSRC2:USER_SGPR: 2
; COMPUTE_PGM_RSRC2:TRAP_HANDLER: 0
; COMPUTE_PGM_RSRC2:TGID_X_EN: 1
; COMPUTE_PGM_RSRC2:TGID_Y_EN: 1
; COMPUTE_PGM_RSRC2:TGID_Z_EN: 0
; COMPUTE_PGM_RSRC2:TIDIG_COMP_CNT: 0
	.text
	.protected	__clang_ocl_kern_imp_workgroup_y ; -- Begin function __clang_ocl_kern_imp_workgroup_y
	.globl	__clang_ocl_kern_imp_workgroup_y
	.p2align	7
	.type	__clang_ocl_kern_imp_workgroup_y,@function
__clang_ocl_kern_imp_workgroup_y:       ; @__clang_ocl_kern_imp_workgroup_y
	.cfi_startproc
; %bb.0:
	.cfi_escape 0x0f, 0x09, 0x90, 0x40, 0x94, 0x04, 0x35, 0x24, 0x36, 0xe9, 0x02 ; 
	.cfi_llvm_register_pair 16, 62, 32, 63, 32
	.cfi_undefined 1536
	.cfi_undefined 1537
	.cfi_undefined 1538
	.cfi_undefined 32
	s_wait_loadcnt_dscnt 0x0
	s_wait_expcnt 0x0
	s_wait_samplecnt 0x0
	s_wait_bvhcnt 0x0
	s_wait_kmcnt 0x0
	v_and_b32_e32 v2, 0x3ff, v31
	s_and_b32 s0, ttmp7, 0xffff
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)
	v_lshlrev_b32_e32 v2, 2, v2
	v_add_co_u32 v0, vcc_lo, v0, v2
	s_wait_alu depctr_va_vcc(0)
	v_add_co_ci_u32_e64 v1, null, 0, v1, vcc_lo
	s_wait_alu depctr_sa_sdst(0)
	v_mov_b32_e32 v2, s0
	global_store_b32 v[0:1], v2, off
	s_setpc_b64 s[30:31]
.Lfunc_end3:
	.size	__clang_ocl_kern_imp_workgroup_y, .Lfunc_end3-__clang_ocl_kern_imp_workgroup_y
	.cfi_endproc
                                        ; -- End function
	.set .L__clang_ocl_kern_imp_workgroup_y.num_vgpr, 32
	.set .L__clang_ocl_kern_imp_workgroup_y.num_agpr, 0
	.set .L__clang_ocl_kern_imp_workgroup_y.numbered_sgpr, 32
	.set .L__clang_ocl_kern_imp_workgroup_y.num_named_barrier, 0
	.set .L__clang_ocl_kern_imp_workgroup_y.private_seg_size, 0
	.set .L__clang_ocl_kern_imp_workgroup_y.uses_vcc, 1
	.set .L__clang_ocl_kern_imp_workgroup_y.uses_flat_scratch, 0
	.set .L__clang_ocl_kern_imp_workgroup_y.has_dyn_sized_stack, 0
	.set .L__clang_ocl_kern_imp_workgroup_y.has_recursion, 0
	.set .L__clang_ocl_kern_imp_workgroup_y.has_indirect_call, 0
	.section	.AMDGPU.csdata,"",@progbits
; Function info:
; codeLenInByte = 88
; TotalNumSgprs: 34
; NumVgprs: 32
; ScratchSize: 0
; MemoryBound: 0
	.text
	.protected	workgroup_z             ; -- Begin function workgroup_z
	.globl	workgroup_z
	.p2align	8
	.type	workgroup_z,@function
workgroup_z:                            ; @workgroup_z
	.cfi_startproc
; %bb.0:
	.cfi_escape 0x0f, 0x04, 0x30, 0x36, 0xe9, 0x02 ; CFA is 0 in private_wave aspace
	.cfi_undefined 16
	s_load_b64 s[0:1], s[0:1], 0x0
	s_lshr_b32 s2, ttmp7, 16
	s_delay_alu instid0(SALU_CYCLE_1)
	v_dual_mov_b32 v1, s2 :: v_dual_lshlrev_b32 v0, 2, v0
	s_wait_kmcnt 0x0
	global_store_b32 v0, v1, s[0:1]
	s_endpgm
.Lfunc_end4:
	.size	workgroup_z, .Lfunc_end4-workgroup_z
	.cfi_endproc
	.section	.rodata,"a",@progbits
	.p2align	6, 0x0
	.amdhsa_kernel workgroup_z
		.amdhsa_group_segment_fixed_size 0
		.amdhsa_private_segment_fixed_size 0
		.amdhsa_kernarg_size 8
		.amdhsa_user_sgpr_count 2
		.amdhsa_user_sgpr_dispatch_ptr 0
		.amdhsa_user_sgpr_queue_ptr 0
		.amdhsa_user_sgpr_kernarg_segment_ptr 1
		.amdhsa_user_sgpr_dispatch_id 0
		.amdhsa_user_sgpr_private_segment_size 0
		.amdhsa_wavefront_size32 1
		.amdhsa_uses_dynamic_stack 0
		.amdhsa_enable_private_segment 0
		.amdhsa_system_sgpr_workgroup_id_x 1
		.amdhsa_system_sgpr_workgroup_id_y 0
		.amdhsa_system_sgpr_workgroup_id_z 1
		.amdhsa_system_sgpr_workgroup_info 0
		.amdhsa_system_vgpr_workitem_id 0
		.amdhsa_next_free_vgpr 2
		.amdhsa_next_free_sgpr 3
		.amdhsa_reserve_vcc 0
		.amdhsa_float_round_mode_32 0
		.amdhsa_float_round_mode_16_64 0
		.amdhsa_float_denorm_mode_32 3
		.amdhsa_float_denorm_mode_16_64 3
		.amdhsa_fp16_overflow 0
		.amdhsa_workgroup_processor_mode 1
		.amdhsa_memory_ordered 1
		.amdhsa_forward_progress 1
		.amdhsa_inst_pref_size ((instprefsize(.Lfunc_end4-workgroup_z)<<4)&4080)>>4
		.amdhsa_round_robin_scheduling 0
		.amdhsa_exception_fp_ieee_invalid_op 0
		.amdhsa_exception_fp_denorm_src 0
		.amdhsa_exception_fp_ieee_div_zero 0
		.amdhsa_exception_fp_ieee_overflow 0
		.amdhsa_exception_fp_ieee_underflow 0
		.amdhsa_exception_fp_ieee_inexact 0
		.amdhsa_exception_int_div_zero 0
	.end_amdhsa_kernel
	.text
                                        ; -- End function
	.set .Lworkgroup_z.num_vgpr, 2
	.set .Lworkgroup_z.num_agpr, 0
	.set .Lworkgroup_z.numbered_sgpr, 3
	.set .Lworkgroup_z.num_named_barrier, 0
	.set .Lworkgroup_z.private_seg_size, 0
	.set .Lworkgroup_z.uses_vcc, 0
	.set .Lworkgroup_z.uses_flat_scratch, 0
	.set .Lworkgroup_z.has_dyn_sized_stack, 0
	.set .Lworkgroup_z.has_recursion, 0
	.set .Lworkgroup_z.has_indirect_call, 0
	.section	.AMDGPU.csdata,"",@progbits
; Kernel info:
; codeLenInByte = 44
; TotalNumSgprs: 3
; NumVgprs: 2
; ScratchSize: 0
; MemoryBound: 0
; FloatMode: 240
; IeeeMode: 1
; LDSByteSize: 0 bytes/workgroup (compile time only)
; SGPRBlocks: 0
; VGPRBlocks: 0
; NumSGPRsForWavesPerEU: 3
; NumVGPRsForWavesPerEU: 2
; Occupancy: 16
; WaveLimiterHint : 0
; COMPUTE_PGM_RSRC2:SCRATCH_EN: 0
; COMPUTE_PGM_RSRC2:USER_SGPR: 2
; COMPUTE_PGM_RSRC2:TRAP_HANDLER: 0
; COMPUTE_PGM_RSRC2:TGID_X_EN: 1
; COMPUTE_PGM_RSRC2:TGID_Y_EN: 0
; COMPUTE_PGM_RSRC2:TGID_Z_EN: 1
; COMPUTE_PGM_RSRC2:TIDIG_COMP_CNT: 0
	.text
	.protected	__clang_ocl_kern_imp_workgroup_z ; -- Begin function __clang_ocl_kern_imp_workgroup_z
	.globl	__clang_ocl_kern_imp_workgroup_z
	.p2align	7
	.type	__clang_ocl_kern_imp_workgroup_z,@function
__clang_ocl_kern_imp_workgroup_z:       ; @__clang_ocl_kern_imp_workgroup_z
	.cfi_startproc
; %bb.0:
	.cfi_escape 0x0f, 0x09, 0x90, 0x40, 0x94, 0x04, 0x35, 0x24, 0x36, 0xe9, 0x02 ; 
	.cfi_llvm_register_pair 16, 62, 32, 63, 32
	.cfi_undefined 1536
	.cfi_undefined 1537
	.cfi_undefined 1538
	.cfi_undefined 32
	s_wait_loadcnt_dscnt 0x0
	s_wait_expcnt 0x0
	s_wait_samplecnt 0x0
	s_wait_bvhcnt 0x0
	s_wait_kmcnt 0x0
	v_and_b32_e32 v2, 0x3ff, v31
	s_lshr_b32 s0, ttmp7, 16
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)
	v_lshlrev_b32_e32 v2, 2, v2
	v_add_co_u32 v0, vcc_lo, v0, v2
	s_wait_alu depctr_va_vcc(0)
	v_add_co_ci_u32_e64 v1, null, 0, v1, vcc_lo
	s_wait_alu depctr_sa_sdst(0)
	v_mov_b32_e32 v2, s0
	global_store_b32 v[0:1], v2, off
	s_setpc_b64 s[30:31]
.Lfunc_end5:
	.size	__clang_ocl_kern_imp_workgroup_z, .Lfunc_end5-__clang_ocl_kern_imp_workgroup_z
	.cfi_endproc
                                        ; -- End function
	.set .L__clang_ocl_kern_imp_workgroup_z.num_vgpr, 32
	.set .L__clang_ocl_kern_imp_workgroup_z.num_agpr, 0
	.set .L__clang_ocl_kern_imp_workgroup_z.numbered_sgpr, 32
	.set .L__clang_ocl_kern_imp_workgroup_z.num_named_barrier, 0
	.set .L__clang_ocl_kern_imp_workgroup_z.private_seg_size, 0
	.set .L__clang_ocl_kern_imp_workgroup_z.uses_vcc, 1
	.set .L__clang_ocl_kern_imp_workgroup_z.uses_flat_scratch, 0
	.set .L__clang_ocl_kern_imp_workgroup_z.has_dyn_sized_stack, 0
	.set .L__clang_ocl_kern_imp_workgroup_z.has_recursion, 0
	.set .L__clang_ocl_kern_imp_workgroup_z.has_indirect_call, 0
	.section	.AMDGPU.csdata,"",@progbits
; Function info:
; codeLenInByte = 84
; TotalNumSgprs: 34
; NumVgprs: 32
; ScratchSize: 0
; MemoryBound: 0
	.text
	.protected	workgroup_xyz           ; -- Begin function workgroup_xyz
	.globl	workgroup_xyz
	.p2align	8
	.type	workgroup_xyz,@function
workgroup_xyz:                          ; @workgroup_xyz
	.cfi_startproc
; %bb.0:
	.cfi_escape 0x0f, 0x04, 0x30, 0x36, 0xe9, 0x02 ; CFA is 0 in private_wave aspace
	.cfi_undefined 16
	s_load_b64 s[0:1], s[0:1], 0x0
	s_and_b32 s2, ttmp7, 0xffff
	v_dual_mov_b32 v1, ttmp9 :: v_dual_lshlrev_b32 v0, 2, v0
	s_lshr_b32 s3, ttmp7, 16
	s_delay_alu instid0(SALU_CYCLE_1)
	v_dual_mov_b32 v2, s2 :: v_dual_mov_b32 v3, s3
	s_wait_kmcnt 0x0
	s_clause 0x2
	global_store_b32 v0, v1, s[0:1]
	global_store_b32 v0, v2, s[0:1] offset:256
	global_store_b32 v0, v3, s[0:1] offset:512
	s_endpgm
.Lfunc_end6:
	.size	workgroup_xyz, .Lfunc_end6-workgroup_xyz
	.cfi_endproc
	.section	.rodata,"a",@progbits
	.p2align	6, 0x0
	.amdhsa_kernel workgroup_xyz
		.amdhsa_group_segment_fixed_size 0
		.amdhsa_private_segment_fixed_size 0
		.amdhsa_kernarg_size 8
		.amdhsa_user_sgpr_count 2
		.amdhsa_user_sgpr_dispatch_ptr 0
		.amdhsa_user_sgpr_queue_ptr 0
		.amdhsa_user_sgpr_kernarg_segment_ptr 1
		.amdhsa_user_sgpr_dispatch_id 0
		.amdhsa_user_sgpr_private_segment_size 0
		.amdhsa_wavefront_size32 1
		.amdhsa_uses_dynamic_stack 0
		.amdhsa_enable_private_segment 0
		.amdhsa_system_sgpr_workgroup_id_x 1
		.amdhsa_system_sgpr_workgroup_id_y 1
		.amdhsa_system_sgpr_workgroup_id_z 1
		.amdhsa_system_sgpr_workgroup_info 0
		.amdhsa_system_vgpr_workitem_id 0
		.amdhsa_next_free_vgpr 4
		.amdhsa_next_free_sgpr 4
		.amdhsa_reserve_vcc 0
		.amdhsa_float_round_mode_32 0
		.amdhsa_float_round_mode_16_64 0
		.amdhsa_float_denorm_mode_32 3
		.amdhsa_float_denorm_mode_16_64 3
		.amdhsa_fp16_overflow 0
		.amdhsa_workgroup_processor_mode 1
		.amdhsa_memory_ordered 1
		.amdhsa_forward_progress 1
		.amdhsa_inst_pref_size ((instprefsize(.Lfunc_end6-workgroup_xyz)<<4)&4080)>>4
		.amdhsa_round_robin_scheduling 0
		.amdhsa_exception_fp_ieee_invalid_op 0
		.amdhsa_exception_fp_denorm_src 0
		.amdhsa_exception_fp_ieee_div_zero 0
		.amdhsa_exception_fp_ieee_overflow 0
		.amdhsa_exception_fp_ieee_underflow 0
		.amdhsa_exception_fp_ieee_inexact 0
		.amdhsa_exception_int_div_zero 0
	.end_amdhsa_kernel
	.text
                                        ; -- End function
	.set .Lworkgroup_xyz.num_vgpr, 4
	.set .Lworkgroup_xyz.num_agpr, 0
	.set .Lworkgroup_xyz.numbered_sgpr, 4
	.set .Lworkgroup_xyz.num_named_barrier, 0
	.set .Lworkgroup_xyz.private_seg_size, 0
	.set .Lworkgroup_xyz.uses_vcc, 0
	.set .Lworkgroup_xyz.uses_flat_scratch, 0
	.set .Lworkgroup_xyz.has_dyn_sized_stack, 0
	.set .Lworkgroup_xyz.has_recursion, 0
	.set .Lworkgroup_xyz.has_indirect_call, 0
	.section	.AMDGPU.csdata,"",@progbits
; Kernel info:
; codeLenInByte = 88
; TotalNumSgprs: 4
; NumVgprs: 4
; ScratchSize: 0
; MemoryBound: 0
; FloatMode: 240
; IeeeMode: 1
; LDSByteSize: 0 bytes/workgroup (compile time only)
; SGPRBlocks: 0
; VGPRBlocks: 0
; NumSGPRsForWavesPerEU: 4
; NumVGPRsForWavesPerEU: 4
; Occupancy: 16
; WaveLimiterHint : 1
; COMPUTE_PGM_RSRC2:SCRATCH_EN: 0
; COMPUTE_PGM_RSRC2:USER_SGPR: 2
; COMPUTE_PGM_RSRC2:TRAP_HANDLER: 0
; COMPUTE_PGM_RSRC2:TGID_X_EN: 1
; COMPUTE_PGM_RSRC2:TGID_Y_EN: 1
; COMPUTE_PGM_RSRC2:TGID_Z_EN: 1
; COMPUTE_PGM_RSRC2:TIDIG_COMP_CNT: 0
	.text
	.protected	__clang_ocl_kern_imp_workgroup_xyz ; -- Begin function __clang_ocl_kern_imp_workgroup_xyz
	.globl	__clang_ocl_kern_imp_workgroup_xyz
	.p2align	7
	.type	__clang_ocl_kern_imp_workgroup_xyz,@function
__clang_ocl_kern_imp_workgroup_xyz:     ; @__clang_ocl_kern_imp_workgroup_xyz
	.cfi_startproc
; %bb.0:
	.cfi_escape 0x0f, 0x09, 0x90, 0x40, 0x94, 0x04, 0x35, 0x24, 0x36, 0xe9, 0x02 ; 
	.cfi_llvm_register_pair 16, 62, 32, 63, 32
	.cfi_undefined 1536
	.cfi_undefined 1537
	.cfi_undefined 1538
	.cfi_undefined 1539
	.cfi_undefined 1540
	.cfi_undefined 32
	.cfi_undefined 33
	s_wait_loadcnt_dscnt 0x0
	s_wait_expcnt 0x0
	s_wait_samplecnt 0x0
	s_wait_bvhcnt 0x0
	s_wait_kmcnt 0x0
	v_dual_mov_b32 v2, ttmp9 :: v_dual_and_b32 v3, 0x3ff, v31
	s_lshr_b32 s1, ttmp7, 16
	s_and_b32 s0, ttmp7, 0xffff
	s_wait_alu depctr_sa_sdst(0)
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)
	v_dual_mov_b32 v4, s1 :: v_dual_lshlrev_b32 v3, 2, v3
	v_add_co_u32 v0, vcc_lo, v0, v3
	s_wait_alu depctr_va_vcc(0)
	v_add_co_ci_u32_e64 v1, null, 0, v1, vcc_lo
	v_mov_b32_e32 v3, s0
	s_clause 0x2
	global_store_b32 v[0:1], v2, off
	global_store_b32 v[0:1], v3, off offset:256
	global_store_b32 v[0:1], v4, off offset:512
	s_setpc_b64 s[30:31]
.Lfunc_end7:
	.size	__clang_ocl_kern_imp_workgroup_xyz, .Lfunc_end7-__clang_ocl_kern_imp_workgroup_xyz
	.cfi_endproc
                                        ; -- End function
	.set .L__clang_ocl_kern_imp_workgroup_xyz.num_vgpr, 32
	.set .L__clang_ocl_kern_imp_workgroup_xyz.num_agpr, 0
	.set .L__clang_ocl_kern_imp_workgroup_xyz.numbered_sgpr, 32
	.set .L__clang_ocl_kern_imp_workgroup_xyz.num_named_barrier, 0
	.set .L__clang_ocl_kern_imp_workgroup_xyz.private_seg_size, 0
	.set .L__clang_ocl_kern_imp_workgroup_xyz.uses_vcc, 1
	.set .L__clang_ocl_kern_imp_workgroup_xyz.uses_flat_scratch, 0
	.set .L__clang_ocl_kern_imp_workgroup_xyz.has_dyn_sized_stack, 0
	.set .L__clang_ocl_kern_imp_workgroup_xyz.has_recursion, 0
	.set .L__clang_ocl_kern_imp_workgroup_xyz.has_indirect_call, 0
	.section	.AMDGPU.csdata,"",@progbits
; Function info:
; codeLenInByte = 128
; TotalNumSgprs: 34
; NumVgprs: 32
; ScratchSize: 0
; MemoryBound: 0
	.text
	.protected	workgroup_xyz_user_sgprs ; -- Begin function workgroup_xyz_user_sgprs
	.globl	workgroup_xyz_user_sgprs
	.p2align	8
	.type	workgroup_xyz_user_sgprs,@function
workgroup_xyz_user_sgprs:               ; @workgroup_xyz_user_sgprs
	.cfi_startproc
; %bb.0:
	.cfi_escape 0x0f, 0x04, 0x30, 0x36, 0xe9, 0x02 ; CFA is 0 in private_wave aspace
	.cfi_undefined 16
	s_load_b64 s[4:5], s[4:5], 0x0
	s_and_b32 s6, ttmp7, 0xffff
	v_dual_mov_b32 v1, ttmp9 :: v_dual_lshlrev_b32 v0, 2, v0
	s_lshr_b32 s7, ttmp7, 16
	s_delay_alu instid0(SALU_CYCLE_1)
	v_dual_mov_b32 v2, s6 :: v_dual_mov_b32 v3, s7
	;;#ASMSTART
	; s[0:1] s[2:3]
	;;#ASMEND
	s_wait_kmcnt 0x0
	s_clause 0x2
	global_store_b32 v0, v1, s[4:5]
	global_store_b32 v0, v2, s[4:5] offset:256
	global_store_b32 v0, v3, s[4:5] offset:512
	s_endpgm
.Lfunc_end8:
	.size	workgroup_xyz_user_sgprs, .Lfunc_end8-workgroup_xyz_user_sgprs
	.cfi_endproc
	.section	.rodata,"a",@progbits
	.p2align	6, 0x0
	.amdhsa_kernel workgroup_xyz_user_sgprs
		.amdhsa_group_segment_fixed_size 0
		.amdhsa_private_segment_fixed_size 0
		.amdhsa_kernarg_size 264
		.amdhsa_user_sgpr_count 6
		.amdhsa_user_sgpr_dispatch_ptr 1
		.amdhsa_user_sgpr_queue_ptr 1
		.amdhsa_user_sgpr_kernarg_segment_ptr 1
		.amdhsa_user_sgpr_dispatch_id 0
		.amdhsa_user_sgpr_private_segment_size 0
		.amdhsa_wavefront_size32 1
		.amdhsa_uses_dynamic_stack 0
		.amdhsa_enable_private_segment 0
		.amdhsa_system_sgpr_workgroup_id_x 1
		.amdhsa_system_sgpr_workgroup_id_y 1
		.amdhsa_system_sgpr_workgroup_id_z 1
		.amdhsa_system_sgpr_workgroup_info 0
		.amdhsa_system_vgpr_workitem_id 0
		.amdhsa_next_free_vgpr 4
		.amdhsa_next_free_sgpr 8
		.amdhsa_reserve_vcc 0
		.amdhsa_float_round_mode_32 0
		.amdhsa_float_round_mode_16_64 0
		.amdhsa_float_denorm_mode_32 3
		.amdhsa_float_denorm_mode_16_64 3
		.amdhsa_fp16_overflow 0
		.amdhsa_workgroup_processor_mode 1
		.amdhsa_memory_ordered 1
		.amdhsa_forward_progress 1
		.amdhsa_inst_pref_size ((instprefsize(.Lfunc_end8-workgroup_xyz_user_sgprs)<<4)&4080)>>4
		.amdhsa_round_robin_scheduling 0
		.amdhsa_exception_fp_ieee_invalid_op 0
		.amdhsa_exception_fp_denorm_src 0
		.amdhsa_exception_fp_ieee_div_zero 0
		.amdhsa_exception_fp_ieee_overflow 0
		.amdhsa_exception_fp_ieee_underflow 0
		.amdhsa_exception_fp_ieee_inexact 0
		.amdhsa_exception_int_div_zero 0
	.end_amdhsa_kernel
	.text
                                        ; -- End function
	.set .Lworkgroup_xyz_user_sgprs.num_vgpr, 4
	.set .Lworkgroup_xyz_user_sgprs.num_agpr, 0
	.set .Lworkgroup_xyz_user_sgprs.numbered_sgpr, 8
	.set .Lworkgroup_xyz_user_sgprs.num_named_barrier, 0
	.set .Lworkgroup_xyz_user_sgprs.private_seg_size, 0
	.set .Lworkgroup_xyz_user_sgprs.uses_vcc, 0
	.set .Lworkgroup_xyz_user_sgprs.uses_flat_scratch, 0
	.set .Lworkgroup_xyz_user_sgprs.has_dyn_sized_stack, 0
	.set .Lworkgroup_xyz_user_sgprs.has_recursion, 0
	.set .Lworkgroup_xyz_user_sgprs.has_indirect_call, 0
	.section	.AMDGPU.csdata,"",@progbits
; Kernel info:
; codeLenInByte = 88
; TotalNumSgprs: 8
; NumVgprs: 4
; ScratchSize: 0
; MemoryBound: 0
; FloatMode: 240
; IeeeMode: 1
; LDSByteSize: 0 bytes/workgroup (compile time only)
; SGPRBlocks: 0
; VGPRBlocks: 0
; NumSGPRsForWavesPerEU: 8
; NumVGPRsForWavesPerEU: 4
; Occupancy: 16
; WaveLimiterHint : 1
; COMPUTE_PGM_RSRC2:SCRATCH_EN: 0
; COMPUTE_PGM_RSRC2:USER_SGPR: 6
; COMPUTE_PGM_RSRC2:TRAP_HANDLER: 0
; COMPUTE_PGM_RSRC2:TGID_X_EN: 1
; COMPUTE_PGM_RSRC2:TGID_Y_EN: 1
; COMPUTE_PGM_RSRC2:TGID_Z_EN: 1
; COMPUTE_PGM_RSRC2:TIDIG_COMP_CNT: 0
	.text
	.protected	__clang_ocl_kern_imp_workgroup_xyz_user_sgprs ; -- Begin function __clang_ocl_kern_imp_workgroup_xyz_user_sgprs
	.globl	__clang_ocl_kern_imp_workgroup_xyz_user_sgprs
	.p2align	7
	.type	__clang_ocl_kern_imp_workgroup_xyz_user_sgprs,@function
__clang_ocl_kern_imp_workgroup_xyz_user_sgprs: ; @__clang_ocl_kern_imp_workgroup_xyz_user_sgprs
	.cfi_startproc
; %bb.0:
	.cfi_escape 0x0f, 0x09, 0x90, 0x40, 0x94, 0x04, 0x35, 0x24, 0x36, 0xe9, 0x02 ; 
	.cfi_llvm_register_pair 16, 62, 32, 63, 32
	.cfi_undefined 1536
	.cfi_undefined 1537
	.cfi_undefined 1538
	.cfi_undefined 1539
	.cfi_undefined 1540
	.cfi_undefined 32
	.cfi_undefined 33
	s_wait_loadcnt_dscnt 0x0
	s_wait_expcnt 0x0
	s_wait_samplecnt 0x0
	s_wait_bvhcnt 0x0
	s_wait_kmcnt 0x0
	v_dual_mov_b32 v2, ttmp9 :: v_dual_and_b32 v3, 0x3ff, v31
	s_lshr_b32 s1, ttmp7, 16
	s_and_b32 s0, ttmp7, 0xffff
	;;#ASMSTART
	; s[4:5] s[6:7]
	;;#ASMEND
	s_wait_alu depctr_sa_sdst(0)
	v_dual_mov_b32 v4, s1 :: v_dual_lshlrev_b32 v3, 2, v3
	s_delay_alu instid0(VALU_DEP_1)
	v_add_co_u32 v0, vcc_lo, v0, v3
	s_wait_alu depctr_va_vcc(0)
	v_add_co_ci_u32_e64 v1, null, 0, v1, vcc_lo
	v_mov_b32_e32 v3, s0
	s_clause 0x2
	global_store_b32 v[0:1], v2, off
	global_store_b32 v[0:1], v3, off offset:256
	global_store_b32 v[0:1], v4, off offset:512
	s_setpc_b64 s[30:31]
.Lfunc_end9:
	.size	__clang_ocl_kern_imp_workgroup_xyz_user_sgprs, .Lfunc_end9-__clang_ocl_kern_imp_workgroup_xyz_user_sgprs
	.cfi_endproc
                                        ; -- End function
	.set .L__clang_ocl_kern_imp_workgroup_xyz_user_sgprs.num_vgpr, 32
	.set .L__clang_ocl_kern_imp_workgroup_xyz_user_sgprs.num_agpr, 0
	.set .L__clang_ocl_kern_imp_workgroup_xyz_user_sgprs.numbered_sgpr, 32
	.set .L__clang_ocl_kern_imp_workgroup_xyz_user_sgprs.num_named_barrier, 0
	.set .L__clang_ocl_kern_imp_workgroup_xyz_user_sgprs.private_seg_size, 0
	.set .L__clang_ocl_kern_imp_workgroup_xyz_user_sgprs.uses_vcc, 1
	.set .L__clang_ocl_kern_imp_workgroup_xyz_user_sgprs.uses_flat_scratch, 0
	.set .L__clang_ocl_kern_imp_workgroup_xyz_user_sgprs.has_dyn_sized_stack, 0
	.set .L__clang_ocl_kern_imp_workgroup_xyz_user_sgprs.has_recursion, 0
	.set .L__clang_ocl_kern_imp_workgroup_xyz_user_sgprs.has_indirect_call, 0
	.section	.AMDGPU.csdata,"",@progbits
; Function info:
; codeLenInByte = 128
; TotalNumSgprs: 34
; NumVgprs: 32
; ScratchSize: 0
; MemoryBound: 0
	.text
	.p2alignl 7, 3214868480
	.fill 96, 4, 3214868480
	.section	.AMDGPU.gpr_maximums,"",@progbits
	.set amdgpu.max_num_vgpr, 32
	.set amdgpu.max_num_agpr, 0
	.set amdgpu.max_num_sgpr, 32
	.set amdgpu.max_num_named_barrier, 0
	.text
	.ident	"AMD clang version 23.0.0git (https://github.com/ROCm/llvm-project.git 8f497e0992fb7513f7f78a6f6b6f1056c375e961)"
	.section	".note.GNU-stack","",@progbits
	.addrsig
	.amdgpu_metadata
---
amdhsa.kernels:
  - .args:
      - .address_space:  global
        .offset:         0
        .size:           8
        .type_name:      'uint*'
        .value_kind:     global_buffer
    .gfx1250_revision: B0
    .group_segment_fixed_size: 0
    .kernarg_segment_align: 8
    .kernarg_segment_size: 8
    .language:       OpenCL C
    .language_version:
      - 1
      - 2
    .max_flat_workgroup_size: 256
    .name:           workgroup_x
    .private_segment_fixed_size: 0
    .sgpr_count:     2
    .sgpr_spill_count: 0
    .symbol:         workgroup_x.kd
    .uniform_work_group_size: 1
    .uses_dynamic_stack: false
    .vgpr_count:     2
    .vgpr_spill_count: 0
    .wavefront_size: 32
    .workgroup_processor_mode: 1
  - .args:
      - .address_space:  global
        .offset:         0
        .size:           8
        .type_name:      'uint*'
        .value_kind:     global_buffer
    .gfx1250_revision: B0
    .group_segment_fixed_size: 0
    .kernarg_segment_align: 8
    .kernarg_segment_size: 8
    .language:       OpenCL C
    .language_version:
      - 1
      - 2
    .max_flat_workgroup_size: 256
    .name:           workgroup_y
    .private_segment_fixed_size: 0
    .sgpr_count:     2
    .sgpr_spill_count: 0
    .symbol:         workgroup_y.kd
    .uniform_work_group_size: 1
    .uses_dynamic_stack: false
    .vgpr_count:     2
    .vgpr_spill_count: 0
    .wavefront_size: 32
    .workgroup_processor_mode: 1
  - .args:
      - .address_space:  global
        .offset:         0
        .size:           8
        .type_name:      'uint*'
        .value_kind:     global_buffer
    .gfx1250_revision: B0
    .group_segment_fixed_size: 0
    .kernarg_segment_align: 8
    .kernarg_segment_size: 8
    .language:       OpenCL C
    .language_version:
      - 1
      - 2
    .max_flat_workgroup_size: 256
    .name:           workgroup_z
    .private_segment_fixed_size: 0
    .sgpr_count:     3
    .sgpr_spill_count: 0
    .symbol:         workgroup_z.kd
    .uniform_work_group_size: 1
    .uses_dynamic_stack: false
    .vgpr_count:     2
    .vgpr_spill_count: 0
    .wavefront_size: 32
    .workgroup_processor_mode: 1
  - .args:
      - .address_space:  global
        .offset:         0
        .size:           8
        .type_name:      'uint*'
        .value_kind:     global_buffer
    .gfx1250_revision: B0
    .group_segment_fixed_size: 0
    .kernarg_segment_align: 8
    .kernarg_segment_size: 8
    .language:       OpenCL C
    .language_version:
      - 1
      - 2
    .max_flat_workgroup_size: 256
    .name:           workgroup_xyz
    .private_segment_fixed_size: 0
    .sgpr_count:     4
    .sgpr_spill_count: 0
    .symbol:         workgroup_xyz.kd
    .uniform_work_group_size: 1
    .uses_dynamic_stack: false
    .vgpr_count:     4
    .vgpr_spill_count: 0
    .wavefront_size: 32
    .workgroup_processor_mode: 1
  - .args:
      - .address_space:  global
        .offset:         0
        .size:           8
        .type_name:      'uint*'
        .value_kind:     global_buffer
      - .offset:         8
        .size:           4
        .value_kind:     hidden_block_count_x
      - .offset:         12
        .size:           4
        .value_kind:     hidden_block_count_y
      - .offset:         16
        .size:           4
        .value_kind:     hidden_block_count_z
      - .offset:         20
        .size:           2
        .value_kind:     hidden_group_size_x
      - .offset:         22
        .size:           2
        .value_kind:     hidden_group_size_y
      - .offset:         24
        .size:           2
        .value_kind:     hidden_group_size_z
      - .offset:         26
        .size:           2
        .value_kind:     hidden_remainder_x
      - .offset:         28
        .size:           2
        .value_kind:     hidden_remainder_y
      - .offset:         30
        .size:           2
        .value_kind:     hidden_remainder_z
      - .offset:         48
        .size:           8
        .value_kind:     hidden_global_offset_x
      - .offset:         56
        .size:           8
        .value_kind:     hidden_global_offset_y
      - .offset:         64
        .size:           8
        .value_kind:     hidden_global_offset_z
      - .offset:         72
        .size:           2
        .value_kind:     hidden_grid_dims
      - .offset:         208
        .size:           8
        .value_kind:     hidden_queue_ptr
    .gfx1250_revision: B0
    .group_segment_fixed_size: 0
    .kernarg_segment_align: 8
    .kernarg_segment_size: 264
    .language:       OpenCL C
    .language_version:
      - 1
      - 2
    .max_flat_workgroup_size: 256
    .name:           workgroup_xyz_user_sgprs
    .private_segment_fixed_size: 0
    .sgpr_count:     8
    .sgpr_spill_count: 0
    .symbol:         workgroup_xyz_user_sgprs.kd
    .uniform_work_group_size: 1
    .uses_dynamic_stack: false
    .vgpr_count:     4
    .vgpr_spill_count: 0
    .wavefront_size: 32
    .workgroup_processor_mode: 1
amdhsa.target:   amdgcn-amd-amdhsa--gfx1201
amdhsa.version:
  - 1
  - 2
...

	.end_amdgpu_metadata
