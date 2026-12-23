	.amdgcn_target "amdgcn-amd-amdhsa--gfx1201"
	.amdhsa_code_object_version 6
	.text
	.protected	convolution_1d          ; -- Begin function convolution_1d
	.globl	convolution_1d
	.p2align	8
	.type	convolution_1d,@function
convolution_1d:                         ; @convolution_1d
	.cfi_startproc
; %bb.0:
	.cfi_escape 0x0f, 0x04, 0x30, 0x36, 0xe9, 0x02 ; CFA is 0 in private_wave aspace
	.cfi_undefined 16
	s_clause 0x1
	s_load_b128 s[16:19], s[0:1], 0x0
	s_load_b64 s[20:21], s[0:1], 0x10
	v_lshlrev_b32_e32 v24, 2, v0
	s_wait_kmcnt 0x0
	s_clause 0x6
	global_load_b128 v[0:3], v24, s[16:17]
	global_load_b128 v[4:7], v24, s[16:17] offset:16
	global_load_b128 v[8:11], v24, s[16:17] offset:32
	global_load_b128 v[12:15], v24, s[16:17] offset:48
	global_load_b128 v[16:19], v24, s[16:17] offset:64
	global_load_b128 v[20:23], v24, s[16:17] offset:80
	global_load_b32 v25, v24, s[16:17] offset:96
	s_load_b512 s[0:15], s[18:19], 0x0
	s_wait_loadcnt 0x6
	s_wait_kmcnt 0x0
	v_fma_f32 v0, v0, s0, 0
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)
	v_fmac_f32_e32 v0, s1, v1
	v_fmac_f32_e32 v0, s2, v2
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)
	v_fmac_f32_e32 v0, s3, v3
	s_wait_loadcnt 0x5
	v_fmac_f32_e32 v0, s4, v4
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)
	v_fmac_f32_e32 v0, s5, v5
	v_fmac_f32_e32 v0, s6, v6
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_1)
	v_fmac_f32_e32 v0, s7, v7
	s_load_b256 s[0:7], s[18:19], 0x40
	s_wait_loadcnt 0x4
	v_fmac_f32_e32 v0, s8, v8
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)
	v_fmac_f32_e32 v0, s9, v9
	v_fmac_f32_e32 v0, s10, v10
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)
	v_fmac_f32_e32 v0, s11, v11
	s_wait_loadcnt 0x3
	v_fmac_f32_e32 v0, s12, v12
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)
	v_fmac_f32_e32 v0, s13, v13
	v_fmac_f32_e32 v0, s14, v14
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_1)
	v_fmac_f32_e32 v0, s15, v15
	s_wait_loadcnt 0x2
	s_wait_kmcnt 0x0
	v_fmac_f32_e32 v0, s0, v16
	s_load_b32 s0, s[18:19], 0x60
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)
	v_fmac_f32_e32 v0, s1, v17
	v_fmac_f32_e32 v0, s2, v18
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)
	v_fmac_f32_e32 v0, s3, v19
	s_wait_loadcnt 0x1
	v_fmac_f32_e32 v0, s4, v20
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)
	v_fmac_f32_e32 v0, s5, v21
	v_fmac_f32_e32 v0, s6, v22
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_1)
	v_fmac_f32_e32 v0, s7, v23
	s_wait_loadcnt 0x0
	s_wait_kmcnt 0x0
	v_fmac_f32_e32 v0, s0, v25
	global_store_b32 v24, v0, s[20:21]
	s_endpgm
.Lfunc_end0:
	.size	convolution_1d, .Lfunc_end0-convolution_1d
	.cfi_endproc
	.section	.rodata,"a",@progbits
	.p2align	6, 0x0
	.amdhsa_kernel convolution_1d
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
		.amdhsa_next_free_vgpr 26
		.amdhsa_next_free_sgpr 22
		.amdhsa_reserve_vcc 0
		.amdhsa_float_round_mode_32 0
		.amdhsa_float_round_mode_16_64 0
		.amdhsa_float_denorm_mode_32 3
		.amdhsa_float_denorm_mode_16_64 3
		.amdhsa_fp16_overflow 0
		.amdhsa_workgroup_processor_mode 1
		.amdhsa_memory_ordered 1
		.amdhsa_forward_progress 1
		.amdhsa_inst_pref_size ((instprefsize(.Lfunc_end0-convolution_1d)<<4)&4080)>>4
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
	.set .Lconvolution_1d.num_vgpr, 26
	.set .Lconvolution_1d.num_agpr, 0
	.set .Lconvolution_1d.numbered_sgpr, 22
	.set .Lconvolution_1d.num_named_barrier, 0
	.set .Lconvolution_1d.private_seg_size, 0
	.set .Lconvolution_1d.uses_vcc, 0
	.set .Lconvolution_1d.uses_flat_scratch, 0
	.set .Lconvolution_1d.has_dyn_sized_stack, 0
	.set .Lconvolution_1d.has_recursion, 0
	.set .Lconvolution_1d.has_indirect_call, 0
	.section	.AMDGPU.csdata,"",@progbits
; Kernel info:
; codeLenInByte = 348
; TotalNumSgprs: 22
; NumVgprs: 26
; ScratchSize: 0
; MemoryBound: 1
; FloatMode: 240
; IeeeMode: 1
; LDSByteSize: 0 bytes/workgroup (compile time only)
; SGPRBlocks: 0
; VGPRBlocks: 3
; NumSGPRsForWavesPerEU: 22
; NumVGPRsForWavesPerEU: 26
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
	.protected	__clang_ocl_kern_imp_convolution_1d ; -- Begin function __clang_ocl_kern_imp_convolution_1d
	.globl	__clang_ocl_kern_imp_convolution_1d
	.p2align	7
	.type	__clang_ocl_kern_imp_convolution_1d,@function
__clang_ocl_kern_imp_convolution_1d:    ; @__clang_ocl_kern_imp_convolution_1d
	.cfi_startproc
; %bb.0:
	.cfi_escape 0x0f, 0x09, 0x90, 0x40, 0x94, 0x04, 0x35, 0x24, 0x36, 0xe9, 0x02 ; 
	.cfi_llvm_register_pair 16, 62, 32, 63, 32
	.cfi_undefined 1536
	.cfi_undefined 1537
	.cfi_undefined 1538
	.cfi_undefined 1539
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
	.cfi_undefined 1559
	.cfi_undefined 1560
	.cfi_undefined 1561
	.cfi_undefined 1562
	.cfi_undefined 1563
	.cfi_undefined 1564
	.cfi_undefined 1565
	.cfi_undefined 1566
	.cfi_undefined 1567
	.cfi_undefined 1568
	.cfi_undefined 1569
	.cfi_undefined 1570
	.cfi_undefined 1571
	.cfi_undefined 1572
	.cfi_undefined 1573
	.cfi_undefined 1574
	.cfi_undefined 1584
	.cfi_undefined 1585
	.cfi_undefined 1586
	.cfi_undefined 1587
	.cfi_undefined 1588
	.cfi_undefined 1589
	.cfi_undefined 1590
	.cfi_undefined 1591
	.cfi_undefined 1600
	.cfi_undefined 1601
	.cfi_undefined 1602
	.cfi_undefined 1603
	.cfi_undefined 1604
	.cfi_undefined 1605
	.cfi_undefined 1606
	.cfi_undefined 1607
	s_wait_loadcnt_dscnt 0x0
	s_wait_expcnt 0x0
	s_wait_samplecnt 0x0
	s_wait_bvhcnt 0x0
	s_wait_kmcnt 0x0
	v_and_b32_e32 v6, 0x3ff, v31
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)
	v_lshlrev_b32_e32 v38, 2, v6
	v_add_co_u32 v0, vcc_lo, v0, v38
	s_wait_alu depctr_va_vcc(0)
	v_add_co_ci_u32_e64 v1, null, 0, v1, vcc_lo
	global_load_b128 v[6:9], v[0:1], off
	s_clause 0x1
	global_load_b128 v[10:13], v[2:3], off
	global_load_b128 v[14:17], v[2:3], off offset:16
	s_clause 0x1
	global_load_b128 v[18:21], v[0:1], off offset:16
	global_load_b128 v[22:25], v[0:1], off offset:32
	s_clause 0x1
	global_load_b128 v[26:29], v[2:3], off offset:32
	global_load_b128 v[30:33], v[2:3], off offset:48
	s_clause 0x1
	global_load_b128 v[34:37], v[0:1], off offset:48
	global_load_b128 v[48:51], v[0:1], off offset:64
	s_clause 0x1
	global_load_b128 v[52:55], v[2:3], off offset:64
	global_load_b128 v[64:67], v[2:3], off offset:80
	global_load_b128 v[68:71], v[0:1], off offset:80
	global_load_b32 v2, v[2:3], off offset:96
	global_load_b32 v0, v[0:1], off offset:96
	s_wait_loadcnt 0xc
	v_fma_f32 v3, v6, v10, 0
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)
	v_fmac_f32_e32 v3, v7, v11
	v_fmac_f32_e32 v3, v8, v12
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)
	v_fmac_f32_e32 v3, v9, v13
	s_wait_loadcnt 0xa
	v_fmac_f32_e32 v3, v18, v14
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)
	v_fmac_f32_e32 v3, v19, v15
	v_fmac_f32_e32 v3, v20, v16
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)
	v_fmac_f32_e32 v3, v21, v17
	s_wait_loadcnt 0x8
	v_fmac_f32_e32 v3, v22, v26
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)
	v_fmac_f32_e32 v3, v23, v27
	v_fmac_f32_e32 v3, v24, v28
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)
	v_fmac_f32_e32 v3, v25, v29
	s_wait_loadcnt 0x6
	v_fmac_f32_e32 v3, v34, v30
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)
	v_fmac_f32_e32 v3, v35, v31
	v_fmac_f32_e32 v3, v36, v32
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)
	v_fmac_f32_e32 v3, v37, v33
	s_wait_loadcnt 0x4
	v_fmac_f32_e32 v3, v48, v52
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)
	v_fmac_f32_e32 v3, v49, v53
	v_fmac_f32_e32 v3, v50, v54
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)
	v_fmac_f32_e32 v3, v51, v55
	s_wait_loadcnt 0x2
	v_fmac_f32_e32 v3, v68, v64
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)
	v_fmac_f32_e32 v3, v69, v65
	v_fmac_f32_e32 v3, v70, v66
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)
	v_fmac_f32_e32 v3, v71, v67
	s_wait_loadcnt 0x0
	v_fmac_f32_e32 v3, v0, v2
	v_add_co_u32 v0, vcc_lo, v4, v38
	s_wait_alu depctr_va_vcc(0)
	v_add_co_ci_u32_e64 v1, null, 0, v5, vcc_lo
	global_store_b32 v[0:1], v3, off
	s_setpc_b64 s[30:31]
.Lfunc_end1:
	.size	__clang_ocl_kern_imp_convolution_1d, .Lfunc_end1-__clang_ocl_kern_imp_convolution_1d
	.cfi_endproc
                                        ; -- End function
	.set .L__clang_ocl_kern_imp_convolution_1d.num_vgpr, 72
	.set .L__clang_ocl_kern_imp_convolution_1d.num_agpr, 0
	.set .L__clang_ocl_kern_imp_convolution_1d.numbered_sgpr, 32
	.set .L__clang_ocl_kern_imp_convolution_1d.num_named_barrier, 0
	.set .L__clang_ocl_kern_imp_convolution_1d.private_seg_size, 0
	.set .L__clang_ocl_kern_imp_convolution_1d.uses_vcc, 1
	.set .L__clang_ocl_kern_imp_convolution_1d.uses_flat_scratch, 0
	.set .L__clang_ocl_kern_imp_convolution_1d.has_dyn_sized_stack, 0
	.set .L__clang_ocl_kern_imp_convolution_1d.has_recursion, 0
	.set .L__clang_ocl_kern_imp_convolution_1d.has_indirect_call, 0
	.section	.AMDGPU.csdata,"",@progbits
; Function info:
; codeLenInByte = 460
; TotalNumSgprs: 34
; NumVgprs: 72
; ScratchSize: 0
; MemoryBound: 1
	.text
	.p2alignl 7, 3214868480
	.fill 96, 4, 3214868480
	.section	.AMDGPU.gpr_maximums,"",@progbits
	.set amdgpu.max_num_vgpr, 72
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
    .name:           convolution_1d
    .private_segment_fixed_size: 0
    .sgpr_count:     22
    .sgpr_spill_count: 0
    .symbol:         convolution_1d.kd
    .uniform_work_group_size: 1
    .uses_dynamic_stack: false
    .vgpr_count:     26
    .vgpr_spill_count: 0
    .wavefront_size: 32
    .workgroup_processor_mode: 1
amdhsa.target:   amdgcn-amd-amdhsa--gfx1201
amdhsa.version:
  - 1
  - 2
...

	.end_amdgpu_metadata
