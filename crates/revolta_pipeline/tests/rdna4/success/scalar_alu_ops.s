	.amdgcn_target "amdgcn-amd-amdhsa--gfx1201"
	.amdhsa_code_object_version 6
	.text
	.protected	scalar_alu_ops          ; -- Begin function scalar_alu_ops
	.globl	scalar_alu_ops
	.p2align	8
	.type	scalar_alu_ops,@function
scalar_alu_ops:                         ; @scalar_alu_ops
	.cfi_startproc
; %bb.0:
	.cfi_escape 0x0f, 0x04, 0x30, 0x36, 0xe9, 0x02 ; CFA is 0 in private_wave aspace
	.cfi_undefined 16
	s_clause 0x1
	s_load_b256 s[4:11], s[0:1], 0x8
	s_load_b64 s[0:1], s[0:1], 0x0
	s_wait_kmcnt 0x0
	;;#ASMSTART
	s_sub_co_u32 s2, s4, s5
	s_cselect_b32 s3, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v1, s3 :: v_dual_lshlrev_b32 v6, 9, v0
	v_mov_b32_e32 v0, s2
	global_store_b64 v6, v[0:1], s[0:1]
	;;#ASMSTART
	s_cmp_eq_u32 s4, s4
	s_sub_co_ci_u32 s2, s4, s5
	s_cselect_b32 s3, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	global_store_b64 v6, v[0:1], s[0:1] offset:8
	;;#ASMSTART
	s_min_i32 s2, s4, s5
	s_cselect_b32 s3, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	global_store_b64 v6, v[0:1], s[0:1] offset:16
	;;#ASMSTART
	s_min_u32 s2, s4, s5
	s_cselect_b32 s3, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	global_store_b64 v6, v[0:1], s[0:1] offset:24
	;;#ASMSTART
	s_max_u32 s2, s4, s5
	s_cselect_b32 s3, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	global_store_b64 v6, v[0:1], s[0:1] offset:32
	;;#ASMSTART
	s_or_b32 s2, s4, s5
	s_cselect_b32 s3, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	global_store_b64 v6, v[0:1], s[0:1] offset:40
	;;#ASMSTART
	s_and_not1_b32 s2, s4, s5
	s_cselect_b32 s3, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	global_store_b64 v6, v[0:1], s[0:1] offset:48
	;;#ASMSTART
	s_or_not1_b32 s2, s4, s5
	s_cselect_b32 s3, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	global_store_b64 v6, v[0:1], s[0:1] offset:56
	;;#ASMSTART
	s_nand_b32 s2, s4, s5
	s_cselect_b32 s3, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	global_store_b64 v6, v[0:1], s[0:1] offset:64
	;;#ASMSTART
	s_nor_b32 s2, s4, s5
	s_cselect_b32 s3, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	global_store_b64 v6, v[0:1], s[0:1] offset:72
	;;#ASMSTART
	s_xnor_b32 s2, s4, s5
	s_cselect_b32 s3, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	global_store_b64 v6, v[0:1], s[0:1] offset:80
	;;#ASMSTART
	s_cmp_lt_i32 s4, s5
	s_cselect_b32 s2, 1, 0
	s_cmp_lt_i32 s4, s4
	s_cselect_b32 s3, 1, 0
	s_cmp_lt_i32 s5, s4
	s_cselect_b32 s12, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	v_mov_b32_e32 v2, s12
	global_store_b96 v6, v[0:2], s[0:1] offset:88
	;;#ASMSTART
	s_cmp_eq_i32 s4, s5
	s_cselect_b32 s2, 1, 0
	s_cmp_eq_i32 s4, s4
	s_cselect_b32 s3, 1, 0
	s_cmp_eq_i32 s5, s4
	s_cselect_b32 s12, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	v_mov_b32_e32 v2, s12
	global_store_b96 v6, v[0:2], s[0:1] offset:100
	;;#ASMSTART
	s_cmp_le_i32 s4, s5
	s_cselect_b32 s2, 1, 0
	s_cmp_le_i32 s4, s4
	s_cselect_b32 s3, 1, 0
	s_cmp_le_i32 s5, s4
	s_cselect_b32 s12, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	v_mov_b32_e32 v2, s12
	global_store_b96 v6, v[0:2], s[0:1] offset:112
	;;#ASMSTART
	s_cmp_gt_i32 s4, s5
	s_cselect_b32 s2, 1, 0
	s_cmp_gt_i32 s4, s4
	s_cselect_b32 s3, 1, 0
	s_cmp_gt_i32 s5, s4
	s_cselect_b32 s12, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	v_mov_b32_e32 v2, s12
	global_store_b96 v6, v[0:2], s[0:1] offset:124
	;;#ASMSTART
	s_cmp_lg_i32 s4, s5
	s_cselect_b32 s2, 1, 0
	s_cmp_lg_i32 s4, s4
	s_cselect_b32 s3, 1, 0
	s_cmp_lg_i32 s5, s4
	s_cselect_b32 s12, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	v_mov_b32_e32 v2, s12
	global_store_b96 v6, v[0:2], s[0:1] offset:136
	;;#ASMSTART
	s_cmp_ge_i32 s4, s5
	s_cselect_b32 s2, 1, 0
	s_cmp_ge_i32 s4, s4
	s_cselect_b32 s3, 1, 0
	s_cmp_ge_i32 s5, s4
	s_cselect_b32 s12, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	v_mov_b32_e32 v2, s12
	global_store_b96 v6, v[0:2], s[0:1] offset:148
	;;#ASMSTART
	s_cmp_lt_u32 s4, s5
	s_cselect_b32 s2, 1, 0
	s_cmp_lt_u32 s4, s4
	s_cselect_b32 s3, 1, 0
	s_cmp_lt_u32 s5, s4
	s_cselect_b32 s12, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	v_mov_b32_e32 v2, s12
	global_store_b96 v6, v[0:2], s[0:1] offset:160
	;;#ASMSTART
	s_cmp_eq_u32 s4, s5
	s_cselect_b32 s2, 1, 0
	s_cmp_eq_u32 s4, s4
	s_cselect_b32 s3, 1, 0
	s_cmp_eq_u32 s5, s4
	s_cselect_b32 s12, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	v_mov_b32_e32 v2, s12
	global_store_b96 v6, v[0:2], s[0:1] offset:172
	;;#ASMSTART
	s_cmp_le_u32 s4, s5
	s_cselect_b32 s2, 1, 0
	s_cmp_le_u32 s4, s4
	s_cselect_b32 s3, 1, 0
	s_cmp_le_u32 s5, s4
	s_cselect_b32 s12, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	v_mov_b32_e32 v2, s12
	global_store_b96 v6, v[0:2], s[0:1] offset:184
	;;#ASMSTART
	s_cmp_gt_u32 s4, s5
	s_cselect_b32 s2, 1, 0
	s_cmp_gt_u32 s4, s4
	s_cselect_b32 s3, 1, 0
	s_cmp_gt_u32 s5, s4
	s_cselect_b32 s12, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	v_mov_b32_e32 v2, s12
	global_store_b96 v6, v[0:2], s[0:1] offset:196
	;;#ASMSTART
	s_cmp_lg_u32 s4, s5
	s_cselect_b32 s2, 1, 0
	s_cmp_lg_u32 s4, s4
	s_cselect_b32 s3, 1, 0
	s_cmp_lg_u32 s5, s4
	s_cselect_b32 s12, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	v_mov_b32_e32 v2, s12
	global_store_b96 v6, v[0:2], s[0:1] offset:208
	;;#ASMSTART
	s_cmp_ge_u32 s4, s5
	s_cselect_b32 s2, 1, 0
	s_cmp_ge_u32 s4, s4
	s_cselect_b32 s3, 1, 0
	s_cmp_ge_u32 s5, s4
	s_cselect_b32 s12, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	v_mov_b32_e32 v2, s12
	global_store_b96 v6, v[0:2], s[0:1] offset:220
	;;#ASMSTART
	s_bitcmp0_b32 s4, s6
	s_cselect_b32 s2, 1, 0
	s_bitcmp0_b32 s4, s7
	s_cselect_b32 s3, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	global_store_b64 v6, v[0:1], s[0:1] offset:232
	;;#ASMSTART
	s_bitcmp1_b32 s4, s6
	s_cselect_b32 s2, 1, 0
	s_bitcmp1_b32 s4, s7
	s_cselect_b32 s3, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	global_store_b64 v6, v[0:1], s[0:1] offset:240
	;;#ASMSTART
	s_xor_b64 s[2:3], s[8:9], s[10:11]
	s_cselect_b32 s12, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	v_mov_b32_e32 v2, s12
	global_store_b96 v6, v[0:2], s[0:1] offset:248
	;;#ASMSTART
	s_or_not1_b64 s[2:3], s[8:9], s[10:11]
	s_cselect_b32 s12, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	v_mov_b32_e32 v2, s12
	global_store_b96 v6, v[0:2], s[0:1] offset:260
	;;#ASMSTART
	s_nand_b64 s[2:3], s[8:9], s[10:11]
	s_cselect_b32 s12, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	v_mov_b32_e32 v2, s12
	global_store_b96 v6, v[0:2], s[0:1] offset:272
	;;#ASMSTART
	s_nor_b64 s[2:3], s[8:9], s[10:11]
	s_cselect_b32 s12, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	v_mov_b32_e32 v2, s12
	global_store_b96 v6, v[0:2], s[0:1] offset:284
	;;#ASMSTART
	s_xnor_b64 s[2:3], s[8:9], s[10:11]
	s_cselect_b32 s12, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	v_mov_b32_e32 v2, s12
	global_store_b96 v6, v[0:2], s[0:1] offset:296
	;;#ASMSTART
	s_lshl_b64 s[2:3], s[8:9], s6
	s_cselect_b32 s12, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	v_mov_b32_e32 v2, s12
	global_store_b96 v6, v[0:2], s[0:1] offset:308
	;;#ASMSTART
	s_lshr_b64 s[2:3], s[8:9], s6
	s_cselect_b32 s12, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	v_mov_b32_e32 v2, s12
	global_store_b96 v6, v[0:2], s[0:1] offset:320
	;;#ASMSTART
	s_ashr_i64 s[2:3], s[8:9], s6
	s_cselect_b32 s12, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	v_mov_b32_e32 v2, s12
	global_store_b96 v6, v[0:2], s[0:1] offset:332
	;;#ASMSTART
	s_cmp_eq_u64 s[8:9], s[10:11]
	s_cselect_b32 s2, 1, 0
	s_cmp_eq_u64 s[8:9], s[8:9]
	s_cselect_b32 s3, 1, 0
	s_cmp_eq_u64 s[10:11], s[8:9]
	s_cselect_b32 s12, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	v_mov_b32_e32 v2, s12
	global_store_b96 v6, v[0:2], s[0:1] offset:344
	;;#ASMSTART
	s_cmp_lg_u64 s[8:9], s[10:11]
	s_cselect_b32 s2, 1, 0
	s_cmp_lg_u64 s[8:9], s[8:9]
	s_cselect_b32 s3, 1, 0
	s_cmp_lg_u64 s[10:11], s[8:9]
	s_cselect_b32 s12, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	v_mov_b32_e32 v2, s12
	global_store_b96 v6, v[0:2], s[0:1] offset:356
	;;#ASMSTART
	s_bitcmp0_b64 s[8:9], s6
	s_cselect_b32 s2, 1, 0
	s_bitcmp0_b64 s[8:9], s7
	s_cselect_b32 s3, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	global_store_b64 v6, v[0:1], s[0:1] offset:368
	;;#ASMSTART
	s_bitcmp1_b64 s[8:9], s6
	s_cselect_b32 s2, 1, 0
	s_bitcmp1_b64 s[8:9], s7
	s_cselect_b32 s3, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	global_store_b64 v6, v[0:1], s[0:1] offset:376
	;;#ASMSTART
	s_mov_b32 s2, 1
	s_mov_b32 vcc_lo, 0
	s_cbranch_vccz .Lbranch_taken_0
	s_mov_b32 s2, 0
.Lbranch_taken_0:
	;;#ASMEND
	v_mov_b32_e32 v0, s2
	global_store_b32 v6, v0, s[0:1] offset:384
	;;#ASMSTART
	s_mov_b32 s2, 1
	s_mov_b32 vcc_lo, -1
	s_cbranch_vccz .Lbranch_taken_1
	s_mov_b32 s2, 0
.Lbranch_taken_1:
	;;#ASMEND
	v_mov_b32_e32 v0, s2
	global_store_b32 v6, v0, s[0:1] offset:388
	;;#ASMSTART
	s_mov_b32 s2, 1
	s_mov_b32 vcc_lo, 0
	s_cbranch_vccnz .Lbranch_taken_2
	s_mov_b32 s2, 0
.Lbranch_taken_2:
	;;#ASMEND
	v_mov_b32_e32 v0, s2
	global_store_b32 v6, v0, s[0:1] offset:392
	;;#ASMSTART
	s_mov_b32 s2, 1
	s_mov_b32 vcc_lo, -1
	s_cbranch_vccnz .Lbranch_taken_3
	s_mov_b32 s2, 0
.Lbranch_taken_3:
	;;#ASMEND
	v_mov_b32_e32 v0, s2
	global_store_b32 v6, v0, s[0:1] offset:396
	;;#ASMSTART
	s_mov_b32 s2, 1
	s_nop 0
	s_cbranch_execz .Lbranch_taken_4
	s_mov_b32 s2, 0
.Lbranch_taken_4:
	;;#ASMEND
	v_mov_b32_e32 v0, s2
	global_store_b32 v6, v0, s[0:1] offset:400
	;;#ASMSTART
	s_mov_b32 s2, 1
	s_nop 0
	s_cbranch_execnz .Lbranch_taken_5
	s_mov_b32 s2, 0
.Lbranch_taken_5:
	;;#ASMEND
	v_mov_b32_e32 v0, s2
	global_store_b32 v6, v0, s[0:1] offset:404
	;;#ASMSTART
	s_mov_b64 s[2:3], 0x7fffffff
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	global_store_b64 v6, v[0:1], s[0:1] offset:408
	;;#ASMSTART
	s_and_b64 s[2:3], s[8:9], 0xffff00
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	global_store_b64 v6, v[0:1], s[0:1] offset:416
	;;#ASMSTART
	s_not_b32 s2, s4
	s_cselect_b32 s3, 1, 0
	s_not_b32 s6, -1
	s_cselect_b32 s7, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	v_dual_mov_b32 v2, s6 :: v_dual_mov_b32 v3, s7
	global_store_b128 v6, v[0:3], s[0:1] offset:424
	;;#ASMSTART
	s_not_b64 s[2:3], s[8:9]
	s_cselect_b32 s10, 1, 0
	s_not_b64 s[6:7], -1
	s_cselect_b32 s11, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	v_dual_mov_b32 v2, s10 :: v_dual_mov_b32 v3, s6
	v_dual_mov_b32 v4, s7 :: v_dual_mov_b32 v5, s11
	s_clause 0x1
	global_store_b96 v6, v[0:2], s[0:1] offset:440
	global_store_b96 v6, v[3:5], s[0:1] offset:452
	;;#ASMSTART
	s_lshl1_add_u32 s2, s4, s5
	s_cselect_b32 s3, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	global_store_b64 v6, v[0:1], s[0:1] offset:464
	;;#ASMSTART
	s_lshl2_add_u32 s2, s4, s5
	s_cselect_b32 s3, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	global_store_b64 v6, v[0:1], s[0:1] offset:472
	;;#ASMSTART
	s_lshl3_add_u32 s2, s4, s5
	s_cselect_b32 s3, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	global_store_b64 v6, v[0:1], s[0:1] offset:480
	;;#ASMSTART
	s_lshl4_add_u32 s2, s4, s5
	s_cselect_b32 s3, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3
	global_store_b64 v6, v[0:1], s[0:1] offset:488
	;;#ASMSTART
	s_mov_b32 s2, s4
	s_addk_co_i32 s2, 0xffff
	s_cselect_b32 s5, 1, 0
	s_mov_b32 s3, 0x7fffffff
	s_addk_co_i32 s3, 0x1
	s_cselect_b32 s6, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s5
	v_dual_mov_b32 v2, s3 :: v_dual_mov_b32 v3, s6
	global_store_b128 v6, v[0:3], s[0:1] offset:496
	s_endpgm
.Lfunc_end0:
	.size	scalar_alu_ops, .Lfunc_end0-scalar_alu_ops
	.cfi_endproc
	.section	.rodata,"a",@progbits
	.p2align	6, 0x0
	.amdhsa_kernel scalar_alu_ops
		.amdhsa_group_segment_fixed_size 0
		.amdhsa_private_segment_fixed_size 0
		.amdhsa_kernarg_size 40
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
		.amdhsa_next_free_vgpr 7
		.amdhsa_next_free_sgpr 13
		.amdhsa_reserve_vcc 1
		.amdhsa_float_round_mode_32 0
		.amdhsa_float_round_mode_16_64 0
		.amdhsa_float_denorm_mode_32 3
		.amdhsa_float_denorm_mode_16_64 3
		.amdhsa_fp16_overflow 0
		.amdhsa_workgroup_processor_mode 1
		.amdhsa_memory_ordered 1
		.amdhsa_forward_progress 1
		.amdhsa_inst_pref_size ((instprefsize(.Lfunc_end0-scalar_alu_ops)<<4)&4080)>>4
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
	.set .Lscalar_alu_ops.num_vgpr, 7
	.set .Lscalar_alu_ops.num_agpr, 0
	.set .Lscalar_alu_ops.numbered_sgpr, 13
	.set .Lscalar_alu_ops.num_named_barrier, 0
	.set .Lscalar_alu_ops.private_seg_size, 0
	.set .Lscalar_alu_ops.uses_vcc, 1
	.set .Lscalar_alu_ops.uses_flat_scratch, 0
	.set .Lscalar_alu_ops.has_dyn_sized_stack, 0
	.set .Lscalar_alu_ops.has_recursion, 0
	.set .Lscalar_alu_ops.has_indirect_call, 0
	.section	.AMDGPU.csdata,"",@progbits
; Kernel info:
; codeLenInByte = 5044
; TotalNumSgprs: 15
; NumVgprs: 7
; ScratchSize: 0
; MemoryBound: 0
; FloatMode: 240
; IeeeMode: 1
; LDSByteSize: 0 bytes/workgroup (compile time only)
; SGPRBlocks: 0
; VGPRBlocks: 0
; NumSGPRsForWavesPerEU: 15
; NumVGPRsForWavesPerEU: 7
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
	.protected	__clang_ocl_kern_imp_scalar_alu_ops ; -- Begin function __clang_ocl_kern_imp_scalar_alu_ops
	.globl	__clang_ocl_kern_imp_scalar_alu_ops
	.p2align	7
	.type	__clang_ocl_kern_imp_scalar_alu_ops,@function
__clang_ocl_kern_imp_scalar_alu_ops:    ; @__clang_ocl_kern_imp_scalar_alu_ops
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
	.cfi_undefined 1546
	.cfi_undefined 1547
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
	.cfi_undefined 42
	s_wait_loadcnt_dscnt 0x0
	s_wait_expcnt 0x0
	s_wait_samplecnt 0x0
	s_wait_bvhcnt 0x0
	s_wait_kmcnt 0x0
	v_readfirstlane_b32 s2, v2
	v_readfirstlane_b32 s3, v3
	;;#ASMSTART
	s_sub_co_u32 s0, s2, s3
	s_cselect_b32 s1, 1, 0
	;;#ASMEND
	v_and_b32_e32 v10, 0x3ff, v31
	v_readfirstlane_b32 s8, v4
	v_readfirstlane_b32 s9, v5
	v_readfirstlane_b32 s5, v9
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_1)
	v_lshlrev_b32_e32 v10, 9, v10
	v_add_co_u32 v10, vcc_lo, v0, v10
	s_wait_alu depctr_va_vcc(0)
	v_add_co_ci_u32_e64 v11, null, 0, v1, vcc_lo
	v_dual_mov_b32 v0, s0 :: v_dual_mov_b32 v1, s1
	global_store_b64 v[10:11], v[0:1], off
	;;#ASMSTART
	s_cmp_eq_u32 s2, s2
	s_sub_co_ci_u32 s0, s2, s3
	s_cselect_b32 s1, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s0 :: v_dual_mov_b32 v1, s1
	global_store_b64 v[10:11], v[0:1], off offset:8
	;;#ASMSTART
	s_min_i32 s0, s2, s3
	s_cselect_b32 s1, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s0 :: v_dual_mov_b32 v1, s1
	global_store_b64 v[10:11], v[0:1], off offset:16
	;;#ASMSTART
	s_min_u32 s0, s2, s3
	s_cselect_b32 s1, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s0 :: v_dual_mov_b32 v1, s1
	global_store_b64 v[10:11], v[0:1], off offset:24
	;;#ASMSTART
	s_max_u32 s0, s2, s3
	s_cselect_b32 s1, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s0 :: v_dual_mov_b32 v1, s1
	global_store_b64 v[10:11], v[0:1], off offset:32
	;;#ASMSTART
	s_or_b32 s0, s2, s3
	s_cselect_b32 s1, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s0 :: v_dual_mov_b32 v1, s1
	global_store_b64 v[10:11], v[0:1], off offset:40
	;;#ASMSTART
	s_and_not1_b32 s0, s2, s3
	s_cselect_b32 s1, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s0 :: v_dual_mov_b32 v1, s1
	global_store_b64 v[10:11], v[0:1], off offset:48
	;;#ASMSTART
	s_or_not1_b32 s0, s2, s3
	s_cselect_b32 s1, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s0 :: v_dual_mov_b32 v1, s1
	global_store_b64 v[10:11], v[0:1], off offset:56
	;;#ASMSTART
	s_nand_b32 s0, s2, s3
	s_cselect_b32 s1, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s0 :: v_dual_mov_b32 v1, s1
	global_store_b64 v[10:11], v[0:1], off offset:64
	;;#ASMSTART
	s_nor_b32 s0, s2, s3
	s_cselect_b32 s1, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s0 :: v_dual_mov_b32 v1, s1
	global_store_b64 v[10:11], v[0:1], off offset:72
	;;#ASMSTART
	s_xnor_b32 s0, s2, s3
	s_cselect_b32 s1, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s0 :: v_dual_mov_b32 v1, s1
	global_store_b64 v[10:11], v[0:1], off offset:80
	;;#ASMSTART
	s_cmp_lt_i32 s2, s3
	s_cselect_b32 s0, 1, 0
	s_cmp_lt_i32 s2, s2
	s_cselect_b32 s1, 1, 0
	s_cmp_lt_i32 s3, s2
	s_cselect_b32 s4, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s0 :: v_dual_mov_b32 v1, s1
	v_mov_b32_e32 v2, s4
	global_store_b96 v[10:11], v[0:2], off offset:88
	;;#ASMSTART
	s_cmp_eq_i32 s2, s3
	s_cselect_b32 s0, 1, 0
	s_cmp_eq_i32 s2, s2
	s_cselect_b32 s1, 1, 0
	s_cmp_eq_i32 s3, s2
	s_cselect_b32 s4, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s0 :: v_dual_mov_b32 v1, s1
	v_mov_b32_e32 v2, s4
	global_store_b96 v[10:11], v[0:2], off offset:100
	;;#ASMSTART
	s_cmp_le_i32 s2, s3
	s_cselect_b32 s0, 1, 0
	s_cmp_le_i32 s2, s2
	s_cselect_b32 s1, 1, 0
	s_cmp_le_i32 s3, s2
	s_cselect_b32 s4, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s0 :: v_dual_mov_b32 v1, s1
	v_mov_b32_e32 v2, s4
	global_store_b96 v[10:11], v[0:2], off offset:112
	;;#ASMSTART
	s_cmp_gt_i32 s2, s3
	s_cselect_b32 s0, 1, 0
	s_cmp_gt_i32 s2, s2
	s_cselect_b32 s1, 1, 0
	s_cmp_gt_i32 s3, s2
	s_cselect_b32 s4, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s0 :: v_dual_mov_b32 v1, s1
	v_mov_b32_e32 v2, s4
	global_store_b96 v[10:11], v[0:2], off offset:124
	;;#ASMSTART
	s_cmp_lg_i32 s2, s3
	s_cselect_b32 s0, 1, 0
	s_cmp_lg_i32 s2, s2
	s_cselect_b32 s1, 1, 0
	s_cmp_lg_i32 s3, s2
	s_cselect_b32 s4, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s0 :: v_dual_mov_b32 v1, s1
	v_mov_b32_e32 v2, s4
	global_store_b96 v[10:11], v[0:2], off offset:136
	;;#ASMSTART
	s_cmp_ge_i32 s2, s3
	s_cselect_b32 s0, 1, 0
	s_cmp_ge_i32 s2, s2
	s_cselect_b32 s1, 1, 0
	s_cmp_ge_i32 s3, s2
	s_cselect_b32 s4, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s0 :: v_dual_mov_b32 v1, s1
	v_mov_b32_e32 v2, s4
	global_store_b96 v[10:11], v[0:2], off offset:148
	;;#ASMSTART
	s_cmp_lt_u32 s2, s3
	s_cselect_b32 s0, 1, 0
	s_cmp_lt_u32 s2, s2
	s_cselect_b32 s1, 1, 0
	s_cmp_lt_u32 s3, s2
	s_cselect_b32 s4, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s0 :: v_dual_mov_b32 v1, s1
	v_mov_b32_e32 v2, s4
	global_store_b96 v[10:11], v[0:2], off offset:160
	;;#ASMSTART
	s_cmp_eq_u32 s2, s3
	s_cselect_b32 s0, 1, 0
	s_cmp_eq_u32 s2, s2
	s_cselect_b32 s1, 1, 0
	s_cmp_eq_u32 s3, s2
	s_cselect_b32 s4, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s0 :: v_dual_mov_b32 v1, s1
	v_mov_b32_e32 v2, s4
	global_store_b96 v[10:11], v[0:2], off offset:172
	;;#ASMSTART
	s_cmp_le_u32 s2, s3
	s_cselect_b32 s0, 1, 0
	s_cmp_le_u32 s2, s2
	s_cselect_b32 s1, 1, 0
	s_cmp_le_u32 s3, s2
	s_cselect_b32 s4, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s0 :: v_dual_mov_b32 v1, s1
	v_mov_b32_e32 v2, s4
	global_store_b96 v[10:11], v[0:2], off offset:184
	;;#ASMSTART
	s_cmp_gt_u32 s2, s3
	s_cselect_b32 s0, 1, 0
	s_cmp_gt_u32 s2, s2
	s_cselect_b32 s1, 1, 0
	s_cmp_gt_u32 s3, s2
	s_cselect_b32 s4, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s0 :: v_dual_mov_b32 v1, s1
	v_mov_b32_e32 v2, s4
	global_store_b96 v[10:11], v[0:2], off offset:196
	;;#ASMSTART
	s_cmp_lg_u32 s2, s3
	s_cselect_b32 s0, 1, 0
	s_cmp_lg_u32 s2, s2
	s_cselect_b32 s1, 1, 0
	s_cmp_lg_u32 s3, s2
	s_cselect_b32 s4, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s0 :: v_dual_mov_b32 v1, s1
	v_mov_b32_e32 v2, s4
	global_store_b96 v[10:11], v[0:2], off offset:208
	;;#ASMSTART
	s_cmp_ge_u32 s2, s3
	s_cselect_b32 s0, 1, 0
	s_cmp_ge_u32 s2, s2
	s_cselect_b32 s1, 1, 0
	s_cmp_ge_u32 s3, s2
	s_cselect_b32 s4, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s0 :: v_dual_mov_b32 v1, s1
	v_mov_b32_e32 v2, s4
	global_store_b96 v[10:11], v[0:2], off offset:220
	;;#ASMSTART
	s_bitcmp0_b32 s2, s8
	s_cselect_b32 s0, 1, 0
	s_bitcmp0_b32 s2, s9
	s_cselect_b32 s1, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s0 :: v_dual_mov_b32 v1, s1
	v_readfirstlane_b32 s1, v7
	v_readfirstlane_b32 s0, v6
	global_store_b64 v[10:11], v[0:1], off offset:232
	;;#ASMSTART
	s_bitcmp1_b32 s2, s8
	s_cselect_b32 s4, 1, 0
	s_bitcmp1_b32 s2, s9
	s_cselect_b32 s6, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s4 :: v_dual_mov_b32 v1, s6
	v_readfirstlane_b32 s4, v8
	global_store_b64 v[10:11], v[0:1], off offset:240
	;;#ASMSTART
	s_xor_b64 s[6:7], s[0:1], s[4:5]
	s_cselect_b32 s10, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s6 :: v_dual_mov_b32 v1, s7
	v_mov_b32_e32 v2, s10
	global_store_b96 v[10:11], v[0:2], off offset:248
	;;#ASMSTART
	s_or_not1_b64 s[6:7], s[0:1], s[4:5]
	s_cselect_b32 s10, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s6 :: v_dual_mov_b32 v1, s7
	v_mov_b32_e32 v2, s10
	global_store_b96 v[10:11], v[0:2], off offset:260
	;;#ASMSTART
	s_nand_b64 s[6:7], s[0:1], s[4:5]
	s_cselect_b32 s10, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s6 :: v_dual_mov_b32 v1, s7
	v_mov_b32_e32 v2, s10
	global_store_b96 v[10:11], v[0:2], off offset:272
	;;#ASMSTART
	s_nor_b64 s[6:7], s[0:1], s[4:5]
	s_cselect_b32 s10, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s6 :: v_dual_mov_b32 v1, s7
	v_mov_b32_e32 v2, s10
	global_store_b96 v[10:11], v[0:2], off offset:284
	;;#ASMSTART
	s_xnor_b64 s[6:7], s[0:1], s[4:5]
	s_cselect_b32 s10, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s6 :: v_dual_mov_b32 v1, s7
	v_mov_b32_e32 v2, s10
	global_store_b96 v[10:11], v[0:2], off offset:296
	;;#ASMSTART
	s_lshl_b64 s[6:7], s[0:1], s8
	s_cselect_b32 s10, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s6 :: v_dual_mov_b32 v1, s7
	v_mov_b32_e32 v2, s10
	global_store_b96 v[10:11], v[0:2], off offset:308
	;;#ASMSTART
	s_lshr_b64 s[6:7], s[0:1], s8
	s_cselect_b32 s10, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s6 :: v_dual_mov_b32 v1, s7
	v_mov_b32_e32 v2, s10
	global_store_b96 v[10:11], v[0:2], off offset:320
	;;#ASMSTART
	s_ashr_i64 s[6:7], s[0:1], s8
	s_cselect_b32 s10, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s6 :: v_dual_mov_b32 v1, s7
	v_mov_b32_e32 v2, s10
	global_store_b96 v[10:11], v[0:2], off offset:332
	;;#ASMSTART
	s_cmp_eq_u64 s[0:1], s[4:5]
	s_cselect_b32 s6, 1, 0
	s_cmp_eq_u64 s[0:1], s[0:1]
	s_cselect_b32 s7, 1, 0
	s_cmp_eq_u64 s[4:5], s[0:1]
	s_cselect_b32 s10, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s6 :: v_dual_mov_b32 v1, s7
	v_mov_b32_e32 v2, s10
	global_store_b96 v[10:11], v[0:2], off offset:344
	;;#ASMSTART
	s_cmp_lg_u64 s[0:1], s[4:5]
	s_cselect_b32 s6, 1, 0
	s_cmp_lg_u64 s[0:1], s[0:1]
	s_cselect_b32 s7, 1, 0
	s_cmp_lg_u64 s[4:5], s[0:1]
	s_cselect_b32 s10, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s6 :: v_dual_mov_b32 v1, s7
	v_mov_b32_e32 v2, s10
	global_store_b96 v[10:11], v[0:2], off offset:356
	;;#ASMSTART
	s_bitcmp0_b64 s[0:1], s8
	s_cselect_b32 s4, 1, 0
	s_bitcmp0_b64 s[0:1], s9
	s_cselect_b32 s5, 1, 0
	;;#ASMEND
	s_wait_alu depctr_va_sdst(0)
	v_dual_mov_b32 v0, s4 :: v_dual_mov_b32 v1, s5
	global_store_b64 v[10:11], v[0:1], off offset:368
	;;#ASMSTART
	s_bitcmp1_b64 s[0:1], s8
	s_cselect_b32 s4, 1, 0
	s_bitcmp1_b64 s[0:1], s9
	s_cselect_b32 s5, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s4 :: v_dual_mov_b32 v1, s5
	global_store_b64 v[10:11], v[0:1], off offset:376
	;;#ASMSTART
	s_mov_b32 s4, 1
	s_mov_b32 vcc_lo, 0
	s_cbranch_vccz .Lbranch_taken_6
	s_mov_b32 s4, 0
.Lbranch_taken_6:
	;;#ASMEND
	v_mov_b32_e32 v0, s4
	global_store_b32 v[10:11], v0, off offset:384
	;;#ASMSTART
	s_mov_b32 s4, 1
	s_mov_b32 vcc_lo, -1
	s_cbranch_vccz .Lbranch_taken_7
	s_mov_b32 s4, 0
.Lbranch_taken_7:
	;;#ASMEND
	v_mov_b32_e32 v0, s4
	global_store_b32 v[10:11], v0, off offset:388
	;;#ASMSTART
	s_mov_b32 s4, 1
	s_mov_b32 vcc_lo, 0
	s_cbranch_vccnz .Lbranch_taken_8
	s_mov_b32 s4, 0
.Lbranch_taken_8:
	;;#ASMEND
	v_mov_b32_e32 v0, s4
	global_store_b32 v[10:11], v0, off offset:392
	;;#ASMSTART
	s_mov_b32 s4, 1
	s_mov_b32 vcc_lo, -1
	s_cbranch_vccnz .Lbranch_taken_9
	s_mov_b32 s4, 0
.Lbranch_taken_9:
	;;#ASMEND
	v_mov_b32_e32 v0, s4
	global_store_b32 v[10:11], v0, off offset:396
	;;#ASMSTART
	s_mov_b32 s4, 1
	s_nop 0
	s_cbranch_execz .Lbranch_taken_10
	s_mov_b32 s4, 0
.Lbranch_taken_10:
	;;#ASMEND
	v_mov_b32_e32 v0, s4
	global_store_b32 v[10:11], v0, off offset:400
	;;#ASMSTART
	s_mov_b32 s4, 1
	s_nop 0
	s_cbranch_execnz .Lbranch_taken_11
	s_mov_b32 s4, 0
.Lbranch_taken_11:
	;;#ASMEND
	v_mov_b32_e32 v0, s4
	global_store_b32 v[10:11], v0, off offset:404
	;;#ASMSTART
	s_mov_b64 s[4:5], 0x7fffffff
	;;#ASMEND
	v_dual_mov_b32 v0, s4 :: v_dual_mov_b32 v1, s5
	global_store_b64 v[10:11], v[0:1], off offset:408
	;;#ASMSTART
	s_and_b64 s[4:5], s[0:1], 0xffff00
	;;#ASMEND
	v_dual_mov_b32 v0, s4 :: v_dual_mov_b32 v1, s5
	global_store_b64 v[10:11], v[0:1], off offset:416
	;;#ASMSTART
	s_not_b32 s4, s2
	s_cselect_b32 s5, 1, 0
	s_not_b32 s6, -1
	s_cselect_b32 s7, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s4 :: v_dual_mov_b32 v1, s5
	v_dual_mov_b32 v2, s6 :: v_dual_mov_b32 v3, s7
	global_store_b128 v[10:11], v[0:3], off offset:424
	;;#ASMSTART
	s_not_b64 s[4:5], s[0:1]
	s_cselect_b32 s8, 1, 0
	s_not_b64 s[6:7], -1
	s_cselect_b32 s9, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s4 :: v_dual_mov_b32 v1, s5
	v_dual_mov_b32 v2, s8 :: v_dual_mov_b32 v3, s6
	v_dual_mov_b32 v4, s7 :: v_dual_mov_b32 v5, s9
	s_clause 0x1
	global_store_b96 v[10:11], v[0:2], off offset:440
	global_store_b96 v[10:11], v[3:5], off offset:452
	;;#ASMSTART
	s_lshl1_add_u32 s0, s2, s3
	s_cselect_b32 s1, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s0 :: v_dual_mov_b32 v1, s1
	global_store_b64 v[10:11], v[0:1], off offset:464
	;;#ASMSTART
	s_lshl2_add_u32 s0, s2, s3
	s_cselect_b32 s1, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s0 :: v_dual_mov_b32 v1, s1
	global_store_b64 v[10:11], v[0:1], off offset:472
	;;#ASMSTART
	s_lshl3_add_u32 s0, s2, s3
	s_cselect_b32 s1, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s0 :: v_dual_mov_b32 v1, s1
	global_store_b64 v[10:11], v[0:1], off offset:480
	;;#ASMSTART
	s_lshl4_add_u32 s0, s2, s3
	s_cselect_b32 s1, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s0 :: v_dual_mov_b32 v1, s1
	global_store_b64 v[10:11], v[0:1], off offset:488
	;;#ASMSTART
	s_mov_b32 s0, s2
	s_addk_co_i32 s0, 0xffff
	s_cselect_b32 s3, 1, 0
	s_mov_b32 s1, 0x7fffffff
	s_addk_co_i32 s1, 0x1
	s_cselect_b32 s4, 1, 0
	;;#ASMEND
	v_dual_mov_b32 v0, s0 :: v_dual_mov_b32 v1, s3
	v_dual_mov_b32 v2, s1 :: v_dual_mov_b32 v3, s4
	global_store_b128 v[10:11], v[0:3], off offset:496
	s_setpc_b64 s[30:31]
.Lfunc_end1:
	.size	__clang_ocl_kern_imp_scalar_alu_ops, .Lfunc_end1-__clang_ocl_kern_imp_scalar_alu_ops
	.cfi_endproc
                                        ; -- End function
	.set .L__clang_ocl_kern_imp_scalar_alu_ops.num_vgpr, 32
	.set .L__clang_ocl_kern_imp_scalar_alu_ops.num_agpr, 0
	.set .L__clang_ocl_kern_imp_scalar_alu_ops.numbered_sgpr, 32
	.set .L__clang_ocl_kern_imp_scalar_alu_ops.num_named_barrier, 0
	.set .L__clang_ocl_kern_imp_scalar_alu_ops.private_seg_size, 0
	.set .L__clang_ocl_kern_imp_scalar_alu_ops.uses_vcc, 1
	.set .L__clang_ocl_kern_imp_scalar_alu_ops.uses_flat_scratch, 0
	.set .L__clang_ocl_kern_imp_scalar_alu_ops.has_dyn_sized_stack, 0
	.set .L__clang_ocl_kern_imp_scalar_alu_ops.has_recursion, 0
	.set .L__clang_ocl_kern_imp_scalar_alu_ops.has_indirect_call, 0
	.section	.AMDGPU.csdata,"",@progbits
; Function info:
; codeLenInByte = 5108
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
      - .offset:         8
        .size:           4
        .type_name:      uint
        .value_kind:     by_value
      - .offset:         12
        .size:           4
        .type_name:      uint
        .value_kind:     by_value
      - .offset:         16
        .size:           4
        .type_name:      uint
        .value_kind:     by_value
      - .offset:         20
        .size:           4
        .type_name:      uint
        .value_kind:     by_value
      - .offset:         24
        .size:           8
        .type_name:      ulong
        .value_kind:     by_value
      - .offset:         32
        .size:           8
        .type_name:      ulong
        .value_kind:     by_value
    .gfx1250_revision: B0
    .group_segment_fixed_size: 0
    .kernarg_segment_align: 8
    .kernarg_segment_size: 40
    .language:       OpenCL C
    .language_version:
      - 1
      - 2
    .max_flat_workgroup_size: 256
    .name:           scalar_alu_ops
    .private_segment_fixed_size: 0
    .sgpr_count:     15
    .sgpr_spill_count: 0
    .symbol:         scalar_alu_ops.kd
    .uniform_work_group_size: 1
    .uses_dynamic_stack: false
    .vgpr_count:     7
    .vgpr_spill_count: 0
    .wavefront_size: 32
    .workgroup_processor_mode: 1
amdhsa.target:   amdgcn-amd-amdhsa--gfx1201
amdhsa.version:
  - 1
  - 2
...

	.end_amdgpu_metadata
