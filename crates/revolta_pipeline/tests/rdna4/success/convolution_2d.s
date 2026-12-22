	.amdgcn_target "amdgcn-amd-amdhsa--gfx1201"
	.amdhsa_code_object_version 6
	.text
	.protected	convolution_2d          ; -- Begin function convolution_2d
	.globl	convolution_2d
	.p2align	8
	.type	convolution_2d,@function
convolution_2d:                         ; @convolution_2d
	.cfi_startproc
; %bb.0:
	.cfi_escape 0x0f, 0x04, 0x30, 0x36, 0xe9, 0x02 ; CFA is 0 in private_wave aspace
	.cfi_undefined 16
	s_clause 0x1
	s_load_b128 s[8:11], s[0:1], 0x0
	s_load_b64 s[12:13], s[0:1], 0x10
	v_lshrrev_b32_e32 v1, 2, v0
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)
	v_and_b32_e32 v1, 62, v1
	v_add_lshl_u32 v7, v1, v0, 2
	s_wait_kmcnt 0x0
	s_clause 0x2
	global_load_b96 v[1:3], v7, s[8:9]
	global_load_b96 v[4:6], v7, s[8:9] offset:40
	global_load_b96 v[7:9], v7, s[8:9] offset:80
	s_load_b256 s[0:7], s[10:11], 0x0
	v_lshlrev_b32_e32 v0, 2, v0
	s_wait_loadcnt 0x2
	s_wait_kmcnt 0x0
	v_fma_f32 v1, v1, s0, 0
	s_load_b32 s0, s[10:11], 0x20
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)
	v_fmac_f32_e32 v1, s1, v2
	v_fmac_f32_e32 v1, s2, v3
	s_wait_loadcnt 0x1
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)
	v_fmac_f32_e32 v1, s3, v4
	v_fmac_f32_e32 v1, s4, v5
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)
	v_fmac_f32_e32 v1, s5, v6
	s_wait_loadcnt 0x0
	v_fmac_f32_e32 v1, s6, v7
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)
	v_fmac_f32_e32 v1, s7, v8
	s_wait_kmcnt 0x0
	v_fmac_f32_e32 v1, s0, v9
	global_store_b32 v0, v1, s[12:13]
	s_endpgm
.Lfunc_end0:
	.size	convolution_2d, .Lfunc_end0-convolution_2d
	.cfi_endproc
	.section	.rodata,"a",@progbits
	.p2align	6, 0x0
	.amdhsa_kernel convolution_2d
		.amdhsa_group_segment_fixed_size 0
		.amdhsa_private_segment_fixed_size 0
		.amdhsa_kernarg_size 24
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
		.amdhsa_next_free_vgpr 10
		.amdhsa_next_free_sgpr 14
		.amdhsa_reserve_vcc 0
		.amdhsa_float_round_mode_32 0
		.amdhsa_float_round_mode_16_64 0
		.amdhsa_float_denorm_mode_32 3
		.amdhsa_float_denorm_mode_16_64 3
		.amdhsa_fp16_overflow 0
		.amdhsa_workgroup_processor_mode 1
		.amdhsa_memory_ordered 1
		.amdhsa_forward_progress 1
		.amdhsa_inst_pref_size ((instprefsize(.Lfunc_end0-convolution_2d)<<4)&4080)>>4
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
	.set .Lconvolution_2d.num_vgpr, 10
	.set .Lconvolution_2d.num_agpr, 0
	.set .Lconvolution_2d.numbered_sgpr, 14
	.set .Lconvolution_2d.num_named_barrier, 0
	.set .Lconvolution_2d.private_seg_size, 0
	.set .Lconvolution_2d.uses_vcc, 0
	.set .Lconvolution_2d.uses_flat_scratch, 0
	.set .Lconvolution_2d.has_dyn_sized_stack, 0
	.set .Lconvolution_2d.has_recursion, 0
	.set .Lconvolution_2d.has_indirect_call, 0
	.section	.AMDGPU.csdata,"",@progbits
; Kernel info:
; codeLenInByte = 196
; TotalNumSgprs: 14
; NumVgprs: 10
; ScratchSize: 0
; MemoryBound: 0
; FloatMode: 240
; IeeeMode: 1
; LDSByteSize: 0 bytes/workgroup (compile time only)
; SGPRBlocks: 0
; VGPRBlocks: 1
; NumSGPRsForWavesPerEU: 14
; NumVGPRsForWavesPerEU: 10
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
	.protected	__clang_ocl_kern_imp_convolution_2d ; -- Begin function __clang_ocl_kern_imp_convolution_2d
	.globl	__clang_ocl_kern_imp_convolution_2d
	.p2align	7
	.type	__clang_ocl_kern_imp_convolution_2d,@function
__clang_ocl_kern_imp_convolution_2d:    ; @__clang_ocl_kern_imp_convolution_2d
	.cfi_startproc
; %bb.0:
	.cfi_escape 0x0f, 0x09, 0x90, 0x40, 0x94, 0x04, 0x35, 0x24, 0x36, 0xe9, 0x02 ; 
	.cfi_llvm_register_pair 16, 62, 32, 63, 32
	.cfi_undefined 1536
	.cfi_undefined 1537
	.cfi_undefined 1538
	.cfi_undefined 1542
	.cfi_undefined 1543
	.cfi_undefined 1544
	.cfi_undefined 1545
	.cfi_undefined 1546
	.cfi_undefined 1547
	.cfi_undefined 1548
	.cfi_undefined 1549
	.cfi_undefined 1550
	.cfi_undefined 1551
	.cfi_undefined 1552
	.cfi_undefined 1553
	.cfi_undefined 1554
	.cfi_undefined 1555
	.cfi_undefined 1556
	.cfi_undefined 1557
	.cfi_undefined 1558
	s_wait_loadcnt_dscnt 0x0
	s_wait_expcnt 0x0
	s_wait_samplecnt 0x0
	s_wait_bvhcnt 0x0
	s_wait_kmcnt 0x0
	v_bfe_u32 v6, v31, 3, 7
	v_and_b32_e32 v7, 7, v31
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)
	v_mul_u32_u24_e32 v6, 10, v6
	v_add_lshl_u32 v6, v6, v7, 2
	s_delay_alu instid0(VALU_DEP_1)
	v_add_co_u32 v0, vcc_lo, v0, v6
	s_wait_alu depctr_va_vcc(0)
	v_add_co_ci_u32_e64 v1, null, 0, v1, vcc_lo
	global_load_b128 v[6:9], v[2:3], off
	s_clause 0x1
	global_load_b96 v[14:16], v[0:1], off
	global_load_b96 v[17:19], v[0:1], off offset:40
	global_load_b128 v[10:13], v[2:3], off offset:16
	global_load_b96 v[20:22], v[0:1], off offset:80
	global_load_b32 v0, v[2:3], off offset:32
	v_and_b32_e32 v1, 0x3ff, v31
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_1)
	v_lshlrev_b32_e32 v1, 2, v1
	s_wait_loadcnt 0x4
	v_fma_f32 v2, v14, v6, 0
	v_fmac_f32_e32 v2, v15, v7
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)
	v_fmac_f32_e32 v2, v16, v8
	s_wait_loadcnt 0x3
	v_fmac_f32_e32 v2, v17, v9
	s_wait_loadcnt 0x2
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)
	v_fmac_f32_e32 v2, v18, v10
	v_fmac_f32_e32 v2, v19, v11
	s_wait_loadcnt 0x1
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)
	v_fmac_f32_e32 v2, v20, v12
	v_fmac_f32_e32 v2, v21, v13
	s_wait_loadcnt 0x0
	s_delay_alu instid0(VALU_DEP_1)
	v_fmac_f32_e32 v2, v22, v0
	v_add_co_u32 v0, vcc_lo, v4, v1
	s_wait_alu depctr_va_vcc(0)
	v_add_co_ci_u32_e64 v1, null, 0, v5, vcc_lo
	global_store_b32 v[0:1], v2, off
	s_setpc_b64 s[30:31]
.Lfunc_end1:
	.size	__clang_ocl_kern_imp_convolution_2d, .Lfunc_end1-__clang_ocl_kern_imp_convolution_2d
	.cfi_endproc
                                        ; -- End function
	.set .L__clang_ocl_kern_imp_convolution_2d.num_vgpr, 32
	.set .L__clang_ocl_kern_imp_convolution_2d.num_agpr, 0
	.set .L__clang_ocl_kern_imp_convolution_2d.numbered_sgpr, 32
	.set .L__clang_ocl_kern_imp_convolution_2d.num_named_barrier, 0
	.set .L__clang_ocl_kern_imp_convolution_2d.private_seg_size, 0
	.set .L__clang_ocl_kern_imp_convolution_2d.uses_vcc, 1
	.set .L__clang_ocl_kern_imp_convolution_2d.uses_flat_scratch, 0
	.set .L__clang_ocl_kern_imp_convolution_2d.has_dyn_sized_stack, 0
	.set .L__clang_ocl_kern_imp_convolution_2d.has_recursion, 0
	.set .L__clang_ocl_kern_imp_convolution_2d.has_indirect_call, 0
	.section	.AMDGPU.csdata,"",@progbits
; Function info:
; codeLenInByte = 276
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
    .gfx1250_revision: B0
    .group_segment_fixed_size: 0
    .kernarg_segment_align: 8
    .kernarg_segment_size: 24
    .language:       OpenCL C
    .language_version:
      - 1
      - 2
    .max_flat_workgroup_size: 256
    .name:           convolution_2d
    .private_segment_fixed_size: 0
    .sgpr_count:     14
    .sgpr_spill_count: 0
    .symbol:         convolution_2d.kd
    .uniform_work_group_size: 1
    .uses_dynamic_stack: false
    .vgpr_count:     10
    .vgpr_spill_count: 0
    .wavefront_size: 32
    .workgroup_processor_mode: 1
amdhsa.target:   amdgcn-amd-amdhsa--gfx1201
amdhsa.version:
  - 1
  - 2
...

	.end_amdgpu_metadata
