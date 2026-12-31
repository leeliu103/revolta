	.amdgcn_target "amdgcn-amd-amdhsa--gfx1201"
	.amdhsa_code_object_version 5
	.text
	.globl	pattern_gemm                    ; -- Begin function pattern_gemm
	.p2align	8
	.type	pattern_gemm,@function
pattern_gemm:                           ; @pattern_gemm
.Lfunc_begin0:
	.cfi_sections .debug_frame
	.cfi_startproc
; %bb.0:
	.cfi_escape 0x0f, 0x04, 0x30, 0x36, 0xe9, 0x02 ; CFA is 0 in private_wave aspace
	.cfi_undefined 16
	.file	1 "kernels/gemm_fp16/optimized" "gemm.py"
	.loc	1 68 13 prologue_end            ; gemm.py:68:13
	s_ashr_i32 s2, ttmp9, 31
	s_load_b128 s[4:7], s[0:1], 0x0
	s_lshr_b32 s2, s2, 29
	.loc	1 109 12                        ; gemm.py:109:12
	s_bfe_u32 s13, ttmp8, 0x50019
	.loc	1 68 13                         ; gemm.py:68:13
	s_add_co_i32 s2, ttmp9, s2
	.loc	1 78 12                         ; gemm.py:78:12
	v_and_b32_e32 v1, 24, v0
	.loc	1 69 15                         ; gemm.py:69:15
	s_and_b32 s12, s2, -8
	.loc	1 84 10                         ; gemm.py:84:10
	v_and_b32_e32 v2, 7, v0
	.loc	1 70 26                         ; gemm.py:70:26
	s_sub_co_i32 s2, 9, s12
	.loc	1 71 13                         ; gemm.py:71:13
	s_sub_co_i32 s15, ttmp9, s12
	.loc	1 70 15                         ; gemm.py:70:15
	s_min_i32 s14, s2, 8
	.loc	1 73 13                         ; gemm.py:73:13
	s_abs_i32 s9, s15
	s_abs_i32 s2, s14
	.loc	1 84 10                         ; gemm.py:84:10
	v_lshlrev_b32_e32 v3, 4, v2
	.loc	1 73 13                         ; gemm.py:73:13
	s_cvt_f32_u32 s3, s2
	s_sub_co_i32 s8, 0, s2
	.loc	1 80 10                         ; gemm.py:80:10
	v_and_b32_e32 v4, 16, v0
	.loc	1 78 12                         ; gemm.py:78:12
	v_and_b32_e32 v5, 15, v0
	.loc	1 73 13                         ; gemm.py:73:13
	v_s_rcp_f32 s3, s3
	.loc	1 80 10                         ; gemm.py:80:10
	v_bfe_i32 v0, v0, 4, 1
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_1)
	v_lshrrev_b32_e32 v161, 1, v4
	v_or_b32_e32 v162, 16, v161
	s_delay_alu instid0(TRANS32_DEP_1)
	.loc	1 73 13                         ; gemm.py:73:13
	s_mul_f32 s3, s3, 0x4f7ffffe
	.loc	1 80 10                         ; gemm.py:80:10
	v_or_b32_e32 v163, 32, v161
	v_or_b32_e32 v164, 48, v161
	.loc	1 73 13                         ; gemm.py:73:13
	s_wait_alu depctr_sa_sdst(0)
	s_cvt_u32_f32 s3, s3
	s_wait_alu depctr_sa_sdst(0)
	s_delay_alu instid0(SALU_CYCLE_2) | instskip(NEXT) | instid1(SALU_CYCLE_1)
	s_mul_i32 s8, s8, s3
	s_mul_hi_u32 s8, s3, s8
	s_delay_alu instid0(SALU_CYCLE_1)
	s_add_co_i32 s3, s3, s8
	s_xor_b32 s8, s15, s14
	s_wait_alu depctr_sa_sdst(0)
	s_mul_hi_u32 s3, s9, s3
	s_ashr_i32 s8, s8, 31
	s_wait_alu depctr_sa_sdst(0)
	s_mul_i32 s10, s3, s2
	s_delay_alu instid0(SALU_CYCLE_1)
	s_sub_co_i32 s9, s9, s10
	s_add_co_i32 s10, s3, 1
	s_sub_co_i32 s11, s9, s2
	s_cmp_ge_u32 s9, s2
	s_cselect_b32 s3, s10, s3
	s_cselect_b32 s9, s11, s9
	s_wait_alu depctr_sa_sdst(0)
	s_add_co_i32 s10, s3, 1
	s_cmp_ge_u32 s9, s2
	s_cselect_b32 s2, s10, s3
	.loc	1 78 12                         ; gemm.py:78:12
	s_lshl_b32 s3, s13, 5
	.loc	1 73 13                         ; gemm.py:73:13
	s_wait_alu depctr_sa_sdst(0)
	s_xor_b32 s2, s2, s8
	.loc	1 85 10                         ; gemm.py:85:10
	v_and_or_b32 v1, 0xe0, s3, v1
	.loc	1 73 13                         ; gemm.py:73:13
	s_wait_alu depctr_sa_sdst(0)
	s_sub_co_i32 s8, s2, s8
	s_load_b64 s[10:11], s[0:1], 0x10
	.loc	1 88 14                         ; gemm.py:88:14
	s_ashr_i32 s9, s8, 31
	.loc	1 99 14                         ; gemm.py:99:14
	s_mov_b32 s3, 0x31027000
	.loc	1 88 9                          ; gemm.py:88:9
	s_lshl_b64 s[0:1], s[8:9], 17
	.loc	1 89 17                         ; gemm.py:89:17
	v_lshl_or_b32 v160, v1, 7, v3
	.loc	1 88 9                          ; gemm.py:88:9
	s_wait_kmcnt 0x0
	s_add_nc_u64 s[6:7], s[6:7], s[0:1]
	.loc	1 99 14                         ; gemm.py:99:14
	s_mov_b32 s2, 0x7ffffffe
	s_and_b32 s1, s7, 0xffff
	s_mov_b32 s0, s6
	s_clause 0x3
	buffer_load_b128 v[140:143], v160, s[0:3], null offen
	buffer_load_b128 v[132:135], v160, s[0:3], null offen offset:32768
	buffer_load_b128 v[136:139], v160, s[0:3], null offen offset:65536
	buffer_load_b128 v[144:147], v160, s[0:3], null offen offset:98304
	.loc	1 78 12                         ; gemm.py:78:12
	s_lshl_b32 s0, s13, 4
	.loc	1 89 17                         ; gemm.py:89:17
	v_or_b32_e32 v180, 0x18000, v160
	.loc	1 78 12                         ; gemm.py:78:12
	v_and_or_b32 v165, 0x70, s0, v5
	.loc	1 72 23                         ; gemm.py:72:23
	s_mul_i32 s0, s8, s14
	.loc	1 99 14                         ; gemm.py:99:14
	v_or_b32_e32 v181, 0x8000, v160
	.loc	1 72 23                         ; gemm.py:72:23
	s_wait_alu depctr_sa_sdst(0)
	s_sub_co_i32 s0, s15, s0
	.loc	1 99 14                         ; gemm.py:99:14
	v_or_b32_e32 v182, 0x10000, v160
	.loc	1 81 13                         ; gemm.py:81:13
	v_lshlrev_b32_e32 v4, 9, v165
	.loc	1 78 12                         ; gemm.py:78:12
	v_or_b32_e32 v166, 0x80, v165
	.loc	1 72 13                         ; gemm.py:72:13
	s_wait_alu depctr_sa_sdst(0)
	s_add_co_i32 s14, s0, s12
	s_mov_b32 s13, 0
	.loc	1 77 10                         ; gemm.py:77:10
	s_ashr_i32 s15, s14, 31
	.loc	1 81 13                         ; gemm.py:81:13
	v_or_b32_e32 v8, v4, v162
	.loc	1 100 5                         ; gemm.py:100:5
	s_lshl_b64 s[0:1], s[14:15], 18
	s_add_nc_u64 s[16:17], s[6:7], 0x80
	s_wait_alu depctr_sa_sdst(0)
	s_add_nc_u64 s[4:5], s[4:5], s[0:1]
	s_mov_b32 s9, 0
	v_lshlrev_b32_e32 v168, 1, v8
	v_mov_b32_e32 v8, 0
	.loc	1 81 13                         ; gemm.py:81:13
	v_lshlrev_b32_e32 v6, 9, v166
	v_lshlrev_b32_e32 v1, 1, v1
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_4)
	v_dual_mov_b32 v19, v8 :: v_dual_and_b32 v0, 0x810, v0
	v_mov_b32_e32 v15, v8
	v_or_b32_e32 v12, v6, v163
	v_or_b32_e32 v10, v6, v161
	v_mov_b32_e32 v13, v8
	v_or_b32_e32 v7, v4, v161
	v_or_b32_e32 v9, v4, v163
	v_dual_mov_b32 v24, v8 :: v_dual_lshlrev_b32 v173, 1, v12
	v_dual_mov_b32 v12, v8 :: v_dual_lshlrev_b32 v5, 4, v5
	v_mov_b32_e32 v18, v8
	v_or_b32_e32 v4, v4, v164
	v_dual_mov_b32 v22, v8 :: v_dual_lshlrev_b32 v171, 1, v10
	s_delay_alu instid0(VALU_DEP_4)
	v_xor_b32_e32 v0, v0, v5
	v_mov_b32_e32 v10, v8
	v_mov_b32_e32 v16, v8
	v_xor_b32_e32 v1, v1, v3
	v_or_b32_e32 v11, v6, v162
	v_or_b32_e32 v6, v6, v164
	v_dual_mov_b32 v20, v8 :: v_dual_lshlrev_b32 v169, 1, v9
	v_dual_mov_b32 v21, v8 :: v_dual_lshlrev_b32 v170, 1, v4
	v_xor_b32_e32 v3, 0x2040, v0
	v_xor_b32_e32 v4, 0x3060, v0
	v_mov_b32_e32 v9, v8
	v_lshl_or_b32 v1, v2, 11, v1
	v_xor_b32_e32 v2, 0x1020, v0
	v_dual_mov_b32 v14, v8 :: v_dual_lshlrev_b32 v167, 1, v7
	v_dual_mov_b32 v23, v8 :: v_dual_lshlrev_b32 v172, 1, v11
	v_dual_mov_b32 v25, v8 :: v_dual_lshlrev_b32 v174, 1, v6
	v_dual_mov_b32 v26, v8 :: v_dual_add_nc_u32 v175, 0, v1
	v_dual_mov_b32 v27, v8 :: v_dual_add_nc_u32 v176, 0, v0
	v_dual_mov_b32 v28, v8 :: v_dual_add_nc_u32 v177, 0, v2
	v_dual_mov_b32 v29, v8 :: v_dual_add_nc_u32 v178, 0, v3
	v_dual_mov_b32 v30, v8 :: v_dual_add_nc_u32 v179, 0, v4
	v_mov_b32_e32 v11, v8
	v_mov_b32_e32 v17, v8
	v_dual_mov_b32 v31, v8 :: v_dual_mov_b32 v32, v8
	v_dual_mov_b32 v33, v8 :: v_dual_mov_b32 v34, v8
	v_dual_mov_b32 v35, v8 :: v_dual_mov_b32 v36, v8
	v_dual_mov_b32 v37, v8 :: v_dual_mov_b32 v38, v8
	v_dual_mov_b32 v39, v8 :: v_dual_mov_b32 v40, v8
	v_dual_mov_b32 v41, v8 :: v_dual_mov_b32 v42, v8
	v_dual_mov_b32 v43, v8 :: v_dual_mov_b32 v44, v8
	v_dual_mov_b32 v45, v8 :: v_dual_mov_b32 v46, v8
	v_dual_mov_b32 v47, v8 :: v_dual_mov_b32 v48, v8
	v_dual_mov_b32 v49, v8 :: v_dual_mov_b32 v50, v8
	v_dual_mov_b32 v51, v8 :: v_dual_mov_b32 v52, v8
	v_dual_mov_b32 v53, v8 :: v_dual_mov_b32 v54, v8
	v_dual_mov_b32 v55, v8 :: v_dual_mov_b32 v56, v8
	v_dual_mov_b32 v57, v8 :: v_dual_mov_b32 v58, v8
	v_dual_mov_b32 v59, v8 :: v_dual_mov_b32 v60, v8
	v_dual_mov_b32 v61, v8 :: v_dual_mov_b32 v62, v8
	v_dual_mov_b32 v63, v8 :: v_dual_mov_b32 v64, v8
	v_dual_mov_b32 v65, v8 :: v_dual_mov_b32 v66, v8
	v_dual_mov_b32 v67, v8 :: v_dual_mov_b32 v68, v8
	v_dual_mov_b32 v69, v8 :: v_dual_mov_b32 v70, v8
	v_dual_mov_b32 v71, v8 :: v_dual_mov_b32 v72, v8
	v_dual_mov_b32 v73, v8 :: v_dual_mov_b32 v74, v8
	v_dual_mov_b32 v75, v8 :: v_dual_mov_b32 v76, v8
	v_dual_mov_b32 v77, v8 :: v_dual_mov_b32 v78, v8
	v_dual_mov_b32 v79, v8 :: v_dual_mov_b32 v80, v8
	v_dual_mov_b32 v81, v8 :: v_dual_mov_b32 v82, v8
	v_dual_mov_b32 v83, v8 :: v_dual_mov_b32 v84, v8
	v_dual_mov_b32 v85, v8 :: v_dual_mov_b32 v86, v8
	v_dual_mov_b32 v87, v8 :: v_dual_mov_b32 v88, v8
	v_dual_mov_b32 v89, v8 :: v_dual_mov_b32 v90, v8
	v_dual_mov_b32 v91, v8 :: v_dual_mov_b32 v92, v8
	v_dual_mov_b32 v93, v8 :: v_dual_mov_b32 v94, v8
	v_dual_mov_b32 v95, v8 :: v_dual_mov_b32 v96, v8
	v_dual_mov_b32 v97, v8 :: v_dual_mov_b32 v98, v8
	v_dual_mov_b32 v99, v8 :: v_dual_mov_b32 v100, v8
	v_dual_mov_b32 v101, v8 :: v_dual_mov_b32 v102, v8
	v_dual_mov_b32 v103, v8 :: v_dual_mov_b32 v104, v8
	v_dual_mov_b32 v105, v8 :: v_dual_mov_b32 v106, v8
	v_dual_mov_b32 v107, v8 :: v_dual_mov_b32 v108, v8
	v_dual_mov_b32 v109, v8 :: v_dual_mov_b32 v110, v8
	v_dual_mov_b32 v111, v8 :: v_dual_mov_b32 v112, v8
	v_dual_mov_b32 v113, v8 :: v_dual_mov_b32 v114, v8
	v_dual_mov_b32 v115, v8 :: v_dual_mov_b32 v116, v8
	v_dual_mov_b32 v117, v8 :: v_dual_mov_b32 v118, v8
	v_dual_mov_b32 v119, v8 :: v_dual_mov_b32 v120, v8
	v_dual_mov_b32 v121, v8 :: v_dual_mov_b32 v122, v8
	v_dual_mov_b32 v123, v8 :: v_dual_mov_b32 v124, v8
	v_dual_mov_b32 v125, v8 :: v_dual_mov_b32 v126, v8
	v_dual_mov_b32 v127, v8 :: v_dual_mov_b32 v0, v8
	v_dual_mov_b32 v1, v8 :: v_dual_mov_b32 v2, v8
	v_dual_mov_b32 v3, v8 :: v_dual_mov_b32 v4, v8
	v_dual_mov_b32 v5, v8 :: v_dual_mov_b32 v6, v8
	v_mov_b32_e32 v7, v8
.LBB0_1:                                ; =>This Inner Loop Header: Depth=1
.Ltmp0:
.Ltmp1:
.Ltmp2:
.Ltmp3:
.Ltmp4:
.Ltmp5:
.Ltmp6:
.Ltmp7:
.Ltmp8:
.Ltmp9:
.Ltmp10:
.Ltmp11:
.Ltmp12:
.Ltmp13:
.Ltmp14:
.Ltmp15:
.Ltmp16:
.Ltmp17:
.Ltmp18:
.Ltmp19:
.Ltmp20:
.Ltmp21:
.Ltmp22:
	s_and_b32 s1, s5, 0xffff
	s_mov_b32 s0, s4
	s_clause 0x7
	buffer_load_b128 v[128:131], v167, s[0:3], null offen
	buffer_load_b128 v[148:151], v168, s[0:3], null offen
	buffer_load_b128 v[152:155], v169, s[0:3], null offen
	buffer_load_b128 v[156:159], v170, s[0:3], null offen
	buffer_load_b128 v[184:187], v171, s[0:3], null offen
	buffer_load_b128 v[188:191], v172, s[0:3], null offen
	buffer_load_b128 v[192:195], v173, s[0:3], null offen
	buffer_load_b128 v[196:199], v174, s[0:3], null offen
	s_wait_loadcnt 0x9
	ds_store_b128 v175, v[140:143]
	ds_store_b128 v175, v[132:135] offset:512
	ds_store_b128 v175, v[136:139] offset:1024
	s_wait_loadcnt 0x8
	ds_store_b128 v175, v[144:147] offset:1536
	s_wait_dscnt 0x0
	s_barrier_signal -1
	s_barrier_wait -1
	s_and_b32 s1, s17, 0xffff
	s_mov_b32 s0, s16
	s_clause 0x3
	buffer_load_b128 v[222:225], v160, s[0:3], null offen
	buffer_load_b128 v[226:229], v181, s[0:3], null offen
	buffer_load_b128 v[230:233], v182, s[0:3], null offen
	buffer_load_b128 v[234:237], v180, s[0:3], null offen
	ds_load_b128 v[134:137], v176
	ds_load_b128 v[138:141], v177
	ds_load_b128 v[142:145], v178
	ds_load_b128 v[202:205], v179
	ds_load_b128 v[206:209], v176 offset:256
	ds_load_b128 v[210:213], v177 offset:256
	ds_load_b128 v[214:217], v178 offset:256
	ds_load_b128 v[218:221], v179 offset:256
	s_wait_loadcnt 0xb
	s_wait_dscnt 0x7
	v_wmma_f32_16x16x16_f16 v[8:15], v[134:137], v[128:131], v[8:15]
	s_wait_loadcnt 0xa
	s_wait_dscnt 0x6
	v_wmma_f32_16x16x16_f16 v[8:15], v[138:141], v[148:151], v[8:15]
	s_wait_loadcnt 0x9
	s_wait_dscnt 0x5
	v_wmma_f32_16x16x16_f16 v[8:15], v[142:145], v[152:155], v[8:15]
	s_wait_loadcnt 0x8
	s_wait_dscnt 0x4
	v_wmma_f32_16x16x16_f16 v[8:15], v[202:205], v[156:159], v[8:15]
	s_wait_loadcnt 0x7
	v_wmma_f32_16x16x16_f16 v[72:79], v[134:137], v[184:187], v[72:79]
	s_wait_loadcnt 0x6
	v_wmma_f32_16x16x16_f16 v[72:79], v[138:141], v[188:191], v[72:79]
	s_wait_loadcnt 0x5
	v_wmma_f32_16x16x16_f16 v[72:79], v[142:145], v[192:195], v[72:79]
	s_wait_loadcnt 0x4
	v_wmma_f32_16x16x16_f16 v[72:79], v[202:205], v[196:199], v[72:79]
	s_wait_dscnt 0x3
	v_wmma_f32_16x16x16_f16 v[16:23], v[206:209], v[128:131], v[16:23]
	s_wait_dscnt 0x2
	v_wmma_f32_16x16x16_f16 v[16:23], v[210:213], v[148:151], v[16:23]
	s_wait_dscnt 0x1
	v_wmma_f32_16x16x16_f16 v[16:23], v[214:217], v[152:155], v[16:23]
	s_wait_dscnt 0x0
	v_wmma_f32_16x16x16_f16 v[16:23], v[218:221], v[156:159], v[16:23]
	v_wmma_f32_16x16x16_f16 v[80:87], v[206:209], v[184:187], v[80:87]
	v_wmma_f32_16x16x16_f16 v[80:87], v[210:213], v[188:191], v[80:87]
	v_wmma_f32_16x16x16_f16 v[80:87], v[214:217], v[192:195], v[80:87]
	v_wmma_f32_16x16x16_f16 v[80:87], v[218:221], v[196:199], v[80:87]
	ds_load_b128 v[134:137], v176 offset:512
	ds_load_b128 v[138:141], v177 offset:512
	ds_load_b128 v[142:145], v178 offset:512
	ds_load_b128 v[202:205], v179 offset:512
	ds_load_b128 v[206:209], v176 offset:768
	ds_load_b128 v[210:213], v177 offset:768
	ds_load_b128 v[214:217], v178 offset:768
	ds_load_b128 v[218:221], v179 offset:768
	s_wait_dscnt 0x7
	v_wmma_f32_16x16x16_f16 v[24:31], v[134:137], v[128:131], v[24:31]
	s_wait_dscnt 0x6
	v_wmma_f32_16x16x16_f16 v[24:31], v[138:141], v[148:151], v[24:31]
	s_wait_dscnt 0x5
	v_wmma_f32_16x16x16_f16 v[24:31], v[142:145], v[152:155], v[24:31]
	s_wait_dscnt 0x4
	v_wmma_f32_16x16x16_f16 v[24:31], v[202:205], v[156:159], v[24:31]
	v_wmma_f32_16x16x16_f16 v[88:95], v[134:137], v[184:187], v[88:95]
	v_wmma_f32_16x16x16_f16 v[88:95], v[138:141], v[188:191], v[88:95]
	v_wmma_f32_16x16x16_f16 v[88:95], v[142:145], v[192:195], v[88:95]
	v_wmma_f32_16x16x16_f16 v[88:95], v[202:205], v[196:199], v[88:95]
	s_wait_dscnt 0x3
	v_wmma_f32_16x16x16_f16 v[32:39], v[206:209], v[128:131], v[32:39]
	s_wait_dscnt 0x2
	v_wmma_f32_16x16x16_f16 v[32:39], v[210:213], v[148:151], v[32:39]
	s_wait_dscnt 0x1
	v_wmma_f32_16x16x16_f16 v[32:39], v[214:217], v[152:155], v[32:39]
	s_wait_dscnt 0x0
	v_wmma_f32_16x16x16_f16 v[32:39], v[218:221], v[156:159], v[32:39]
	v_wmma_f32_16x16x16_f16 v[96:103], v[206:209], v[184:187], v[96:103]
	v_wmma_f32_16x16x16_f16 v[96:103], v[210:213], v[188:191], v[96:103]
	v_wmma_f32_16x16x16_f16 v[96:103], v[214:217], v[192:195], v[96:103]
	v_wmma_f32_16x16x16_f16 v[96:103], v[218:221], v[196:199], v[96:103]
	ds_load_b128 v[134:137], v176 offset:1024
	ds_load_b128 v[138:141], v177 offset:1024
	ds_load_b128 v[142:145], v178 offset:1024
	ds_load_b128 v[202:205], v179 offset:1024
	ds_load_b128 v[206:209], v176 offset:1280
	ds_load_b128 v[210:213], v177 offset:1280
	ds_load_b128 v[214:217], v178 offset:1280
	ds_load_b128 v[218:221], v179 offset:1280
	s_wait_dscnt 0x7
	v_wmma_f32_16x16x16_f16 v[40:47], v[134:137], v[128:131], v[40:47]
	s_wait_dscnt 0x6
	v_wmma_f32_16x16x16_f16 v[40:47], v[138:141], v[148:151], v[40:47]
	s_wait_dscnt 0x5
	v_wmma_f32_16x16x16_f16 v[40:47], v[142:145], v[152:155], v[40:47]
	s_wait_dscnt 0x4
	v_wmma_f32_16x16x16_f16 v[40:47], v[202:205], v[156:159], v[40:47]
	v_wmma_f32_16x16x16_f16 v[104:111], v[134:137], v[184:187], v[104:111]
	v_wmma_f32_16x16x16_f16 v[104:111], v[138:141], v[188:191], v[104:111]
	v_wmma_f32_16x16x16_f16 v[104:111], v[142:145], v[192:195], v[104:111]
	v_wmma_f32_16x16x16_f16 v[104:111], v[202:205], v[196:199], v[104:111]
	s_wait_dscnt 0x3
	v_wmma_f32_16x16x16_f16 v[48:55], v[206:209], v[128:131], v[48:55]
	s_wait_dscnt 0x2
	v_wmma_f32_16x16x16_f16 v[48:55], v[210:213], v[148:151], v[48:55]
	s_wait_dscnt 0x1
	v_wmma_f32_16x16x16_f16 v[48:55], v[214:217], v[152:155], v[48:55]
	s_wait_dscnt 0x0
	v_wmma_f32_16x16x16_f16 v[48:55], v[218:221], v[156:159], v[48:55]
	v_wmma_f32_16x16x16_f16 v[112:119], v[206:209], v[184:187], v[112:119]
	v_wmma_f32_16x16x16_f16 v[112:119], v[210:213], v[188:191], v[112:119]
	v_wmma_f32_16x16x16_f16 v[112:119], v[214:217], v[192:195], v[112:119]
	v_wmma_f32_16x16x16_f16 v[112:119], v[218:221], v[196:199], v[112:119]
	s_add_nc_u64 s[16:17], s[16:17], 0x100
	s_add_nc_u64 s[0:1], s[4:5], 0x80
	s_wait_alu depctr_sa_sdst(0)
	s_and_b32 s1, s1, 0xffff
	ds_load_b128 v[134:137], v176 offset:1536
	ds_load_b128 v[138:141], v177 offset:1536
	ds_load_b128 v[142:145], v178 offset:1536
	ds_load_b128 v[202:205], v179 offset:1536
	ds_load_b128 v[206:209], v176 offset:1792
	ds_load_b128 v[210:213], v177 offset:1792
	ds_load_b128 v[214:217], v178 offset:1792
	ds_load_b128 v[218:221], v179 offset:1792
	s_wait_dscnt 0x7
	v_wmma_f32_16x16x16_f16 v[56:63], v[134:137], v[128:131], v[56:63]
	s_wait_dscnt 0x6
	v_wmma_f32_16x16x16_f16 v[56:63], v[138:141], v[148:151], v[56:63]
	s_wait_dscnt 0x5
	v_wmma_f32_16x16x16_f16 v[56:63], v[142:145], v[152:155], v[56:63]
	s_wait_dscnt 0x4
	v_wmma_f32_16x16x16_f16 v[56:63], v[202:205], v[156:159], v[56:63]
	v_wmma_f32_16x16x16_f16 v[120:127], v[134:137], v[184:187], v[120:127]
	v_wmma_f32_16x16x16_f16 v[120:127], v[138:141], v[188:191], v[120:127]
	v_wmma_f32_16x16x16_f16 v[120:127], v[142:145], v[192:195], v[120:127]
	v_wmma_f32_16x16x16_f16 v[120:127], v[202:205], v[196:199], v[120:127]
	s_wait_dscnt 0x3
	v_wmma_f32_16x16x16_f16 v[64:71], v[206:209], v[128:131], v[64:71]
	s_wait_dscnt 0x2
	v_wmma_f32_16x16x16_f16 v[64:71], v[210:213], v[148:151], v[64:71]
	s_wait_dscnt 0x1
	v_wmma_f32_16x16x16_f16 v[64:71], v[214:217], v[152:155], v[64:71]
	s_wait_dscnt 0x0
	v_wmma_f32_16x16x16_f16 v[64:71], v[218:221], v[156:159], v[64:71]
	v_wmma_f32_16x16x16_f16 v[0:7], v[206:209], v[184:187], v[0:7]
	v_wmma_f32_16x16x16_f16 v[0:7], v[210:213], v[188:191], v[0:7]
	v_wmma_f32_16x16x16_f16 v[0:7], v[214:217], v[192:195], v[0:7]
	v_wmma_f32_16x16x16_f16 v[0:7], v[218:221], v[196:199], v[0:7]
	s_clause 0x7
	buffer_load_b128 v[128:131], v167, s[0:3], null offen
	buffer_load_b128 v[148:151], v168, s[0:3], null offen
	buffer_load_b128 v[152:155], v169, s[0:3], null offen
	buffer_load_b128 v[156:159], v170, s[0:3], null offen
	buffer_load_b128 v[184:187], v171, s[0:3], null offen
	buffer_load_b128 v[188:191], v172, s[0:3], null offen
	buffer_load_b128 v[192:195], v173, s[0:3], null offen
	buffer_load_b128 v[196:199], v174, s[0:3], null offen
	s_wait_loadcnt 0xb
	ds_store_b128 v175, v[222:225] offset:16384
	s_wait_loadcnt 0xa
	ds_store_b128 v175, v[226:229] offset:16896
	s_wait_loadcnt 0x9
	ds_store_b128 v175, v[230:233] offset:17408
	s_wait_loadcnt 0x8
	ds_store_b128 v175, v[234:237] offset:17920
	s_wait_dscnt 0x0
	s_barrier_signal -1
	s_barrier_wait -1
	s_min_u32 s0, s9, 5
	s_add_co_i32 s9, s9, 2
	s_wait_alu depctr_sa_sdst(0)
	s_lshl_b32 s12, s0, 7
	s_add_nc_u64 s[4:5], s[4:5], 0x100
	s_add_nc_u64 s[0:1], s[6:7], s[12:13]
	s_wait_alu depctr_sa_sdst(0)
	s_add_nc_u64 s[0:1], s[0:1], 0x100
	s_wait_alu depctr_sa_sdst(0)
	s_and_b32 s1, s1, 0xffff
	s_clause 0x3
	buffer_load_b128 v[132:135], v181, s[0:3], null offen
	buffer_load_b128 v[136:139], v182, s[0:3], null offen
	buffer_load_b128 v[140:143], v160, s[0:3], null offen
	buffer_load_b128 v[144:147], v180, s[0:3], null offen
	ds_load_b128 v[202:205], v176 offset:16384
	ds_load_b128 v[206:209], v177 offset:16384
	ds_load_b128 v[210:213], v178 offset:16384
	ds_load_b128 v[214:217], v179 offset:16384
	ds_load_b128 v[218:221], v176 offset:16640
	ds_load_b128 v[222:225], v177 offset:16640
	ds_load_b128 v[226:229], v178 offset:16640
	ds_load_b128 v[230:233], v179 offset:16640
	s_wait_loadcnt 0xb
	s_wait_dscnt 0x7
	v_wmma_f32_16x16x16_f16 v[8:15], v[202:205], v[128:131], v[8:15]
	s_wait_loadcnt 0xa
	s_wait_dscnt 0x6
	v_wmma_f32_16x16x16_f16 v[8:15], v[206:209], v[148:151], v[8:15]
	s_wait_loadcnt 0x9
	s_wait_dscnt 0x5
	v_wmma_f32_16x16x16_f16 v[8:15], v[210:213], v[152:155], v[8:15]
	s_wait_loadcnt 0x8
	s_wait_dscnt 0x4
	v_wmma_f32_16x16x16_f16 v[8:15], v[214:217], v[156:159], v[8:15]
	s_wait_loadcnt 0x7
	v_wmma_f32_16x16x16_f16 v[72:79], v[202:205], v[184:187], v[72:79]
	s_wait_loadcnt 0x6
	v_wmma_f32_16x16x16_f16 v[72:79], v[206:209], v[188:191], v[72:79]
	s_wait_loadcnt 0x5
	v_wmma_f32_16x16x16_f16 v[72:79], v[210:213], v[192:195], v[72:79]
	s_wait_loadcnt 0x4
	v_wmma_f32_16x16x16_f16 v[72:79], v[214:217], v[196:199], v[72:79]
	s_wait_dscnt 0x3
	v_wmma_f32_16x16x16_f16 v[16:23], v[218:221], v[128:131], v[16:23]
	s_wait_dscnt 0x2
	v_wmma_f32_16x16x16_f16 v[16:23], v[222:225], v[148:151], v[16:23]
	s_wait_dscnt 0x1
	v_wmma_f32_16x16x16_f16 v[16:23], v[226:229], v[152:155], v[16:23]
	s_wait_dscnt 0x0
	v_wmma_f32_16x16x16_f16 v[16:23], v[230:233], v[156:159], v[16:23]
	v_wmma_f32_16x16x16_f16 v[80:87], v[218:221], v[184:187], v[80:87]
	v_wmma_f32_16x16x16_f16 v[80:87], v[222:225], v[188:191], v[80:87]
	v_wmma_f32_16x16x16_f16 v[80:87], v[226:229], v[192:195], v[80:87]
	v_wmma_f32_16x16x16_f16 v[80:87], v[230:233], v[196:199], v[80:87]
	ds_load_b128 v[202:205], v176 offset:16896
	ds_load_b128 v[206:209], v177 offset:16896
	ds_load_b128 v[210:213], v178 offset:16896
	ds_load_b128 v[214:217], v179 offset:16896
	ds_load_b128 v[218:221], v176 offset:17152
	ds_load_b128 v[222:225], v177 offset:17152
	ds_load_b128 v[226:229], v178 offset:17152
	ds_load_b128 v[230:233], v179 offset:17152
	s_wait_dscnt 0x7
	v_wmma_f32_16x16x16_f16 v[24:31], v[202:205], v[128:131], v[24:31]
	s_wait_dscnt 0x6
	v_wmma_f32_16x16x16_f16 v[24:31], v[206:209], v[148:151], v[24:31]
	s_wait_dscnt 0x5
	v_wmma_f32_16x16x16_f16 v[24:31], v[210:213], v[152:155], v[24:31]
	s_wait_dscnt 0x4
	v_wmma_f32_16x16x16_f16 v[24:31], v[214:217], v[156:159], v[24:31]
	v_wmma_f32_16x16x16_f16 v[88:95], v[202:205], v[184:187], v[88:95]
	v_wmma_f32_16x16x16_f16 v[88:95], v[206:209], v[188:191], v[88:95]
	v_wmma_f32_16x16x16_f16 v[88:95], v[210:213], v[192:195], v[88:95]
	v_wmma_f32_16x16x16_f16 v[88:95], v[214:217], v[196:199], v[88:95]
	s_wait_dscnt 0x3
	v_wmma_f32_16x16x16_f16 v[32:39], v[218:221], v[128:131], v[32:39]
	s_wait_dscnt 0x2
	v_wmma_f32_16x16x16_f16 v[32:39], v[222:225], v[148:151], v[32:39]
	s_wait_dscnt 0x1
	v_wmma_f32_16x16x16_f16 v[32:39], v[226:229], v[152:155], v[32:39]
	s_wait_dscnt 0x0
	v_wmma_f32_16x16x16_f16 v[32:39], v[230:233], v[156:159], v[32:39]
	v_wmma_f32_16x16x16_f16 v[96:103], v[218:221], v[184:187], v[96:103]
	v_wmma_f32_16x16x16_f16 v[96:103], v[222:225], v[188:191], v[96:103]
	v_wmma_f32_16x16x16_f16 v[96:103], v[226:229], v[192:195], v[96:103]
	v_wmma_f32_16x16x16_f16 v[96:103], v[230:233], v[196:199], v[96:103]
	ds_load_b128 v[202:205], v176 offset:17408
	ds_load_b128 v[206:209], v177 offset:17408
	ds_load_b128 v[210:213], v178 offset:17408
	ds_load_b128 v[214:217], v179 offset:17408
	ds_load_b128 v[218:221], v176 offset:17664
	ds_load_b128 v[222:225], v177 offset:17664
	ds_load_b128 v[226:229], v178 offset:17664
	ds_load_b128 v[230:233], v179 offset:17664
	s_wait_dscnt 0x7
	v_wmma_f32_16x16x16_f16 v[40:47], v[202:205], v[128:131], v[40:47]
	s_wait_dscnt 0x6
	v_wmma_f32_16x16x16_f16 v[40:47], v[206:209], v[148:151], v[40:47]
	s_wait_dscnt 0x5
	v_wmma_f32_16x16x16_f16 v[40:47], v[210:213], v[152:155], v[40:47]
	s_wait_dscnt 0x4
	v_wmma_f32_16x16x16_f16 v[40:47], v[214:217], v[156:159], v[40:47]
	v_wmma_f32_16x16x16_f16 v[104:111], v[202:205], v[184:187], v[104:111]
	v_wmma_f32_16x16x16_f16 v[104:111], v[206:209], v[188:191], v[104:111]
	v_wmma_f32_16x16x16_f16 v[104:111], v[210:213], v[192:195], v[104:111]
	v_wmma_f32_16x16x16_f16 v[104:111], v[214:217], v[196:199], v[104:111]
	s_wait_dscnt 0x3
	v_wmma_f32_16x16x16_f16 v[48:55], v[218:221], v[128:131], v[48:55]
	s_wait_dscnt 0x2
	v_wmma_f32_16x16x16_f16 v[48:55], v[222:225], v[148:151], v[48:55]
	s_wait_dscnt 0x1
	v_wmma_f32_16x16x16_f16 v[48:55], v[226:229], v[152:155], v[48:55]
	s_wait_dscnt 0x0
	v_wmma_f32_16x16x16_f16 v[48:55], v[230:233], v[156:159], v[48:55]
	v_wmma_f32_16x16x16_f16 v[112:119], v[218:221], v[184:187], v[112:119]
	v_wmma_f32_16x16x16_f16 v[112:119], v[222:225], v[188:191], v[112:119]
	v_wmma_f32_16x16x16_f16 v[112:119], v[226:229], v[192:195], v[112:119]
	v_wmma_f32_16x16x16_f16 v[112:119], v[230:233], v[196:199], v[112:119]
	s_cmp_lg_u32 s9, 8
	ds_load_b128 v[202:205], v176 offset:17920
	ds_load_b128 v[206:209], v177 offset:17920
	ds_load_b128 v[210:213], v178 offset:17920
	ds_load_b128 v[214:217], v179 offset:17920
	ds_load_b128 v[218:221], v176 offset:18176
	ds_load_b128 v[222:225], v177 offset:18176
	ds_load_b128 v[226:229], v178 offset:18176
	ds_load_b128 v[230:233], v179 offset:18176
	s_wait_dscnt 0x7
	v_wmma_f32_16x16x16_f16 v[56:63], v[202:205], v[128:131], v[56:63]
	s_wait_dscnt 0x6
	v_wmma_f32_16x16x16_f16 v[56:63], v[206:209], v[148:151], v[56:63]
	s_wait_dscnt 0x5
	v_wmma_f32_16x16x16_f16 v[56:63], v[210:213], v[152:155], v[56:63]
	s_wait_dscnt 0x4
	v_wmma_f32_16x16x16_f16 v[56:63], v[214:217], v[156:159], v[56:63]
	v_wmma_f32_16x16x16_f16 v[120:127], v[202:205], v[184:187], v[120:127]
	v_wmma_f32_16x16x16_f16 v[120:127], v[206:209], v[188:191], v[120:127]
	v_wmma_f32_16x16x16_f16 v[120:127], v[210:213], v[192:195], v[120:127]
	v_wmma_f32_16x16x16_f16 v[120:127], v[214:217], v[196:199], v[120:127]
	s_wait_dscnt 0x3
	v_wmma_f32_16x16x16_f16 v[64:71], v[218:221], v[128:131], v[64:71]
	s_wait_dscnt 0x2
	v_wmma_f32_16x16x16_f16 v[64:71], v[222:225], v[148:151], v[64:71]
	s_wait_dscnt 0x1
	v_wmma_f32_16x16x16_f16 v[64:71], v[226:229], v[152:155], v[64:71]
	s_wait_dscnt 0x0
	v_wmma_f32_16x16x16_f16 v[64:71], v[230:233], v[156:159], v[64:71]
	v_wmma_f32_16x16x16_f16 v[0:7], v[218:221], v[184:187], v[0:7]
	v_wmma_f32_16x16x16_f16 v[0:7], v[222:225], v[188:191], v[0:7]
	v_wmma_f32_16x16x16_f16 v[0:7], v[226:229], v[192:195], v[0:7]
	v_wmma_f32_16x16x16_f16 v[0:7], v[230:233], v[196:199], v[0:7]
	s_cbranch_scc1 .LBB0_1
	s_wait_loadcnt 0x0
	s_wait_dscnt 0x0
	v_add_nc_u32_e32 v128, 0x10, v161
	v_add_nc_u32_e32 v129, 0x20, v161
	v_add_nc_u32_e32 v130, 0x30, v161
; %bb.2:
	.loc	1 111 13                        ; gemm.py:111:13
	v_lshlrev_b32_e32 v131, 7, v165
	.loc	1 110 11                        ; gemm.py:110:11
	s_lshl_b32 s0, s14, 8
	.loc	1 110 42 is_stmt 0              ; gemm.py:110:42
	s_lshl_b32 s2, s8, 7
	.loc	1 110 10                        ; gemm.py:110:10
	s_wait_alu depctr_sa_sdst(0)
	s_ashr_i32 s1, s0, 31
	s_ashr_i32 s3, s2, 31
	.loc	1 111 13 is_stmt 1              ; gemm.py:111:13
	s_wait_loadcnt 0x3
	v_or_b32_e32 v132, v131, v161
	.loc	1 110 5                         ; gemm.py:110:5
	s_wait_alu depctr_sa_sdst(0)
	s_lshl_b64 s[0:1], s[0:1], 8
	.loc	1 109 12                        ; gemm.py:109:12
	v_or_b32_e32 v133, 64, v161
	v_or_b32_e32 v134, 0x50, v161
	.loc	1 110 5                         ; gemm.py:110:5
	s_wait_alu depctr_sa_sdst(0)
	s_add_nc_u64 s[0:1], s[10:11], s[0:1]
	s_lshl_b64 s[2:3], s[2:3], 1
	.loc	1 109 12                        ; gemm.py:109:12
	v_or_b32_e32 v135, 0x60, v161
	.loc	1 111 13                        ; gemm.py:111:13
	v_or_b32_e32 v136, v131, v128
	.loc	1 112 18                        ; gemm.py:112:18
	v_cvt_f16_f32_e32 v8.l, v8
	v_cvt_f16_f32_e32 v8.h, v9
	v_cvt_f16_f32_e32 v9.l, v10
	v_cvt_f16_f32_e32 v9.h, v11
	v_cvt_f16_f32_e32 v10.l, v12
	v_cvt_f16_f32_e32 v10.h, v13
	v_cvt_f16_f32_e32 v11.l, v14
	v_cvt_f16_f32_e32 v11.h, v15
	v_cvt_f16_f32_e32 v0.l, v0
	v_cvt_f16_f32_e32 v0.h, v1
	v_cvt_f16_f32_e32 v1.l, v2
	v_cvt_f16_f32_e32 v2.l, v4
	.loc	1 112 5 is_stmt 0               ; gemm.py:112:5
	v_lshlrev_b32_e32 v4, 1, v132
	.loc	1 109 12 is_stmt 1              ; gemm.py:109:12
	v_or_b32_e32 v132, 0x70, v161
	.loc	1 110 5                         ; gemm.py:110:5
	s_wait_alu depctr_sa_sdst(0)
	s_add_nc_u64 s[0:1], s[0:1], s[2:3]
	.loc	1 111 13                        ; gemm.py:111:13
	s_wait_loadcnt 0x2
	v_or_b32_e32 v137, v131, v129
	v_lshlrev_b32_e32 v138, 7, v166
	v_or_b32_e32 v139, v131, v130
	v_or_b32_e32 v140, v131, v133
	.loc	1 112 5                         ; gemm.py:112:5
	s_wait_alu depctr_sa_sdst(0)
	s_and_b32 s1, s1, 0xffff
	s_mov_b32 s3, 0x31027000
	s_mov_b32 s2, 0x7ffffffe
	.loc	1 111 13                        ; gemm.py:111:13
	v_or_b32_e32 v141, v131, v134
	s_wait_loadcnt 0x1
	v_or_b32_e32 v142, v131, v135
	.loc	1 112 18                        ; gemm.py:112:18
	v_cvt_f16_f32_e32 v12.l, v16
	v_cvt_f16_f32_e32 v12.h, v17
	v_cvt_f16_f32_e32 v13.l, v18
	v_cvt_f16_f32_e32 v13.h, v19
	v_cvt_f16_f32_e32 v14.l, v20
	v_cvt_f16_f32_e32 v14.h, v21
	v_cvt_f16_f32_e32 v15.l, v22
	v_cvt_f16_f32_e32 v15.h, v23
	.loc	1 112 5 is_stmt 0               ; gemm.py:112:5
	buffer_store_b128 v[8:11], v4, s[0:3], null offen
	v_lshlrev_b32_e32 v4, 1, v136
	.loc	1 111 13 is_stmt 1              ; gemm.py:111:13
	v_or_b32_e32 v8, v131, v132
	.loc	1 112 18                        ; gemm.py:112:18
	v_cvt_f16_f32_e32 v16.l, v24
	v_cvt_f16_f32_e32 v16.h, v25
	v_cvt_f16_f32_e32 v17.l, v26
	v_cvt_f16_f32_e32 v17.h, v27
	v_cvt_f16_f32_e32 v18.l, v28
	v_cvt_f16_f32_e32 v18.h, v29
	v_cvt_f16_f32_e32 v19.l, v30
	v_cvt_f16_f32_e32 v19.h, v31
	v_cvt_f16_f32_e32 v2.h, v5
	.loc	1 112 5 is_stmt 0               ; gemm.py:112:5
	v_lshlrev_b32_e32 v5, 1, v137
	.loc	1 111 13 is_stmt 1              ; gemm.py:111:13
	v_or_b32_e32 v9, v138, v161
	.loc	1 112 18                        ; gemm.py:112:18
	v_cvt_f16_f32_e32 v20.l, v32
	v_cvt_f16_f32_e32 v20.h, v33
	v_cvt_f16_f32_e32 v21.l, v34
	v_cvt_f16_f32_e32 v21.h, v35
	v_cvt_f16_f32_e32 v22.l, v36
	v_cvt_f16_f32_e32 v22.h, v37
	v_cvt_f16_f32_e32 v23.l, v38
	v_cvt_f16_f32_e32 v23.h, v39
	v_cvt_f16_f32_e32 v1.h, v3
	v_cvt_f16_f32_e32 v3.l, v6
	.loc	1 112 5 is_stmt 0               ; gemm.py:112:5
	v_lshlrev_b32_e32 v6, 1, v139
	.loc	1 111 13 is_stmt 1              ; gemm.py:111:13
	v_or_b32_e32 v10, v138, v128
	.loc	1 112 18                        ; gemm.py:112:18
	v_cvt_f16_f32_e32 v24.l, v40
	v_cvt_f16_f32_e32 v24.h, v41
	v_cvt_f16_f32_e32 v25.l, v42
	v_cvt_f16_f32_e32 v25.h, v43
	v_cvt_f16_f32_e32 v26.l, v44
	v_cvt_f16_f32_e32 v26.h, v45
	v_cvt_f16_f32_e32 v27.l, v46
	v_cvt_f16_f32_e32 v27.h, v47
	v_cvt_f16_f32_e32 v3.h, v7
	.loc	1 112 5 is_stmt 0               ; gemm.py:112:5
	v_lshlrev_b32_e32 v7, 1, v140
	.loc	1 111 13 is_stmt 1              ; gemm.py:111:13
	v_or_b32_e32 v11, v138, v129
	.loc	1 112 18                        ; gemm.py:112:18
	v_cvt_f16_f32_e32 v28.l, v48
	v_cvt_f16_f32_e32 v28.h, v49
	v_cvt_f16_f32_e32 v29.l, v50
	v_cvt_f16_f32_e32 v29.h, v51
	v_cvt_f16_f32_e32 v30.l, v52
	v_cvt_f16_f32_e32 v30.h, v53
	v_cvt_f16_f32_e32 v31.l, v54
	v_cvt_f16_f32_e32 v31.h, v55
	.loc	1 112 5 is_stmt 0               ; gemm.py:112:5
	v_lshlrev_b32_e32 v128, 1, v141
	.loc	1 111 13 is_stmt 1              ; gemm.py:111:13
	s_wait_loadcnt 0x0
	v_or_b32_e32 v129, v138, v130
	.loc	1 112 18                        ; gemm.py:112:18
	v_cvt_f16_f32_e32 v32.l, v56
	v_cvt_f16_f32_e32 v32.h, v57
	v_cvt_f16_f32_e32 v33.l, v58
	v_cvt_f16_f32_e32 v33.h, v59
	v_cvt_f16_f32_e32 v34.l, v60
	v_cvt_f16_f32_e32 v34.h, v61
	v_cvt_f16_f32_e32 v35.l, v62
	v_cvt_f16_f32_e32 v35.h, v63
	.loc	1 112 5 is_stmt 0               ; gemm.py:112:5
	s_clause 0x4
	buffer_store_b128 v[12:15], v4, s[0:3], null offen
	buffer_store_b128 v[16:19], v5, s[0:3], null offen
	buffer_store_b128 v[20:23], v6, s[0:3], null offen
	buffer_store_b128 v[24:27], v7, s[0:3], null offen
	buffer_store_b128 v[28:31], v128, s[0:3], null offen
	v_lshlrev_b32_e32 v4, 1, v142
	.loc	1 111 13 is_stmt 1              ; gemm.py:111:13
	v_or_b32_e32 v5, v138, v133
	.loc	1 112 18                        ; gemm.py:112:18
	v_cvt_f16_f32_e32 v36.l, v64
	v_cvt_f16_f32_e32 v36.h, v65
	v_cvt_f16_f32_e32 v37.l, v66
	v_cvt_f16_f32_e32 v37.h, v67
	v_cvt_f16_f32_e32 v38.l, v68
	v_cvt_f16_f32_e32 v38.h, v69
	v_cvt_f16_f32_e32 v39.l, v70
	v_cvt_f16_f32_e32 v39.h, v71
	.loc	1 112 5 is_stmt 0               ; gemm.py:112:5
	v_lshlrev_b32_e32 v6, 1, v8
	.loc	1 111 13 is_stmt 1              ; gemm.py:111:13
	v_or_b32_e32 v7, v138, v134
	.loc	1 112 18                        ; gemm.py:112:18
	v_cvt_f16_f32_e32 v40.l, v72
	v_cvt_f16_f32_e32 v40.h, v73
	v_cvt_f16_f32_e32 v41.l, v74
	v_cvt_f16_f32_e32 v41.h, v75
	v_cvt_f16_f32_e32 v42.l, v76
	v_cvt_f16_f32_e32 v42.h, v77
	v_cvt_f16_f32_e32 v43.l, v78
	v_cvt_f16_f32_e32 v43.h, v79
	.loc	1 112 5 is_stmt 0               ; gemm.py:112:5
	v_lshlrev_b32_e32 v8, 1, v9
	.loc	1 111 13 is_stmt 1              ; gemm.py:111:13
	v_or_b32_e32 v9, v138, v135
	.loc	1 112 18                        ; gemm.py:112:18
	v_cvt_f16_f32_e32 v44.l, v80
	v_cvt_f16_f32_e32 v44.h, v81
	v_cvt_f16_f32_e32 v45.l, v82
	v_cvt_f16_f32_e32 v45.h, v83
	v_cvt_f16_f32_e32 v46.l, v84
	v_cvt_f16_f32_e32 v46.h, v85
	v_cvt_f16_f32_e32 v47.l, v86
	v_cvt_f16_f32_e32 v47.h, v87
	.loc	1 112 5 is_stmt 0               ; gemm.py:112:5
	v_lshlrev_b32_e32 v10, 1, v10
	.loc	1 111 13 is_stmt 1              ; gemm.py:111:13
	v_or_b32_e32 v12, v138, v132
	.loc	1 112 18                        ; gemm.py:112:18
	v_cvt_f16_f32_e32 v48.l, v88
	v_cvt_f16_f32_e32 v48.h, v89
	v_cvt_f16_f32_e32 v49.l, v90
	v_cvt_f16_f32_e32 v49.h, v91
	v_cvt_f16_f32_e32 v50.l, v92
	v_cvt_f16_f32_e32 v50.h, v93
	v_cvt_f16_f32_e32 v51.l, v94
	v_cvt_f16_f32_e32 v51.h, v95
	.loc	1 112 5 is_stmt 0               ; gemm.py:112:5
	v_lshlrev_b32_e32 v11, 1, v11
	.loc	1 112 18                        ; gemm.py:112:18
	v_cvt_f16_f32_e32 v52.l, v96
	v_cvt_f16_f32_e32 v52.h, v97
	v_cvt_f16_f32_e32 v53.l, v98
	v_cvt_f16_f32_e32 v53.h, v99
	v_cvt_f16_f32_e32 v54.l, v100
	v_cvt_f16_f32_e32 v54.h, v101
	v_cvt_f16_f32_e32 v55.l, v102
	v_cvt_f16_f32_e32 v55.h, v103
	.loc	1 112 5                         ; gemm.py:112:5
	s_clause 0x4
	buffer_store_b128 v[32:35], v4, s[0:3], null offen
	buffer_store_b128 v[36:39], v6, s[0:3], null offen
	buffer_store_b128 v[40:43], v8, s[0:3], null offen
	buffer_store_b128 v[44:47], v10, s[0:3], null offen
	buffer_store_b128 v[48:51], v11, s[0:3], null offen
	v_lshlrev_b32_e32 v4, 1, v129
	.loc	1 112 18                        ; gemm.py:112:18
	v_cvt_f16_f32_e32 v56.l, v104
	v_cvt_f16_f32_e32 v56.h, v105
	v_cvt_f16_f32_e32 v57.l, v106
	v_cvt_f16_f32_e32 v57.h, v107
	v_cvt_f16_f32_e32 v58.l, v108
	v_cvt_f16_f32_e32 v58.h, v109
	v_cvt_f16_f32_e32 v59.l, v110
	v_cvt_f16_f32_e32 v59.h, v111
	.loc	1 112 5                         ; gemm.py:112:5
	v_lshlrev_b32_e32 v5, 1, v5
	.loc	1 112 18                        ; gemm.py:112:18
	v_cvt_f16_f32_e32 v60.l, v112
	v_cvt_f16_f32_e32 v60.h, v113
	v_cvt_f16_f32_e32 v61.l, v114
	v_cvt_f16_f32_e32 v61.h, v115
	v_cvt_f16_f32_e32 v62.l, v116
	v_cvt_f16_f32_e32 v62.h, v117
	v_cvt_f16_f32_e32 v63.l, v118
	v_cvt_f16_f32_e32 v63.h, v119
	.loc	1 112 5                         ; gemm.py:112:5
	v_lshlrev_b32_e32 v6, 1, v7
	.loc	1 112 18                        ; gemm.py:112:18
	v_cvt_f16_f32_e32 v64.l, v120
	v_cvt_f16_f32_e32 v64.h, v121
	v_cvt_f16_f32_e32 v65.l, v122
	v_cvt_f16_f32_e32 v65.h, v123
	v_cvt_f16_f32_e32 v66.l, v124
	v_cvt_f16_f32_e32 v66.h, v125
	v_cvt_f16_f32_e32 v67.l, v126
	v_cvt_f16_f32_e32 v67.h, v127
	.loc	1 112 5                         ; gemm.py:112:5
	v_lshlrev_b32_e32 v7, 1, v9
	v_lshlrev_b32_e32 v8, 1, v12
	s_clause 0x4
	buffer_store_b128 v[52:55], v4, s[0:3], null offen
	buffer_store_b128 v[56:59], v5, s[0:3], null offen
	buffer_store_b128 v[60:63], v6, s[0:3], null offen
	buffer_store_b128 v[64:67], v7, s[0:3], null offen
	buffer_store_b128 v[0:3], v8, s[0:3], null offen
	.loc	1 59 1 is_stmt 1                ; gemm.py:59:1
	s_nop 0
	s_sendmsg sendmsg(MSG_DEALLOC_VGPRS)
	s_endpgm
.Ltmp23:
.Lfunc_end0:
	.size	pattern_gemm, .Lfunc_end0-pattern_gemm
	.cfi_endproc
	.section	.rodata,"a",@progbits
	.p2align	6, 0x0
	.amdhsa_kernel pattern_gemm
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
		.amdhsa_system_sgpr_workgroup_id_y 1
		.amdhsa_system_sgpr_workgroup_id_z 1
		.amdhsa_system_sgpr_workgroup_info 0
		.amdhsa_system_vgpr_workitem_id 0
		.amdhsa_next_free_vgpr 238
		.amdhsa_next_free_sgpr 18
		.amdhsa_reserve_vcc 0
		.amdhsa_float_round_mode_32 0
		.amdhsa_float_round_mode_16_64 0
		.amdhsa_float_denorm_mode_32 3
		.amdhsa_float_denorm_mode_16_64 3
		.amdhsa_fp16_overflow 0
		.amdhsa_workgroup_processor_mode 1
		.amdhsa_memory_ordered 1
		.amdhsa_forward_progress 1
		.amdhsa_inst_pref_size ((instprefsize(.Lfunc_end0-pattern_gemm)<<4)&4080)>>4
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
	.set .Lpattern_gemm.num_vgpr, 227
	.set .Lpattern_gemm.num_agpr, 0
	.set .Lpattern_gemm.numbered_sgpr, 18
	.set .Lpattern_gemm.num_named_barrier, 0
	.set .Lpattern_gemm.private_seg_size, 0
	.set .Lpattern_gemm.uses_vcc, 0
	.set .Lpattern_gemm.uses_flat_scratch, 0
	.set .Lpattern_gemm.has_dyn_sized_stack, 0
	.set .Lpattern_gemm.has_recursion, 0
	.set .Lpattern_gemm.has_indirect_call, 0
	.section	.AMDGPU.csdata,"",@progbits
; Kernel info:
; codeLenInByte = 4476
; TotalNumSgprs: 18
; NumVgprs: 227
; ScratchSize: 0
; MemoryBound: 0
; FloatMode: 240
; IeeeMode: 1
; LDSByteSize: 0 bytes/workgroup (compile time only)
; SGPRBlocks: 0
; VGPRBlocks: 28
; NumSGPRsForWavesPerEU: 18
; NumVGPRsForWavesPerEU: 227
; Occupancy: 6
; WaveLimiterHint : 0
; COMPUTE_PGM_RSRC2:SCRATCH_EN: 0
; COMPUTE_PGM_RSRC2:USER_SGPR: 2
; COMPUTE_PGM_RSRC2:TRAP_HANDLER: 0
; COMPUTE_PGM_RSRC2:TGID_X_EN: 1
; COMPUTE_PGM_RSRC2:TGID_Y_EN: 1
; COMPUTE_PGM_RSRC2:TGID_Z_EN: 1
; COMPUTE_PGM_RSRC2:TIDIG_COMP_CNT: 0
	.text
	.p2alignl 7, 3214868480
	.fill 96, 4, 3214868480
	.section	.AMDGPU.gpr_maximums,"",@progbits
	.set amdgpu.max_num_vgpr, 0
	.set amdgpu.max_num_agpr, 0
	.set amdgpu.max_num_sgpr, 0
	.set amdgpu.max_num_named_barrier, 0
	.text
	.section	.debug_abbrev,"",@progbits
	.byte	1                               ; Abbreviation Code
	.byte	17                              ; DW_TAG_compile_unit
	.byte	1                               ; DW_CHILDREN_yes
	.byte	37                              ; DW_AT_producer
	.byte	14                              ; DW_FORM_strp
	.byte	19                              ; DW_AT_language
	.byte	5                               ; DW_FORM_data2
	.byte	3                               ; DW_AT_name
	.byte	14                              ; DW_FORM_strp
	.byte	16                              ; DW_AT_stmt_list
	.byte	23                              ; DW_FORM_sec_offset
	.byte	27                              ; DW_AT_comp_dir
	.byte	14                              ; DW_FORM_strp
	.byte	17                              ; DW_AT_low_pc
	.byte	1                               ; DW_FORM_addr
	.byte	18                              ; DW_AT_high_pc
	.byte	6                               ; DW_FORM_data4
	.byte	0                               ; EOM(1)
	.byte	0                               ; EOM(2)
	.byte	2                               ; Abbreviation Code
	.byte	46                              ; DW_TAG_subprogram
	.byte	0                               ; DW_CHILDREN_no
	.byte	3                               ; DW_AT_name
	.byte	14                              ; DW_FORM_strp
	.byte	32                              ; DW_AT_inline
	.byte	11                              ; DW_FORM_data1
	.byte	0                               ; EOM(1)
	.byte	0                               ; EOM(2)
	.byte	3                               ; Abbreviation Code
	.byte	46                              ; DW_TAG_subprogram
	.byte	1                               ; DW_CHILDREN_yes
	.byte	17                              ; DW_AT_low_pc
	.byte	1                               ; DW_FORM_addr
	.byte	18                              ; DW_AT_high_pc
	.byte	6                               ; DW_FORM_data4
	.byte	49                              ; DW_AT_abstract_origin
	.byte	19                              ; DW_FORM_ref4
	.byte	0                               ; EOM(1)
	.byte	0                               ; EOM(2)
	.byte	4                               ; Abbreviation Code
	.byte	29                              ; DW_TAG_inlined_subroutine
	.byte	0                               ; DW_CHILDREN_no
	.byte	49                              ; DW_AT_abstract_origin
	.byte	19                              ; DW_FORM_ref4
	.byte	85                              ; DW_AT_ranges
	.byte	23                              ; DW_FORM_sec_offset
	.byte	88                              ; DW_AT_call_file
	.byte	11                              ; DW_FORM_data1
	.byte	89                              ; DW_AT_call_line
	.byte	11                              ; DW_FORM_data1
	.byte	87                              ; DW_AT_call_column
	.byte	11                              ; DW_FORM_data1
	.byte	0                               ; EOM(1)
	.byte	0                               ; EOM(2)
	.byte	0                               ; EOM(3)
	.section	.debug_info,"",@progbits
.Lcu_begin0:
	.long	.Ldebug_info_end0-.Ldebug_info_start0 ; Length of Unit
.Ldebug_info_start0:
	.short	4                               ; DWARF version number
	.long	.debug_abbrev                   ; Offset Into Abbrev. Section
	.byte	8                               ; Address Size (in bytes)
	.byte	1                               ; Abbrev [1] 0xb:0x50 DW_TAG_compile_unit
	.long	.Linfo_string0                  ; DW_AT_producer
	.short	2                               ; DW_AT_language
	.long	.Linfo_string1                  ; DW_AT_name
	.long	.Lline_table_start0             ; DW_AT_stmt_list
	.long	.Linfo_string2                  ; DW_AT_comp_dir
	.quad	.Lfunc_begin0                   ; DW_AT_low_pc
	.long	.Lfunc_end0-.Lfunc_begin0       ; DW_AT_high_pc
	.byte	2                               ; Abbrev [2] 0x2a:0x6 DW_TAG_subprogram
	.long	.Linfo_string3                  ; DW_AT_name
	.byte	1                               ; DW_AT_inline
	.byte	3                               ; Abbrev [3] 0x30:0x2a DW_TAG_subprogram
	.quad	.Lfunc_begin0                   ; DW_AT_low_pc
	.long	.Lfunc_end0-.Lfunc_begin0       ; DW_AT_high_pc
	.long	42                              ; DW_AT_abstract_origin
	.byte	4                               ; Abbrev [4] 0x41:0xc DW_TAG_inlined_subroutine
	.long	42                              ; DW_AT_abstract_origin
	.long	.Ldebug_ranges0                 ; DW_AT_ranges
	.byte	1                               ; DW_AT_call_file
	.byte	101                             ; DW_AT_call_line
	.byte	23                              ; DW_AT_call_column
	.byte	4                               ; Abbrev [4] 0x4d:0xc DW_TAG_inlined_subroutine
	.long	42                              ; DW_AT_abstract_origin
	.long	.Ldebug_ranges1                 ; DW_AT_ranges
	.byte	1                               ; DW_AT_call_file
	.byte	102                             ; DW_AT_call_line
	.byte	23                              ; DW_AT_call_column
	.byte	0                               ; End Of Children Mark
	.byte	0                               ; End Of Children Mark
.Ldebug_info_end0:
	.section	.debug_ranges,"",@progbits
.Ldebug_ranges0:
	.quad	.Ltmp0-.Lfunc_begin0
	.quad	.Ltmp1-.Lfunc_begin0
	.quad	.Ltmp2-.Lfunc_begin0
	.quad	.Ltmp3-.Lfunc_begin0
	.quad	.Ltmp4-.Lfunc_begin0
	.quad	.Ltmp5-.Lfunc_begin0
	.quad	.Ltmp6-.Lfunc_begin0
	.quad	.Ltmp7-.Lfunc_begin0
	.quad	.Ltmp8-.Lfunc_begin0
	.quad	.Ltmp9-.Lfunc_begin0
	.quad	.Ltmp10-.Lfunc_begin0
	.quad	.Ltmp11-.Lfunc_begin0
	.quad	.Ltmp12-.Lfunc_begin0
	.quad	.Ltmp13-.Lfunc_begin0
	.quad	.Ltmp14-.Lfunc_begin0
	.quad	.Ltmp15-.Lfunc_begin0
	.quad	0
	.quad	0
.Ldebug_ranges1:
	.quad	.Ltmp3-.Lfunc_begin0
	.quad	.Ltmp4-.Lfunc_begin0
	.quad	.Ltmp5-.Lfunc_begin0
	.quad	.Ltmp6-.Lfunc_begin0
	.quad	.Ltmp7-.Lfunc_begin0
	.quad	.Ltmp8-.Lfunc_begin0
	.quad	.Ltmp9-.Lfunc_begin0
	.quad	.Ltmp10-.Lfunc_begin0
	.quad	.Ltmp11-.Lfunc_begin0
	.quad	.Ltmp12-.Lfunc_begin0
	.quad	.Ltmp13-.Lfunc_begin0
	.quad	.Ltmp14-.Lfunc_begin0
	.quad	.Ltmp15-.Lfunc_begin0
	.quad	.Ltmp16-.Lfunc_begin0
	.quad	.Ltmp17-.Lfunc_begin0
	.quad	.Ltmp18-.Lfunc_begin0
	.quad	.Ltmp19-.Lfunc_begin0
	.quad	.Ltmp20-.Lfunc_begin0
	.quad	.Ltmp21-.Lfunc_begin0
	.quad	.Ltmp22-.Lfunc_begin0
	.quad	0
	.quad	0
	.section	.debug_str,"MS",@progbits,1
.Linfo_string0:
	.asciz	"triton"                        ; string offset=0 ; triton
.Linfo_string1:
	.asciz	"gemm.py"                       ; string offset=7 ; gemm.py
.Linfo_string2:
	.asciz	"kernels/gemm_fp16/optimized" ; string offset=15 ; kernels/gemm_fp16/optimized
.Linfo_string3:
	.asciz	"pattern_gemm"                  ; string offset=43 ; pattern_gemm
	.section	".note.GNU-stack","",@progbits
	.amdgpu_metadata
---
amdhsa.kernels:
  - .args:
      - .address_space:  global
        .offset:         0
        .size:           8
        .value_kind:     global_buffer
      - .address_space:  global
        .offset:         8
        .size:           8
        .value_kind:     global_buffer
      - .address_space:  global
        .offset:         16
        .size:           8
        .value_kind:     global_buffer
      - .address_space:  global
        .offset:         24
        .size:           8
        .value_kind:     global_buffer
      - .address_space:  global
        .offset:         32
        .size:           8
        .value_kind:     global_buffer
    .group_segment_fixed_size: 0
    .kernarg_segment_align: 8
    .kernarg_segment_size: 40
    .max_flat_workgroup_size: 256
    .name:           pattern_gemm
    .private_segment_fixed_size: 0
    .sgpr_count:     18
    .sgpr_spill_count: 0
    .symbol:         pattern_gemm.kd
    .uniform_work_group_size: 1
    .uses_dynamic_stack: false
    .vgpr_count:     238
    .vgpr_spill_count: 0
    .wavefront_size: 32
    .workgroup_processor_mode: 1
amdhsa.target:   amdgcn-amd-amdhsa--gfx1201
amdhsa.version:
  - 1
  - 2
...

	.end_amdgpu_metadata
	.section	.debug_line,"",@progbits
.Lline_table_start0:
