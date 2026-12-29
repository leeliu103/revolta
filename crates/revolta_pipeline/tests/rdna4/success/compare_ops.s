	.amdgcn_target "amdgcn-amd-amdhsa--gfx1201"
	.amdhsa_code_object_version 6
	.text
	.protected	compare_ops             ; -- Begin function compare_ops
	.globl	compare_ops
	.p2align	8
	.type	compare_ops,@function
compare_ops:                            ; @compare_ops
	.cfi_startproc
; %bb.0:
	.cfi_escape 0x0f, 0x04, 0x30, 0x36, 0xe9, 0x02 ; CFA is 0 in private_wave aspace
	.cfi_undefined 16
	s_load_b256 s[0:7], s[0:1], 0x0
	v_lshlrev_b32_e32 v1, 2, v0
	v_mul_u32_u24_e32 v0, 12, v0
	s_wait_kmcnt 0x0
	s_clause 0x1
	global_load_b32 v2, v1, s[2:3]
	global_load_b32 v1, v1, s[0:1]
	v_lshlrev_b32_e32 v0, 2, v0
	s_wait_loadcnt 0x0
	;;#ASMSTART
	v_cmp_lt_f32_e64 s0, v1, v2
	v_cndmask_b32_e64 v3, v1, v2, s0
	;;#ASMEND
	global_store_b32 v0, v3, s[4:5]
	;;#ASMSTART
	v_cmp_eq_f32_e64 s0, v1, v2
	v_cndmask_b32_e64 v3, v1, v2, s0
	;;#ASMEND
	global_store_b32 v0, v3, s[4:5] offset:4
	;;#ASMSTART
	v_cmp_le_f32_e64 s0, v1, v2
	v_cndmask_b32_e64 v3, v1, v2, s0
	;;#ASMEND
	global_store_b32 v0, v3, s[4:5] offset:8
	;;#ASMSTART
	v_cmp_gt_f32_e64 s0, v1, v2
	v_cndmask_b32_e64 v3, v1, v2, s0
	;;#ASMEND
	global_store_b32 v0, v3, s[4:5] offset:12
	;;#ASMSTART
	v_cmp_lg_f32_e64 s0, v1, v2
	v_cndmask_b32_e64 v3, v1, v2, s0
	;;#ASMEND
	global_store_b32 v0, v3, s[4:5] offset:16
	;;#ASMSTART
	v_cmp_ge_f32_e64 s0, v1, v2
	v_cndmask_b32_e64 v3, v1, v2, s0
	;;#ASMEND
	global_store_b32 v0, v3, s[4:5] offset:20
	;;#ASMSTART
	v_cmp_nge_f32_e64 s0, v1, v2
	v_cndmask_b32_e64 v3, v1, v2, s0
	;;#ASMEND
	global_store_b32 v0, v3, s[4:5] offset:24
	;;#ASMSTART
	v_cmp_nlg_f32_e64 s0, v1, v2
	v_cndmask_b32_e64 v3, v1, v2, s0
	;;#ASMEND
	global_store_b32 v0, v3, s[4:5] offset:28
	;;#ASMSTART
	v_cmp_ngt_f32_e64 s0, v1, v2
	v_cndmask_b32_e64 v3, v1, v2, s0
	;;#ASMEND
	global_store_b32 v0, v3, s[4:5] offset:32
	;;#ASMSTART
	v_cmp_nle_f32_e64 s0, v1, v2
	v_cndmask_b32_e64 v3, v1, v2, s0
	;;#ASMEND
	global_store_b32 v0, v3, s[4:5] offset:36
	;;#ASMSTART
	v_cmp_neq_f32_e64 s0, v1, v2
	v_cndmask_b32_e64 v3, v1, v2, s0
	;;#ASMEND
	global_store_b32 v0, v3, s[4:5] offset:40
	;;#ASMSTART
	v_cmp_nlt_f32_e64 s0, v1, v2
	v_cndmask_b32_e64 v3, v1, v2, s0
	;;#ASMEND
	global_store_b32 v0, v3, s[4:5] offset:44
	;;#ASMSTART
	v_cmp_lt_f32_e32 vcc_lo, v1, v2
	v_cndmask_b32_e32 v3, v1, v2, vcc_lo
	;;#ASMEND
	global_store_b32 v0, v3, s[6:7]
	;;#ASMSTART
	v_cmp_eq_f32_e32 vcc_lo, v1, v2
	v_cndmask_b32_e32 v3, v1, v2, vcc_lo
	;;#ASMEND
	global_store_b32 v0, v3, s[6:7] offset:4
	;;#ASMSTART
	v_cmp_le_f32_e32 vcc_lo, v1, v2
	v_cndmask_b32_e32 v3, v1, v2, vcc_lo
	;;#ASMEND
	global_store_b32 v0, v3, s[6:7] offset:8
	;;#ASMSTART
	v_cmp_gt_f32_e32 vcc_lo, v1, v2
	v_cndmask_b32_e32 v3, v1, v2, vcc_lo
	;;#ASMEND
	global_store_b32 v0, v3, s[6:7] offset:12
	;;#ASMSTART
	v_cmp_lg_f32_e32 vcc_lo, v1, v2
	v_cndmask_b32_e32 v3, v1, v2, vcc_lo
	;;#ASMEND
	global_store_b32 v0, v3, s[6:7] offset:16
	;;#ASMSTART
	v_cmp_ge_f32_e32 vcc_lo, v1, v2
	v_cndmask_b32_e32 v3, v1, v2, vcc_lo
	;;#ASMEND
	global_store_b32 v0, v3, s[6:7] offset:20
	;;#ASMSTART
	v_cmp_nge_f32_e32 vcc_lo, v1, v2
	v_cndmask_b32_e32 v3, v1, v2, vcc_lo
	;;#ASMEND
	global_store_b32 v0, v3, s[6:7] offset:24
	;;#ASMSTART
	v_cmp_nlg_f32_e32 vcc_lo, v1, v2
	v_cndmask_b32_e32 v3, v1, v2, vcc_lo
	;;#ASMEND
	global_store_b32 v0, v3, s[6:7] offset:28
	;;#ASMSTART
	v_cmp_ngt_f32_e32 vcc_lo, v1, v2
	v_cndmask_b32_e32 v3, v1, v2, vcc_lo
	;;#ASMEND
	global_store_b32 v0, v3, s[6:7] offset:32
	;;#ASMSTART
	v_cmp_nle_f32_e32 vcc_lo, v1, v2
	v_cndmask_b32_e32 v3, v1, v2, vcc_lo
	;;#ASMEND
	global_store_b32 v0, v3, s[6:7] offset:36
	;;#ASMSTART
	v_cmp_neq_f32_e32 vcc_lo, v1, v2
	v_cndmask_b32_e32 v3, v1, v2, vcc_lo
	;;#ASMEND
	global_store_b32 v0, v3, s[6:7] offset:40
	;;#ASMSTART
	v_cmp_nlt_f32_e32 vcc_lo, v1, v2
	v_cndmask_b32_e32 v3, v1, v2, vcc_lo
	;;#ASMEND
	global_store_b32 v0, v3, s[6:7] offset:44
	s_endpgm
.Lfunc_end0:
	.size	compare_ops, .Lfunc_end0-compare_ops
	.cfi_endproc
	.section	.rodata,"a",@progbits
	.p2align	6, 0x0
	.amdhsa_kernel compare_ops
		.amdhsa_group_segment_fixed_size 0
		.amdhsa_private_segment_fixed_size 0
		.amdhsa_kernarg_size 32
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
		.amdhsa_next_free_vgpr 4
		.amdhsa_next_free_sgpr 8
		.amdhsa_reserve_vcc 1
		.amdhsa_float_round_mode_32 0
		.amdhsa_float_round_mode_16_64 0
		.amdhsa_float_denorm_mode_32 3
		.amdhsa_float_denorm_mode_16_64 3
		.amdhsa_fp16_overflow 0
		.amdhsa_workgroup_processor_mode 1
		.amdhsa_memory_ordered 1
		.amdhsa_forward_progress 1
		.amdhsa_inst_pref_size ((instprefsize(.Lfunc_end0-compare_ops)<<4)&4080)>>4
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
	.set .Lcompare_ops.num_vgpr, 4
	.set .Lcompare_ops.num_agpr, 0
	.set .Lcompare_ops.numbered_sgpr, 8
	.set .Lcompare_ops.num_named_barrier, 0
	.set .Lcompare_ops.private_seg_size, 0
	.set .Lcompare_ops.uses_vcc, 1
	.set .Lcompare_ops.uses_flat_scratch, 0
	.set .Lcompare_ops.has_dyn_sized_stack, 0
	.set .Lcompare_ops.has_recursion, 0
	.set .Lcompare_ops.has_indirect_call, 0
	.section	.AMDGPU.csdata,"",@progbits
; Kernel info:
; codeLenInByte = 1308
; TotalNumSgprs: 10
; NumVgprs: 4
; ScratchSize: 0
; MemoryBound: 0
; FloatMode: 240
; IeeeMode: 1
; LDSByteSize: 0 bytes/workgroup (compile time only)
; SGPRBlocks: 0
; VGPRBlocks: 0
; NumSGPRsForWavesPerEU: 10
; NumVGPRsForWavesPerEU: 4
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
	.protected	__clang_ocl_kern_imp_compare_ops ; -- Begin function __clang_ocl_kern_imp_compare_ops
	.globl	__clang_ocl_kern_imp_compare_ops
	.p2align	7
	.type	__clang_ocl_kern_imp_compare_ops,@function
__clang_ocl_kern_imp_compare_ops:       ; @__clang_ocl_kern_imp_compare_ops
	.cfi_startproc
; %bb.0:
	.cfi_escape 0x0f, 0x09, 0x90, 0x40, 0x94, 0x04, 0x35, 0x24, 0x36, 0xe9, 0x02 ; 
	.cfi_llvm_register_pair 16, 62, 32, 63, 32
	.cfi_undefined 1536
	.cfi_undefined 1537
	.cfi_undefined 1538
	.cfi_undefined 1539
	.cfi_undefined 1540
	.cfi_undefined 1544
	.cfi_undefined 1545
	.cfi_undefined 1546
	.cfi_undefined 32
	s_wait_loadcnt_dscnt 0x0
	s_wait_expcnt 0x0
	s_wait_samplecnt 0x0
	s_wait_bvhcnt 0x0
	s_wait_kmcnt 0x0
	v_and_b32_e32 v8, 0x3ff, v31
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)
	v_lshlrev_b32_e32 v9, 2, v8
	v_add_co_u32 v2, vcc_lo, v2, v9
	s_wait_alu depctr_va_vcc(0)
	v_add_co_ci_u32_e64 v3, null, 0, v3, vcc_lo
	v_add_co_u32 v0, vcc_lo, v0, v9
	s_wait_alu depctr_va_vcc(0)
	v_add_co_ci_u32_e64 v1, null, 0, v1, vcc_lo
	global_load_b32 v9, v[2:3], off
	global_load_b32 v10, v[0:1], off
	v_mul_u32_u24_e32 v0, 12, v8
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)
	v_lshlrev_b32_e32 v2, 2, v0
	v_add_co_u32 v0, vcc_lo, v4, v2
	s_wait_alu depctr_va_vcc(0)
	v_add_co_ci_u32_e64 v1, null, 0, v5, vcc_lo
	v_add_co_u32 v2, vcc_lo, v6, v2
	s_wait_alu depctr_va_vcc(0)
	v_add_co_ci_u32_e64 v3, null, 0, v7, vcc_lo
	s_wait_loadcnt 0x0
	;;#ASMSTART
	v_cmp_lt_f32_e64 s0, v10, v9
	v_cndmask_b32_e64 v4, v10, v9, s0
	;;#ASMEND
	global_store_b32 v[0:1], v4, off
	;;#ASMSTART
	v_cmp_eq_f32_e64 s0, v10, v9
	v_cndmask_b32_e64 v4, v10, v9, s0
	;;#ASMEND
	global_store_b32 v[0:1], v4, off offset:4
	;;#ASMSTART
	v_cmp_le_f32_e64 s0, v10, v9
	v_cndmask_b32_e64 v4, v10, v9, s0
	;;#ASMEND
	global_store_b32 v[0:1], v4, off offset:8
	;;#ASMSTART
	v_cmp_gt_f32_e64 s0, v10, v9
	v_cndmask_b32_e64 v4, v10, v9, s0
	;;#ASMEND
	global_store_b32 v[0:1], v4, off offset:12
	;;#ASMSTART
	v_cmp_lg_f32_e64 s0, v10, v9
	v_cndmask_b32_e64 v4, v10, v9, s0
	;;#ASMEND
	global_store_b32 v[0:1], v4, off offset:16
	;;#ASMSTART
	v_cmp_ge_f32_e64 s0, v10, v9
	v_cndmask_b32_e64 v4, v10, v9, s0
	;;#ASMEND
	global_store_b32 v[0:1], v4, off offset:20
	;;#ASMSTART
	v_cmp_nge_f32_e64 s0, v10, v9
	v_cndmask_b32_e64 v4, v10, v9, s0
	;;#ASMEND
	global_store_b32 v[0:1], v4, off offset:24
	;;#ASMSTART
	v_cmp_nlg_f32_e64 s0, v10, v9
	v_cndmask_b32_e64 v4, v10, v9, s0
	;;#ASMEND
	global_store_b32 v[0:1], v4, off offset:28
	;;#ASMSTART
	v_cmp_ngt_f32_e64 s0, v10, v9
	v_cndmask_b32_e64 v4, v10, v9, s0
	;;#ASMEND
	global_store_b32 v[0:1], v4, off offset:32
	;;#ASMSTART
	v_cmp_nle_f32_e64 s0, v10, v9
	v_cndmask_b32_e64 v4, v10, v9, s0
	;;#ASMEND
	global_store_b32 v[0:1], v4, off offset:36
	;;#ASMSTART
	v_cmp_neq_f32_e64 s0, v10, v9
	v_cndmask_b32_e64 v4, v10, v9, s0
	;;#ASMEND
	global_store_b32 v[0:1], v4, off offset:40
	;;#ASMSTART
	v_cmp_nlt_f32_e64 s0, v10, v9
	v_cndmask_b32_e64 v4, v10, v9, s0
	;;#ASMEND
	global_store_b32 v[0:1], v4, off offset:44
	;;#ASMSTART
	v_cmp_lt_f32_e32 vcc_lo, v10, v9
	v_cndmask_b32_e32 v0, v10, v9, vcc_lo
	;;#ASMEND
	global_store_b32 v[2:3], v0, off
	;;#ASMSTART
	v_cmp_eq_f32_e32 vcc_lo, v10, v9
	v_cndmask_b32_e32 v0, v10, v9, vcc_lo
	;;#ASMEND
	global_store_b32 v[2:3], v0, off offset:4
	;;#ASMSTART
	v_cmp_le_f32_e32 vcc_lo, v10, v9
	v_cndmask_b32_e32 v0, v10, v9, vcc_lo
	;;#ASMEND
	global_store_b32 v[2:3], v0, off offset:8
	;;#ASMSTART
	v_cmp_gt_f32_e32 vcc_lo, v10, v9
	v_cndmask_b32_e32 v0, v10, v9, vcc_lo
	;;#ASMEND
	global_store_b32 v[2:3], v0, off offset:12
	;;#ASMSTART
	v_cmp_lg_f32_e32 vcc_lo, v10, v9
	v_cndmask_b32_e32 v0, v10, v9, vcc_lo
	;;#ASMEND
	global_store_b32 v[2:3], v0, off offset:16
	;;#ASMSTART
	v_cmp_ge_f32_e32 vcc_lo, v10, v9
	v_cndmask_b32_e32 v0, v10, v9, vcc_lo
	;;#ASMEND
	global_store_b32 v[2:3], v0, off offset:20
	;;#ASMSTART
	v_cmp_nge_f32_e32 vcc_lo, v10, v9
	v_cndmask_b32_e32 v0, v10, v9, vcc_lo
	;;#ASMEND
	global_store_b32 v[2:3], v0, off offset:24
	;;#ASMSTART
	v_cmp_nlg_f32_e32 vcc_lo, v10, v9
	v_cndmask_b32_e32 v0, v10, v9, vcc_lo
	;;#ASMEND
	global_store_b32 v[2:3], v0, off offset:28
	;;#ASMSTART
	v_cmp_ngt_f32_e32 vcc_lo, v10, v9
	v_cndmask_b32_e32 v0, v10, v9, vcc_lo
	;;#ASMEND
	global_store_b32 v[2:3], v0, off offset:32
	;;#ASMSTART
	v_cmp_nle_f32_e32 vcc_lo, v10, v9
	v_cndmask_b32_e32 v0, v10, v9, vcc_lo
	;;#ASMEND
	global_store_b32 v[2:3], v0, off offset:36
	;;#ASMSTART
	v_cmp_neq_f32_e32 vcc_lo, v10, v9
	v_cndmask_b32_e32 v0, v10, v9, vcc_lo
	;;#ASMEND
	global_store_b32 v[2:3], v0, off offset:40
	;;#ASMSTART
	v_cmp_nlt_f32_e32 vcc_lo, v10, v9
	v_cndmask_b32_e32 v0, v10, v9, vcc_lo
	;;#ASMEND
	global_store_b32 v[2:3], v0, off offset:44
	s_setpc_b64 s[30:31]
.Lfunc_end1:
	.size	__clang_ocl_kern_imp_compare_ops, .Lfunc_end1-__clang_ocl_kern_imp_compare_ops
	.cfi_endproc
                                        ; -- End function
	.set .L__clang_ocl_kern_imp_compare_ops.num_vgpr, 32
	.set .L__clang_ocl_kern_imp_compare_ops.num_agpr, 0
	.set .L__clang_ocl_kern_imp_compare_ops.numbered_sgpr, 32
	.set .L__clang_ocl_kern_imp_compare_ops.num_named_barrier, 0
	.set .L__clang_ocl_kern_imp_compare_ops.private_seg_size, 0
	.set .L__clang_ocl_kern_imp_compare_ops.uses_vcc, 1
	.set .L__clang_ocl_kern_imp_compare_ops.uses_flat_scratch, 0
	.set .L__clang_ocl_kern_imp_compare_ops.has_dyn_sized_stack, 0
	.set .L__clang_ocl_kern_imp_compare_ops.has_recursion, 0
	.set .L__clang_ocl_kern_imp_compare_ops.has_indirect_call, 0
	.section	.AMDGPU.csdata,"",@progbits
; Function info:
; codeLenInByte = 1408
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
        .is_const:       true
        .offset:         0
        .size:           8
        .type_name:      'float*'
        .value_kind:     global_buffer
      - .address_space:  global
        .is_const:       true
        .offset:         8
        .size:           8
        .type_name:      'float*'
        .value_kind:     global_buffer
      - .address_space:  global
        .offset:         16
        .size:           8
        .type_name:      'float*'
        .value_kind:     global_buffer
      - .address_space:  global
        .offset:         24
        .size:           8
        .type_name:      'float*'
        .value_kind:     global_buffer
    .gfx1250_revision: B0
    .group_segment_fixed_size: 0
    .kernarg_segment_align: 8
    .kernarg_segment_size: 32
    .language:       OpenCL C
    .language_version:
      - 1
      - 2
    .max_flat_workgroup_size: 256
    .name:           compare_ops
    .private_segment_fixed_size: 0
    .sgpr_count:     10
    .sgpr_spill_count: 0
    .symbol:         compare_ops.kd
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
