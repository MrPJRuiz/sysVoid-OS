#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_D3D12CreateDevice
sysvoid_D3D12CreateDevice:
    mov eax,95
    int 0x80
    ret
.globl sysvoid_SvCreateExperimentalD3D12Device
sysvoid_SvCreateExperimentalD3D12Device:
    lea r8,[rip+device]
    lea r9,[rip+fence]
    mov eax,107
    int 0x80
    ret
query:
    mov eax,108
    int 0x80
    ret
addref:
    mov eax,109
    int 0x80
    ret
release:
    mov eax,110
    int 0x80
    ret
node_count:
    mov eax,111
    int 0x80
    ret
create_fence:
    mov r10,[rsp+40]
    mov eax,112
    int 0x80
    ret
get_device:
    mov eax,113
    int 0x80
    ret
completed:
    mov eax,114
    int 0x80
    ret
signal:
    mov eax,115
    int 0x80
    ret
event:
    mov eax,116
    int 0x80
    ret
removed:
    mov eax,117
    int 0x80
    ret
create_queue:
    mov eax,118
    int 0x80
    ret
create_allocator:
    mov eax,119
    int 0x80
    ret
create_list:
    // RCX=this, EDX=node, R8D=type, R9=allocator; stack PSO,IID,out.
    or edx,r8d
    mov r8,r9
    mov r9,[rsp+48]
    mov r10,[rsp+56]
    cmp qword ptr [rsp+40],0
    je 1f
    or edx,1
1:
    mov eax,120
    int 0x80
    ret
reset_allocator:
    mov eax,121
    int 0x80
    ret
list_type:
    mov eax,122
    int 0x80
    ret
close_list:
    mov eax,123
    int 0x80
    ret
reset_list:
    mov eax,124
    int 0x80
    ret
execute_lists:
    mov eax,125
    int 0x80
    ret
queue_signal:
    mov eax,126
    int 0x80
    ret
queue_wait:
    mov eax,127
    int 0x80
    ret
unsupported_work:
    mov eax,128
    int 0x80
    ret
create_buffer:
    // Preserve the initial state and heap flags; kernel validates all fields.
    mov r10d,r8d
    mov r8,r9
    lea r9,[rsp+40]
    mov eax,170
    int 0x80
    ret
map_buffer:
    mov eax,168
    int 0x80
    ret
unmap_buffer:
    mov eax,169
    int 0x80
    ret
create_descriptor_heap:
    mov eax,130
    int 0x80
    ret
descriptor_increment:
    mov eax,131
    int 0x80
    ret
cpu_descriptor_start:
    mov eax,177
    int 0x80
    ret
gpu_descriptor_start:
    mov eax,178
    int 0x80
    ret
create_sampler:
    mov eax,182
    int 0x80
    ret
create_srv:
    mov eax,179
    int 0x80
    ret
set_descriptor_heaps:
    mov eax,180
    int 0x80
    ret
set_graphics_table:
    mov eax,181
    int 0x80
    ret
heap_properties:
    mov eax,132
    int 0x80
    ret
.globl sysvoid_SvWriteExperimentalBuffer
sysvoid_SvWriteExperimentalBuffer:
    mov eax,133
    int 0x80
    ret
.globl sysvoid_SvReadExperimentalBuffer
sysvoid_SvReadExperimentalBuffer:
    mov eax,134
    int 0x80
    ret
.globl sysvoid_SvExperimentalDescriptorCount
sysvoid_SvExperimentalDescriptorCount:
    mov eax,135
    int 0x80
    ret
resource_barrier:
    mov eax,136
    int 0x80
    ret
copy_buffer_region:
    lea r10,[rsp+40]
    mov eax,137
    int 0x80
    ret
// Public CopyTextureRegion slot: pack 32-bit X/Y; Z must be zero.
copy_texture_region:
    cmp dword ptr [rsp+40],0
    jne unsupported_work
    mov eax,r9d
    shl rax,32
    mov r8d,r8d
    or r8,rax
    mov r9,[rsp+48]
    mov r10,[rsp+56]
    mov eax,166
    int 0x80
    ret
// Public slot 38: First/Count in one token, five trailing Win64 args.
get_copyable_footprints:
    mov eax,r9d
    shl rax,32
    mov r8d,r8d
    or r8,rax
    lea r9,[rsp+40]
    xor r10d,r10d
    mov eax,167
    int 0x80
    ret
gpu_va:
    mov eax,138
    int 0x80
    ret
.globl sysvoid_SvExperimentalCpuDescriptorStart
sysvoid_SvExperimentalCpuDescriptorStart:
    mov eax,139
    int 0x80
    ret
create_cbv:
    mov eax,140
    int 0x80
    ret
copy_descriptors_simple:
    mov r10d,[rsp+40]
    mov eax,141
    int 0x80
    ret
.globl sysvoid_SvReadExperimentalView
sysvoid_SvReadExperimentalView:
    mov eax,142
    int 0x80
    ret
.globl sysvoid_SvCreateExperimentalRootSignature
sysvoid_SvCreateExperimentalRootSignature:
    mov r10,[rsp+40]
    mov eax,143
    int 0x80
    ret
set_graphics_root:
    mov eax,144
    int 0x80
    ret
set_graphics_cbv:
    mov eax,145
    int 0x80
    ret
set_graphics_constant:
    mov eax,146
    int 0x80
    ret
.globl sysvoid_SvRecordExperimentalBindings
sysvoid_SvRecordExperimentalBindings:
    mov eax,147
    int 0x80
    ret
// Private selector: low 16 bits choose the fixed program and RGBA mask.
// Optional upper bits: tag at 16, comparison at 17..20 (0 disables),
// write enable at 21. Stencil: tag at 22, read mask 23..30, write mask
// 31..38, comparison 39..42, fail/depth-fail/pass ops 43..46/47..50/51..54.
// Raster: tag at 55, front-CCW at 56, cull mode at 57..58.
// This is not a standard D3D12 pipeline descriptor.
// V2 takes a bounded SVPSO002 descriptor pointer in R8.
.globl sysvoid_SvCreateExperimentalPipelineV2
sysvoid_SvCreateExperimentalPipelineV2:
    mov r10,[rsp+40]
    mov eax,165
    int 0x80
    ret
.globl sysvoid_SvCreateExperimentalPipeline
sysvoid_SvCreateExperimentalPipeline:
    mov r10,[rsp+40]
    mov eax,148
    int 0x80
    ret
// ID3D12Device::CreateRootSignature: single-node mask only.
create_root_signature:
    mov eax,edx
    mov rdx,r8
    mov r8,r9
    mov r9,[rsp+40]
    mov r10,[rsp+48]
    test eax,eax
    jz 2f
    xor r8d,r8d
2:
    mov eax,176
    int 0x80
    ret
create_graphics_pipeline:
    xor r10d,r10d
    mov eax,175
    int 0x80
    ret
set_pipeline:
    mov eax,149
    int 0x80
    ret
set_topology:
    mov eax,150
    int 0x80
    ret
.globl sysvoid_SvSetExperimentalDrawTarget
sysvoid_SvSetExperimentalDrawTarget:
    mov eax,151
    int 0x80
    ret
draw_instanced:
    mov r10d,[rsp+40]
    mov eax,152
    int 0x80
    ret
set_index_buffer:
    mov eax,153
    int 0x80
    ret
draw_indexed:
    // Pack StartIndexLocation and BaseVertexLocation into r9.
    mov r9d,r9d
    mov eax,[rsp+40]
    shl rax,32
    or r9,rax
    mov r10d,[rsp+48]
    mov eax,154
    int 0x80
    ret
create_rtv:
    mov eax,155
    int 0x80
    ret
set_render_targets:
    mov r10,[rsp+40]
    mov eax,156
    int 0x80
    ret
clear_rtv:
    mov r10,[rsp+40]
    mov eax,157
    int 0x80
    ret
set_vertex_buffers:
    mov eax,158
    int 0x80
    ret
set_viewports:
    mov eax,159
    int 0x80
    ret
set_scissors:
    mov eax,160
    int 0x80
    ret
create_dsv:
    mov eax,161
    int 0x80
    ret
clear_dsv:
    movd r9d,xmm3
    lea r10,[rsp+40]
    mov eax,162
    int 0x80
    ret
set_stencil_ref:
    mov eax,163
    int 0x80
    ret
set_blend_factor:
    mov eax,164
    int 0x80
    ret
unsupported:
    mov eax,0x80004001
    ret
.section .rdata,"dr"
.p2align 3
device:
    .quad device_table
fence:
    .quad fence_table
queue:
    .quad queue_table
allocator:
    .quad allocator_table
list:
    .quad list_table
buffer:
    .quad buffer_table
heap:
    .quad heap_table
buffer2:
    .quad buffer_table
root:
    .quad root_table
pipeline:
    .quad pipeline_table
depth_texture:
    .quad buffer_table
dsv_heap:
    .quad heap_table
buffer3:
    .quad buffer_table
srv_heap:
    .quad heap_table
sampler_heap:
    .quad heap_table
device_table:
    .quad query
    .quad addref
    .quad release
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad node_count
    .quad create_queue
    .quad create_allocator
    .quad create_graphics_pipeline
    .quad unsupported
    .quad create_list
    .quad unsupported
    .quad create_descriptor_heap
    .quad descriptor_increment
    .quad create_root_signature
    .quad create_cbv
    .quad create_srv
    .quad unsupported
    .quad create_rtv
    .quad create_dsv
    .quad create_sampler
    .quad unsupported
    .quad copy_descriptors_simple
    .quad unsupported
    .quad unsupported
    .quad create_buffer
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad create_fence
    .quad removed
    .quad get_copyable_footprints
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
fence_table:
    .quad query
    .quad addref
    .quad release
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad get_device
    .quad completed
    .quad event
    .quad signal
queue_table:
    .quad query
    .quad addref
    .quad release
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad get_device
    .quad unsupported_work
    .quad unsupported_work
    .quad execute_lists
    .quad unsupported_work
    .quad unsupported_work
    .quad unsupported_work
    .quad queue_signal
    .quad queue_wait
    .quad unsupported
    .quad unsupported
    .quad unsupported
allocator_table:
    .quad query
    .quad addref
    .quad release
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad get_device
    .quad reset_allocator
list_table:
.quad query
    .quad addref
    .quad release
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad get_device
    .quad list_type
    .quad close_list
    .quad reset_list
    .quad unsupported_work
    .quad draw_instanced
    .quad draw_indexed
    .quad unsupported_work
    .quad copy_buffer_region
    .quad copy_texture_region
    .quad unsupported_work
    .quad unsupported_work
    .quad unsupported_work
    .quad set_topology
    .quad set_viewports
    .quad set_scissors
    .quad set_blend_factor
    .quad set_stencil_ref
    .quad set_pipeline
    .quad resource_barrier
    .quad unsupported_work
    .quad set_descriptor_heaps
    .quad unsupported_work
    .quad set_graphics_root
    .quad unsupported_work
    .quad set_graphics_table
    .quad unsupported_work
    .quad set_graphics_constant
    .quad unsupported_work
    .quad unsupported_work
    .quad unsupported_work
    .quad set_graphics_cbv
    .quad unsupported_work
    .quad unsupported_work
    .quad unsupported_work
    .quad unsupported_work
    .quad set_index_buffer
    .quad set_vertex_buffers
    .quad unsupported_work
    .quad set_render_targets
    .quad clear_dsv
    .quad clear_rtv
    .quad unsupported_work
    .quad unsupported_work
    .quad unsupported_work
    .quad unsupported_work
    .quad unsupported_work
    .quad unsupported_work
    .quad unsupported_work
    .quad unsupported_work
    .quad unsupported_work
    .quad unsupported_work
    .quad unsupported_work
buffer_table:
    .quad query
    .quad addref
    .quad release
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad get_device
    .quad map_buffer
    .quad unmap_buffer
    .quad unsupported
    .quad gpu_va
    .quad unsupported
    .quad unsupported
    .quad heap_properties
heap_table:
    .quad query
    .quad addref
    .quad release
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad get_device
    .quad unsupported
    .quad cpu_descriptor_start
    .quad gpu_descriptor_start
root_table:
    .quad query
    .quad addref
    .quad release
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad get_device
pipeline_table:
    .quad query
    .quad addref
    .quad release
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad get_device
    .quad unsupported
"#);
