	.amdgcn_target "amdgcn-amd-amdhsa--gfx1201"
	.amdhsa_code_object_version 6
	.text
	.protected	bit_ops                 ; -- Begin function bit_ops
	.globl	bit_ops
	.p2align	8
	.type	bit_ops,@function
bit_ops:                                ; @bit_ops
	.cfi_startproc
; %bb.0:
	.cfi_escape 0x0f, 0x04, 0x30, 0x36, 0xe9, 0x02 ; CFA is 0 in private_wave aspace
	.cfi_undefined 16
	s_load_b256 s[0:7], s[0:1], 0x0
	v_lshlrev_b32_e32 v1, 2, v0
	v_dual_mov_b32 v3, 0x5a5a5a :: v_dual_lshlrev_b32 v30, 8, v0
	s_wait_kmcnt 0x0
	s_clause 0x2
	global_load_b32 v26, v1, s[0:1]
	global_load_b32 v27, v1, s[2:3]
	global_load_b32 v28, v1, s[0:1] offset:256
	v_mul_u32_u24_e32 v1, 0x100001, v0
	;;#ASMSTART
	s_wait_loadcnt 0x0
	;;#ASMEND
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)
	v_xor_b32_e32 v29, s2, v1
	v_xor_b32_e32 v31, 0x5a5a5a, v29
	v_add_nc_u32_e32 v32, 0x123456, v29
	v_sub_nc_u32_e32 v6, 0xffedcba9, v29
	v_lshrrev_b32_e32 v20, 2, v29
	v_and_b32_e32 v1, 0xffa5a5a5, v29
	v_min_u32_e32 v14, v29, v31
	v_add_nc_u32_e32 v21, v31, v29
	v_max_u32_e32 v15, v29, v31
	v_or_b32_e32 v2, 0x5a5a5a, v29
	v_lshlrev_b32_e32 v4, v31, v29
	v_sub_nc_u32_e32 v38, v32, v14
	v_lshrrev_b32_e32 v22, 1, v31
	v_bfe_u32 v7, v29, 5, 8
	v_lshrrev_b32_e32 v5, v31, v29
	v_lshl_or_b32 v8, v29, 4, v31
	v_xor_b32_e32 v13, v6, v31
	v_lshlrev_b32_e32 v6, 3, v21
	v_subrev_nc_u32_e32 v11, s2, v29
	v_add_nc_u32_e32 v9, v32, v29
	v_sub_nc_u32_e32 v10, v32, v31
	v_lshl_add_u32 v12, v32, 3, v31
	v_and_or_b32 v25, v32, v29, v31
	v_add3_u32 v24, v21, v20, 0x123456
	v_bfi_b32 v17, v29, 0xffa5a5a5, v32
	v_alignbit_b32 v18, v29, v31, v32.l
	v_alignbyte_b32 v19, v29, v31, v32.l
	v_add_nc_u32_e32 v20, v38, v15
	v_med3_u32 v23, v29, 3, 60
	v_min3_u32 v21, v29, v32, v22
	v_max3_u32 v22, v32, v22, v29
	s_clause 0x5
	global_store_b128 v30, v[1:4], s[4:5]
	global_store_b128 v30, v[5:8], s[4:5] offset:16
	global_store_b128 v30, v[9:12], s[4:5] offset:56
	global_store_b64 v30, v[24:25], s[4:5] offset:72
	global_store_b128 v30, v[17:20], s[4:5] offset:104
	global_store_b96 v30, v[21:23], s[4:5] offset:120
	v_bfe_i32 v33, v29, 0, 24
	v_xor_b32_e32 v34, 0xf0f0f0f0, v29
	v_bfe_i32 v35, v31, 0, 24
	s_wait_loadcnt 0x1
	v_dual_subrev_f32 v10, s2, v26 :: v_dual_add_f32 v1, v27, v26
	v_or3_b32 v37, v29, v32, 0x50
	v_dual_sub_f32 v2, v26, v27 :: v_dual_mul_f32 v3, v27, v26
	v_dual_min_num_f32 v4, v26, v27 :: v_dual_max_num_f32 v9, v26, v27
	v_xad_u32 v16, v32, v29, v31
	v_bfe_i32 v36, v32, 0, 24
	s_wait_loadcnt 0x0
	v_min3_num_f32 v5, v26, v28, v27
	v_max3_num_f32 v6, v26, v28, v27
	v_med3_num_f32 v7, v26, v27, v28
	v_minimum3_f32 v8, v27, v28, v26
	v_maximum3_f32 v11, v27, v28, v26
	s_clause 0x6
	global_store_b32 v30, v37, s[4:5] offset:32
	global_store_b128 v30, v[1:4], s[6:7] offset:36
	global_store_b32 v30, v9, s[6:7] offset:52
	global_store_b32 v30, v10, s[6:7] offset:84
	global_store_b128 v30, v[13:16], s[4:5] offset:88
	global_store_b128 v30, v[5:8], s[6:7] offset:132
	global_store_b32 v30, v11, s[6:7] offset:148
	; sched_barrier mask(0x00000000)
	v_lshrrev_b32_e32 v2, 1, v0
	v_lshrrev_b32_e32 v4, 2, v0
	v_and_b32_e32 v3, 7, v0
	v_lshrrev_b32_e32 v5, 3, v29
	v_lshrrev_b32_e32 v8, 8, v29
	v_xor_b32_e32 v6, v2, v0
	v_min_i32_e32 v1, v33, v35
	v_max_i32_e32 v2, v33, v35
	v_ashrrev_i32_e32 v0, v3, v34
	v_mul_u32_u24_e32 v3, v5, v29
	v_and_b32_e32 v12, v6, v4
	v_mul_hi_u32_u24_e32 v4, v29, v8
	v_mul_i32_i24_e32 v5, v31, v29
	v_mul_hi_i32_i24_e32 v6, v32, v29
	v_bfe_i32 v7, v34, 12, 12
	v_mad_u32_u24 v8, v29, v8, v34
	v_mad_i32_i24 v9, v31, v32, v34
	v_min3_i32 v10, v33, v36, v34
	v_max3_i32 v11, v35, v34, v36
	v_med3_i32 v13, v33, 2, 9
	s_clause 0x4
	global_store_b32 v30, v12, s[4:5] offset:80
	global_store_b128 v30, v[0:3], s[4:5] offset:152
	global_store_b128 v30, v[4:7], s[4:5] offset:168
	global_store_b128 v30, v[8:11], s[4:5] offset:184
	global_store_b32 v30, v13, s[4:5] offset:200
	;;#ASMSTART
	v_not_b32_e32 v0, v29
	;;#ASMEND
	global_store_b32 v30, v0, s[4:5] offset:204
	;;#ASMSTART
	v_not_b32_e64 v0, v29
	;;#ASMEND
	global_store_b32 v30, v0, s[4:5] offset:208
	;;#ASMSTART
	v_not_b32_e32 v0, 0
	;;#ASMEND
	global_store_b32 v30, v0, s[4:5] offset:212
	;;#ASMSTART
	v_not_b32_e64 v0, -1
	;;#ASMEND
	global_store_b32 v30, v0, s[4:5] offset:216
	;;#ASMSTART
	v_not_b32_e64 v0, s2
	;;#ASMEND
	global_store_b32 v30, v0, s[4:5] offset:220
	;;#ASMSTART
	v_not_b32_e32 v0, 0x87654321
	;;#ASMEND
	global_store_b32 v30, v0, s[4:5] offset:224
	s_endpgm
.Lfunc_end0:
	.size	bit_ops, .Lfunc_end0-bit_ops
	.cfi_endproc
	.section	.rodata,"a",@progbits
	.p2align	6, 0x0
	.amdhsa_kernel bit_ops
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
		.amdhsa_next_free_vgpr 39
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
		.amdhsa_inst_pref_size ((instprefsize(.Lfunc_end0-bit_ops)<<4)&4080)>>4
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
	.set .Lbit_ops.num_vgpr, 39
	.set .Lbit_ops.num_agpr, 0
	.set .Lbit_ops.numbered_sgpr, 8
	.set .Lbit_ops.num_named_barrier, 0
	.set .Lbit_ops.private_seg_size, 0
	.set .Lbit_ops.uses_vcc, 0
	.set .Lbit_ops.uses_flat_scratch, 0
	.set .Lbit_ops.has_dyn_sized_stack, 0
	.set .Lbit_ops.has_recursion, 0
	.set .Lbit_ops.has_indirect_call, 0
	.section	.AMDGPU.csdata,"",@progbits
; Kernel info:
; codeLenInByte = 948
; TotalNumSgprs: 8
; NumVgprs: 39
; ScratchSize: 0
; MemoryBound: 0
; FloatMode: 240
; IeeeMode: 1
; LDSByteSize: 0 bytes/workgroup (compile time only)
; SGPRBlocks: 0
; VGPRBlocks: 4
; NumSGPRsForWavesPerEU: 8
; NumVGPRsForWavesPerEU: 39
; Occupancy: 16
; WaveLimiterHint : 1
; COMPUTE_PGM_RSRC2:SCRATCH_EN: 0
; COMPUTE_PGM_RSRC2:USER_SGPR: 2
; COMPUTE_PGM_RSRC2:TRAP_HANDLER: 0
; COMPUTE_PGM_RSRC2:TGID_X_EN: 1
; COMPUTE_PGM_RSRC2:TGID_Y_EN: 0
; COMPUTE_PGM_RSRC2:TGID_Z_EN: 0
; COMPUTE_PGM_RSRC2:TIDIG_COMP_CNT: 0
	.text
	.protected	__clang_ocl_kern_imp_bit_ops ; -- Begin function __clang_ocl_kern_imp_bit_ops
	.globl	__clang_ocl_kern_imp_bit_ops
	.p2align	7
	.type	__clang_ocl_kern_imp_bit_ops,@function
__clang_ocl_kern_imp_bit_ops:           ; @__clang_ocl_kern_imp_bit_ops
	.cfi_startproc
; %bb.0:
	.cfi_escape 0x0f, 0x09, 0x90, 0x40, 0x94, 0x04, 0x35, 0x24, 0x36, 0xe9, 0x02 ; 
	.cfi_llvm_register_pair 16, 62, 32, 63, 32
	.cfi_undefined 1536
	.cfi_undefined 1537
	.cfi_undefined 1538
	.cfi_undefined 1539
	.cfi_undefined 1540
	.cfi_undefined 1541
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
	.cfi_undefined 1568
	.cfi_undefined 1569
	.cfi_undefined 1570
	.cfi_undefined 1571
	.cfi_undefined 1572
	.cfi_undefined 1573
	.cfi_undefined 1574
	.cfi_undefined 1575
	.cfi_undefined 1584
	.cfi_undefined 1585
	.cfi_undefined 32
	s_wait_loadcnt_dscnt 0x0
	s_wait_expcnt 0x0
	s_wait_samplecnt 0x0
	s_wait_bvhcnt 0x0
	s_wait_kmcnt 0x0
	v_and_b32_e32 v10, 0x3ff, v31
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)
	v_lshlrev_b32_e32 v11, 2, v10
	v_add_co_u32 v8, vcc_lo, v2, v11
	s_wait_alu depctr_va_vcc(0)
	v_add_co_ci_u32_e64 v9, null, 0, v3, vcc_lo
	v_add_co_u32 v0, vcc_lo, v0, v11
	s_wait_alu depctr_va_vcc(0)
	v_add_co_ci_u32_e64 v1, null, 0, v1, vcc_lo
	global_load_b32 v30, v[8:9], off
	s_clause 0x1
	global_load_b32 v32, v[0:1], off
	global_load_b32 v33, v[0:1], off offset:256
	v_mul_u32_u24_e32 v0, 0x100001, v10
	v_dual_mov_b32 v8, 0x5a5a5a :: v_dual_lshlrev_b32 v3, 8, v10
	;;#ASMSTART
	s_wait_loadcnt 0x0
	;;#ASMEND
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)
	v_xor_b32_e32 v34, v0, v2
	v_add_co_u32 v0, vcc_lo, v4, v3
	s_wait_alu depctr_va_vcc(0)
	v_add_co_ci_u32_e64 v1, null, 0, v5, vcc_lo
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_3) | instid1(VALU_DEP_4)
	v_xor_b32_e32 v35, 0x5a5a5a, v34
	v_add_nc_u32_e32 v36, 0x123456, v34
	v_sub_nc_u32_e32 v4, 0xffedcba9, v34
	v_add_co_u32 v26, vcc_lo, v6, v3
	v_min_u32_e32 v19, v34, v35
	v_add_nc_u32_e32 v25, v35, v34
	v_lshrrev_b32_e32 v3, 2, v34
	v_or3_b32 v28, v34, v36, 0x50
	v_sub_nc_u32_e32 v16, v34, v2
	v_add_nc_u32_e32 v14, v36, v34
	v_sub_nc_u32_e32 v15, v36, v35
	v_lshl_add_u32 v17, v36, 3, v35
	v_xor_b32_e32 v18, v4, v35
	v_max_u32_e32 v20, v34, v35
	v_lshrrev_b32_e32 v4, 1, v35
	v_sub_nc_u32_e32 v49, v36, v19
	s_wait_alu depctr_va_vcc(0)
	v_add_co_ci_u32_e64 v27, null, 0, v7, vcc_lo
	v_and_b32_e32 v6, 0xffa5a5a5, v34
	v_or_b32_e32 v7, 0x5a5a5a, v34
	v_lshlrev_b32_e32 v9, v35, v34
	v_bfe_u32 v12, v34, 5, 8
	v_lshrrev_b32_e32 v10, v35, v34
	v_lshl_or_b32 v13, v34, 4, v35
	v_lshlrev_b32_e32 v11, 3, v25
	v_and_or_b32 v29, v36, v34, v35
	s_clause 0x1
	global_store_b32 v[0:1], v28, off offset:32
	global_store_b128 v[0:1], v[14:17], off offset:56
	v_add3_u32 v28, v25, v3, 0x123456
	v_xad_u32 v21, v36, v34, v35
	v_med3_u32 v5, v34, 3, 60
	v_bfi_b32 v22, v34, 0xffa5a5a5, v36
	v_alignbit_b32 v23, v34, v35, v36.l
	v_alignbyte_b32 v24, v34, v35, v36.l
	v_min3_u32 v3, v34, v36, v4
	v_max3_u32 v4, v36, v4, v34
	v_add_nc_u32_e32 v25, v49, v20
	s_clause 0x5
	global_store_b128 v[0:1], v[6:9], off
	global_store_b128 v[0:1], v[10:13], off offset:16
	global_store_b64 v[0:1], v[28:29], off offset:72
	global_store_b128 v[0:1], v[18:21], off offset:88
	global_store_b128 v[0:1], v[22:25], off offset:104
	global_store_b96 v[0:1], v[3:5], off offset:120
	v_bfe_i32 v37, v34, 0, 24
	v_xor_b32_e32 v38, 0xf0f0f0f0, v34
	v_bfe_i32 v39, v35, 0, 24
	s_wait_loadcnt 0x1
	v_dual_add_f32 v3, v30, v32 :: v_dual_sub_f32 v4, v32, v30
	v_dual_mul_f32 v5, v30, v32 :: v_dual_min_num_f32 v6, v32, v30
	v_max_num_f32_e32 v11, v32, v30
	v_sub_f32_e32 v12, v32, v2
	s_wait_loadcnt 0x0
	v_min3_num_f32 v7, v32, v33, v30
	v_max3_num_f32 v8, v32, v33, v30
	v_med3_num_f32 v9, v32, v30, v33
	v_minimum3_f32 v10, v30, v33, v32
	v_maximum3_f32 v13, v30, v33, v32
	v_bfe_i32 v48, v36, 0, 24
	s_clause 0x4
	global_store_b128 v[26:27], v[3:6], off offset:36
	global_store_b32 v[26:27], v11, off offset:52
	global_store_b32 v[26:27], v12, off offset:84
	global_store_b128 v[26:27], v[7:10], off offset:132
	global_store_b32 v[26:27], v13, off offset:148
	; sched_barrier mask(0x00000000)
	v_lshrrev_b32_e32 v3, 1, v31
	v_bfe_u32 v7, v31, 2, 8
	v_and_b32_e32 v6, 7, v31
	v_lshrrev_b32_e32 v8, 3, v34
	v_lshrrev_b32_e32 v11, 8, v34
	v_xor_b32_e32 v9, v3, v31
	v_min_i32_e32 v4, v37, v39
	v_max_i32_e32 v5, v37, v39
	v_ashrrev_i32_e32 v3, v6, v38
	v_mul_u32_u24_e32 v6, v8, v34
	v_and_b32_e32 v15, v9, v7
	v_mul_hi_u32_u24_e32 v7, v34, v11
	v_mul_i32_i24_e32 v8, v35, v34
	v_mul_hi_i32_i24_e32 v9, v36, v34
	v_bfe_i32 v10, v38, 12, 12
	v_mad_u32_u24 v11, v34, v11, v38
	v_mad_i32_i24 v12, v35, v36, v38
	v_min3_i32 v13, v37, v48, v38
	v_max3_i32 v14, v39, v38, v48
	v_med3_i32 v16, v37, 2, 9
	s_clause 0x4
	global_store_b32 v[0:1], v15, off offset:80
	global_store_b128 v[0:1], v[3:6], off offset:152
	global_store_b128 v[0:1], v[7:10], off offset:168
	global_store_b128 v[0:1], v[11:14], off offset:184
	global_store_b32 v[0:1], v16, off offset:200
	v_readfirstlane_b32 s0, v2
	;;#ASMSTART
	v_not_b32_e32 v2, v34
	;;#ASMEND
	global_store_b32 v[0:1], v2, off offset:204
	;;#ASMSTART
	v_not_b32_e64 v2, v34
	;;#ASMEND
	global_store_b32 v[0:1], v2, off offset:208
	;;#ASMSTART
	v_not_b32_e32 v2, 0
	;;#ASMEND
	global_store_b32 v[0:1], v2, off offset:212
	;;#ASMSTART
	v_not_b32_e64 v2, -1
	;;#ASMEND
	global_store_b32 v[0:1], v2, off offset:216
	;;#ASMSTART
	v_not_b32_e64 v2, s0
	;;#ASMEND
	global_store_b32 v[0:1], v2, off offset:220
	;;#ASMSTART
	v_not_b32_e32 v2, 0x87654321
	;;#ASMEND
	global_store_b32 v[0:1], v2, off offset:224
	s_wait_alu depctr_va_sdst(0)
	s_setpc_b64 s[30:31]
.Lfunc_end1:
	.size	__clang_ocl_kern_imp_bit_ops, .Lfunc_end1-__clang_ocl_kern_imp_bit_ops
	.cfi_endproc
                                        ; -- End function
	.set .L__clang_ocl_kern_imp_bit_ops.num_vgpr, 50
	.set .L__clang_ocl_kern_imp_bit_ops.num_agpr, 0
	.set .L__clang_ocl_kern_imp_bit_ops.numbered_sgpr, 32
	.set .L__clang_ocl_kern_imp_bit_ops.num_named_barrier, 0
	.set .L__clang_ocl_kern_imp_bit_ops.private_seg_size, 0
	.set .L__clang_ocl_kern_imp_bit_ops.uses_vcc, 1
	.set .L__clang_ocl_kern_imp_bit_ops.uses_flat_scratch, 0
	.set .L__clang_ocl_kern_imp_bit_ops.has_dyn_sized_stack, 0
	.set .L__clang_ocl_kern_imp_bit_ops.has_recursion, 0
	.set .L__clang_ocl_kern_imp_bit_ops.has_indirect_call, 0
	.section	.AMDGPU.csdata,"",@progbits
; Function info:
; codeLenInByte = 1068
; TotalNumSgprs: 34
; NumVgprs: 50
; ScratchSize: 0
; MemoryBound: 0
	.text
	.p2alignl 7, 3214868480
	.fill 96, 4, 3214868480
	.section	.AMDGPU.gpr_maximums,"",@progbits
	.set amdgpu.max_num_vgpr, 50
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
        .type_name:      'uint*'
        .value_kind:     global_buffer
      - .address_space:  global
        .is_const:       true
        .offset:         8
        .size:           8
        .type_name:      'uint*'
        .value_kind:     global_buffer
      - .address_space:  global
        .offset:         16
        .size:           8
        .type_name:      'uint*'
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
    .name:           bit_ops
    .private_segment_fixed_size: 0
    .sgpr_count:     8
    .sgpr_spill_count: 0
    .symbol:         bit_ops.kd
    .uniform_work_group_size: 1
    .uses_dynamic_stack: false
    .vgpr_count:     39
    .vgpr_spill_count: 0
    .wavefront_size: 32
    .workgroup_processor_mode: 1
amdhsa.target:   amdgcn-amd-amdhsa--gfx1201
amdhsa.version:
  - 1
  - 2
...

	.end_amdgpu_metadata
