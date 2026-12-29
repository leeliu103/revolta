	.amdgcn_target "amdgcn-amd-amdhsa--gfx1201"
	.amdhsa_code_object_version 6
	.text
	.protected	bf16_buffer             ; -- Begin function bf16_buffer
	.globl	bf16_buffer
	.p2align	8
	.type	bf16_buffer,@function
bf16_buffer:                            ; @bf16_buffer
	.cfi_startproc
; %bb.0:
	.cfi_escape 0x0f, 0x04, 0x30, 0x36, 0xe9, 0x02 ; CFA is 0 in private_wave aspace
	.cfi_undefined 16
	s_load_b128 s[0:3], s[0:1], 0x0
	v_lshlrev_b32_e32 v0, 1, v0
	s_mov_b32 s7, 0x30020000
	s_movk_i32 s6, 0x80
	s_delay_alu instid0(VALU_DEP_1)
	v_sub_nc_u32_e32 v1, 0x7e, v0
	s_wait_kmcnt 0x0
	s_and_b32 s5, s1, 0xffff
	s_mov_b32 s4, s0
	s_and_b32 s0, s3, 0xffff
	s_mov_b64 s[10:11], s[6:7]
	s_mov_b64 s[8:9], s[4:5]
	s_mov_b32 s8, s2
	s_mov_b32 s9, s0
	;;#ASMSTART
	buffer_load_u16 v2, v0, s[4:7], null offen
	s_wait_loadcnt 0x0
	buffer_store_b16 v2, v1, s[8:11], null offen
	;;#ASMEND
	s_endpgm
.Lfunc_end0:
	.size	bf16_buffer, .Lfunc_end0-bf16_buffer
	.cfi_endproc
	.section	.rodata,"a",@progbits
	.p2align	6, 0x0
	.amdhsa_kernel bf16_buffer
		.amdhsa_group_segment_fixed_size 0
		.amdhsa_private_segment_fixed_size 0
		.amdhsa_kernarg_size 16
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
		.amdhsa_next_free_vgpr 3
		.amdhsa_next_free_sgpr 12
		.amdhsa_reserve_vcc 0
		.amdhsa_float_round_mode_32 0
		.amdhsa_float_round_mode_16_64 0
		.amdhsa_float_denorm_mode_32 3
		.amdhsa_float_denorm_mode_16_64 3
		.amdhsa_fp16_overflow 0
		.amdhsa_workgroup_processor_mode 1
		.amdhsa_memory_ordered 1
		.amdhsa_forward_progress 1
		.amdhsa_inst_pref_size ((instprefsize(.Lfunc_end0-bf16_buffer)<<4)&4080)>>4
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
	.set .Lbf16_buffer.num_vgpr, 3
	.set .Lbf16_buffer.num_agpr, 0
	.set .Lbf16_buffer.numbered_sgpr, 12
	.set .Lbf16_buffer.num_named_barrier, 0
	.set .Lbf16_buffer.private_seg_size, 0
	.set .Lbf16_buffer.uses_vcc, 0
	.set .Lbf16_buffer.uses_flat_scratch, 0
	.set .Lbf16_buffer.has_dyn_sized_stack, 0
	.set .Lbf16_buffer.has_recursion, 0
	.set .Lbf16_buffer.has_indirect_call, 0
	.section	.AMDGPU.csdata,"",@progbits
; Kernel info:
; codeLenInByte = 140
; TotalNumSgprs: 12
; NumVgprs: 3
; ScratchSize: 0
; MemoryBound: 0
; FloatMode: 240
; IeeeMode: 1
; LDSByteSize: 0 bytes/workgroup (compile time only)
; SGPRBlocks: 0
; VGPRBlocks: 0
; NumSGPRsForWavesPerEU: 12
; NumVGPRsForWavesPerEU: 3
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
	.protected	__clang_ocl_kern_imp_bf16_buffer ; -- Begin function __clang_ocl_kern_imp_bf16_buffer
	.globl	__clang_ocl_kern_imp_bf16_buffer
	.p2align	7
	.type	__clang_ocl_kern_imp_bf16_buffer,@function
__clang_ocl_kern_imp_bf16_buffer:       ; @__clang_ocl_kern_imp_bf16_buffer
	.cfi_startproc
; %bb.0:
	.cfi_escape 0x0f, 0x09, 0x90, 0x40, 0x94, 0x04, 0x35, 0x24, 0x36, 0xe9, 0x02 ; 
	.cfi_llvm_register_pair 16, 62, 32, 63, 32
	.cfi_undefined 1536
	.cfi_undefined 1537
	.cfi_undefined 1538
	.cfi_undefined 32
	.cfi_undefined 33
	.cfi_undefined 34
	.cfi_undefined 35
	.cfi_undefined 36
	.cfi_undefined 37
	.cfi_undefined 38
	.cfi_undefined 39
	.cfi_undefined 40
	.cfi_undefined 41
	s_wait_loadcnt_dscnt 0x0
	s_wait_expcnt 0x0
	s_wait_samplecnt 0x0
	s_wait_bvhcnt 0x0
	s_wait_kmcnt 0x0
	v_readfirstlane_b32 s1, v1
	v_lshlrev_b32_e32 v1, 1, v31
	v_readfirstlane_b32 s4, v3
	v_readfirstlane_b32 s0, v0
	v_readfirstlane_b32 s8, v2
	s_mov_b32 s3, 0x30020000
	v_and_b32_e32 v0, 0x7fe, v1
	s_movk_i32 s2, 0x80
	s_and_b32 s1, s1, 0xffff
	s_and_b32 s9, s4, 0xffff
	s_wait_alu depctr_sa_sdst(0)
	s_mov_b64 s[6:7], s[2:3]
	s_mov_b64 s[4:5], s[0:1]
	v_sub_nc_u32_e32 v1, 0x7e, v0
	s_mov_b32 s4, s8
	s_mov_b32 s5, s9
	;;#ASMSTART
	buffer_load_u16 v2, v0, s[0:3], null offen
	s_wait_loadcnt 0x0
	buffer_store_b16 v2, v1, s[4:7], null offen
	;;#ASMEND
	s_wait_alu depctr_sa_sdst(0)
	s_setpc_b64 s[30:31]
.Lfunc_end1:
	.size	__clang_ocl_kern_imp_bf16_buffer, .Lfunc_end1-__clang_ocl_kern_imp_bf16_buffer
	.cfi_endproc
                                        ; -- End function
	.set .L__clang_ocl_kern_imp_bf16_buffer.num_vgpr, 32
	.set .L__clang_ocl_kern_imp_bf16_buffer.num_agpr, 0
	.set .L__clang_ocl_kern_imp_bf16_buffer.numbered_sgpr, 32
	.set .L__clang_ocl_kern_imp_bf16_buffer.num_named_barrier, 0
	.set .L__clang_ocl_kern_imp_bf16_buffer.private_seg_size, 0
	.set .L__clang_ocl_kern_imp_bf16_buffer.uses_vcc, 0
	.set .L__clang_ocl_kern_imp_bf16_buffer.uses_flat_scratch, 0
	.set .L__clang_ocl_kern_imp_bf16_buffer.has_dyn_sized_stack, 0
	.set .L__clang_ocl_kern_imp_bf16_buffer.has_recursion, 0
	.set .L__clang_ocl_kern_imp_bf16_buffer.has_indirect_call, 0
	.section	.AMDGPU.csdata,"",@progbits
; Function info:
; codeLenInByte = 172
; TotalNumSgprs: 32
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
        .is_const:       true
        .offset:         0
        .size:           8
        .type_name:      'ushort*'
        .value_kind:     global_buffer
      - .address_space:  global
        .offset:         8
        .size:           8
        .type_name:      'ushort*'
        .value_kind:     global_buffer
    .gfx1250_revision: B0
    .group_segment_fixed_size: 0
    .kernarg_segment_align: 8
    .kernarg_segment_size: 16
    .language:       OpenCL C
    .language_version:
      - 1
      - 2
    .max_flat_workgroup_size: 256
    .name:           bf16_buffer
    .private_segment_fixed_size: 0
    .sgpr_count:     12
    .sgpr_spill_count: 0
    .symbol:         bf16_buffer.kd
    .uniform_work_group_size: 1
    .uses_dynamic_stack: false
    .vgpr_count:     3
    .vgpr_spill_count: 0
    .wavefront_size: 32
    .workgroup_processor_mode: 1
amdhsa.target:   amdgcn-amd-amdhsa--gfx1201
amdhsa.version:
  - 1
  - 2
...

	.end_amdgpu_metadata
