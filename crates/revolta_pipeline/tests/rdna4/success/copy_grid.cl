__kernel void copy_grid(__global const float *in, __global float *out) {
    unsigned first = __builtin_amdgcn_workgroup_id_x() * 64;
    unsigned i = __builtin_amdgcn_workitem_id_x();
    (out + first)[i] = (in + first)[i];
}
