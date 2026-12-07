#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_d3dblend_entry
sysvoid_d3dblend_entry:
    push rbx
    push rsi
    push r12
    push r13
    push r14
    push r15
    push rdi
    sub rsp,512
    lea rcx,[rip+device_iid]
    lea rdx,[rsp+64]
    call qword ptr [rip+__imp_SvCreateExperimentalD3D12Device]
    cmp eax,0
    jne fail_1
    mov rbx,[rsp+64]
    mov qword ptr [rsp+96],0
    mov qword ptr [rsp+104],0
    mov rcx,rbx
    lea rdx,[rsp+96]
    lea r8,[rip+queue_iid]
    lea r9,[rsp+72]
    mov rax,[rbx]
    call qword ptr [rax+64]
    cmp eax,0
    jne fail_2
    mov rsi,[rsp+72]
    mov rcx,rbx
    xor edx,edx
    lea r8,[rip+alloc_iid]
    lea r9,[rsp+80]
    mov rax,[rbx]
    call qword ptr [rax+72]
    cmp eax,0
    jne fail_3
    mov r12,[rsp+80]
    mov rcx,rbx
    xor edx,edx
    xor r8d,r8d
    mov r9,r12
    mov qword ptr [rsp+32],0
    lea rax,[rip+list_iid]
    mov [rsp+40],rax
    lea rax,[rsp+88]
    mov [rsp+48],rax
    mov rax,[rbx]
    call qword ptr [rax+96]
    cmp eax,0
    jne fail_4
    mov r13,[rsp+88]
    mov rcx,rbx
    lea rdx,[rip+properties]
    xor r8d,r8d
    lea r9,[rip+description]
    mov qword ptr [rsp+32],0
    mov qword ptr [rsp+40],0
    lea rax,[rip+resource_iid]
    mov [rsp+48],rax
    lea rax,[rsp+112]
    mov [rsp+56],rax
    mov rax,[rbx]
    call qword ptr [rax+216]
    cmp eax,0
    jne fail_5
    mov r14,[rsp+112]
    mov rcx,rbx
    lea rdx,[rip+root_blob]
    mov r8d,16
    lea r9,[rip+root_iid]
    lea rax,[rsp+120]
    mov [rsp+32],rax
    call qword ptr [rip+__imp_SvCreateExperimentalRootSignature]
    test eax,eax
    jnz fail
    mov r15,[rsp+120]
    mov rcx,r14
    mov rax,[r14]
    call qword ptr [rax+88]
    mov [rsp+128],rax
    // Create a second buffer for the private 32x32 COLORREF image.
    mov rcx,rbx
    lea rdx,[rip+properties]
    xor r8d,r8d
    lea r9,[rip+target_desc]
    mov qword ptr [rsp+32],0
    mov qword ptr [rsp+40],0
    lea rax,[rip+resource_iid]
    mov [rsp+48],rax
    lea rax,[rsp+136]
    mov [rsp+56],rax
    mov rax,[rbx]
    call qword ptr [rax+216]
    test eax,eax
    jnz fail
    mov rcx,rbx
    mov rdx,r15
    mov r8d,0x304
    lea r9,[rip+pso_iid]
    lea rax,[rsp+144]
    mov [rsp+32],rax
    call qword ptr [rip+__imp_SvCreateExperimentalPipeline]
    test eax,eax
    jnz fail
    mov rcx,r14
    mov edx,256
    lea r8,[rip+vertices]
    mov r9d,12
    call qword ptr [rip+__imp_SvWriteExperimentalBuffer]
    test eax,eax
    jnz fail
    mov rcx,r13
    mov rdx,r15
    mov rax,[r13]
    call qword ptr [rax+240]
    mov rcx,r13
    xor edx,edx
    mov r8,[rsp+128]
    mov rax,[r13]
    call qword ptr [rax+304]
    mov rcx,r13
    mov edx,1
    mov r8d,0xff
    xor r9d,r9d
    mov rax,[r13]
    call qword ptr [rax+272]
    mov rcx,r13
    mov rdx,[rsp+144]
    mov rax,[r13]
    call qword ptr [rax+200]
    mov rcx,r13
    mov edx,4
    mov rax,[r13]
    call qword ptr [rax+160]
    // Create a CPU-only RTV heap and a default view of the texture.
    mov rcx,rbx
    lea rdx,[rip+rtv_heap_desc]
    lea r8,[rip+heap_iid]
    lea r9,[rsp+152]
    mov rax,[rbx]
    call qword ptr [rax+112]
    test eax,eax
    jnz fail
    mov rcx,[rsp+152]
    call qword ptr [rip+__imp_SvExperimentalCpuDescriptorStart]
    mov [rsp+160],rax
    mov r9,rax
    mov rcx,rbx
    mov rdx,[rsp+136]
    xor r8d,r8d
    mov rax,[rbx]
    call qword ptr [rax+160]
    // Transition COMMON -> RENDER_TARGET.
    mov qword ptr [rsp+320],0
    mov rax,[rsp+136]
    mov [rsp+328],rax
    mov dword ptr [rsp+336],-1
    mov dword ptr [rsp+340],0
    mov dword ptr [rsp+344],4
    mov dword ptr [rsp+348],0
    mov rcx,r13
    mov edx,1
    lea r8,[rsp+320]
    mov rax,[r13]
    call qword ptr [rax+208]
    mov rcx,r13
    mov edx,1
    lea r8,[rsp+160]
    xor r9d,r9d
    mov qword ptr [rsp+32],0
    mov rax,[r13]
    call qword ptr [rax+368]
    mov rcx,r13
    mov rdx,[rsp+160]
    lea r8,[rip+clear_color]
    xor r9d,r9d
    mov qword ptr [rsp+32],0
    mov rax,[r13]
    call qword ptr [rax+384]
    // Bind vertices at a different offset from the root CBV.
    mov rax,[rsp+128]
    add rax,256
    mov [rsp+168],rax
    mov dword ptr [rsp+176],12
    mov dword ptr [rsp+180],4
    mov rcx,r13
    xor edx,edx
    mov r8d,1
    lea r9,[rsp+168]
    mov rax,[r13]
    call qword ptr [rax+352]
    mov rcx,r13
    lea rdx,[rip+factor1]
    mov rax,[r13]
    call qword ptr [rax+184]
    mov rcx,r13
    mov edx,3
    mov r8d,1
    xor r9d,r9d
    mov qword ptr [rsp+32],0
    mov rax,[r13]
    call qword ptr [rax+96]
    mov rcx,r13
    mov edx,1
    mov r8d,0xff00
    xor r9d,r9d
    mov rax,[r13]
    call qword ptr [rax+272]
    mov rcx,r13
    lea rdx,[rip+factor2]
    mov rax,[r13]
    call qword ptr [rax+184]
    mov rcx,r13
    mov edx,3
    mov r8d,1
    xor r9d,r9d
    mov qword ptr [rsp+32],0
    mov rax,[r13]
    call qword ptr [rax+96]
    // Change dynamic state again; recorded factors must remain immutable.
    mov rcx,r13
    xor edx,edx
    mov rax,[r13]
    call qword ptr [rax+184]
    mov rcx,r13
    mov rax,[r13]
    call qword ptr [rax+72]
    test eax,eax
    jnz fail
    mov rcx,rsi
    mov edx,1
    lea r8,[rsp+88]
    mov rax,[rsi]
    call qword ptr [rax+80]
    mov rcx,rbx
    mov rax,[rbx]
    call qword ptr [rax+296]
    test eax,eax
    jnz fail
    // Independently check all 1024 pixels via 32 bounded row reads.
    xor edi,edi
row_loop:
    mov rcx,[rsp+136]
    mov edx,edi
    shl edx,7
    lea r8,[rsp+192]
    mov r9d,128
    call qword ptr [rip+__imp_SvReadExperimentalBuffer]
    test eax,eax
    jnz fail
    xor ecx,ecx
pixel_loop:
    mov eax,0xffff0000
    cmp edi,4
    jb pixel_check
    cmp ecx,4
    jb pixel_check
    lea edx,[rdi+rcx]
    cmp edx,27
    ja pixel_check
    mov eax,0xffffff40
pixel_check:
    cmp [rsp+192+rcx*4],eax
    jne fail
    inc ecx
    cmp ecx,32
    jb pixel_loop
    inc edi
    cmp edi,32
    jb row_loop
    // Indexed mesh: reuse the allocator/list, with depth disabled.
    mov rcx,r12
    mov rax,[r12]
    call qword ptr [rax+64]
    test eax,eax
    jnz fail
    mov rcx,r13
    mov rdx,r12
    xor r8d,r8d
    mov rax,[r13]
    call qword ptr [rax+80]
    test eax,eax
    jnz fail
    mov rcx,r14
    mov edx,256
    lea r8,[rip+mesh_vertices]
    mov r9d,16
    call qword ptr [rip+__imp_SvWriteExperimentalBuffer]
    test eax,eax
    jnz fail
    mov rcx,r14
    mov edx,288
    lea r8,[rip+mesh_indices]
    mov r9d,12
    call qword ptr [rip+__imp_SvWriteExperimentalBuffer]
    test eax,eax
    jnz fail
    mov rcx,r13
    mov rdx,r15
    mov rax,[r13]
    call qword ptr [rax+240]
    mov rcx,r13
    xor edx,edx
    mov r8,[rsp+128]
    mov rax,[r13]
    call qword ptr [rax+304]
    mov rcx,r13
    mov edx,1
    mov r8d,0xff
    xor r9d,r9d
    mov rax,[r13]
    call qword ptr [rax+272]
    mov rcx,r13
    mov rdx,[rsp+144]
    mov rax,[r13]
    call qword ptr [rax+200]
    mov rcx,r13
    mov edx,4
    mov rax,[r13]
    call qword ptr [rax+160]
    mov rcx,r13
    mov edx,1
    lea r8,[rsp+160]
    xor r9d,r9d
    mov qword ptr [rsp+32],0
    mov rax,[r13]
    call qword ptr [rax+368]
    mov rcx,r13
    mov rdx,[rsp+160]
    lea r8,[rip+clear_color]
    xor r9d,r9d
    mov qword ptr [rsp+32],0
    mov rax,[r13]
    call qword ptr [rax+384]
    mov dword ptr [rsp+176],16
    mov rcx,r13
    xor edx,edx
    mov r8d,1
    lea r9,[rsp+168]
    mov rax,[r13]
    call qword ptr [rax+352]
    mov rax,[rsp+128]
    add rax,288
    mov [rsp+352],rax
    mov dword ptr [rsp+360],12
    mov dword ptr [rsp+364],57
    mov rcx,r13
    lea rdx,[rsp+352]
    mov rax,[r13]
    call qword ptr [rax+344]
    mov rcx,r13
    lea rdx,[rip+factor1]
    mov rax,[r13]
    call qword ptr [rax+184]
    mov rcx,r13
    mov edx,6
    mov r8d,1
    xor r9d,r9d
    mov qword ptr [rsp+32],0
    mov qword ptr [rsp+40],0
    mov rax,[r13]
    call qword ptr [rax+104]
    mov rcx,r13
    mov rax,[r13]
    call qword ptr [rax+72]
    test eax,eax
    jnz fail
    mov rcx,rsi
    mov edx,1
    lea r8,[rsp+88]
    mov rax,[rsi]
    call qword ptr [rax+80]
    mov rcx,rbx
    mov rax,[rbx]
    call qword ptr [rax+296]
    test eax,eax
    jnz fail
    xor edi,edi
mesh_row:
    mov rcx,[rsp+136]
    mov edx,edi
    shl edx,7
    lea r8,[rsp+192]
    mov r9d,128
    call qword ptr [rip+__imp_SvReadExperimentalBuffer]
    test eax,eax
    jnz fail
    xor ecx,ecx
mesh_pixel:
    mov eax,0xffff0000
    cmp edi,4
    jb mesh_check
    cmp ecx,4
    jb mesh_check
    cmp edi,24
    jae mesh_check
    cmp ecx,24
    jae mesh_check
    mov eax,0xffff0080
mesh_check:
    cmp [rsp+192+rcx*4],eax
    jne fail
    inc ecx
    cmp ecx,32
    jb mesh_pixel
    inc edi
    cmp edi,32
    jb mesh_row
    // Indexed overlap: reuse the allocator/list, with depth disabled.
    mov rcx,r12
    mov rax,[r12]
    call qword ptr [rax+64]
    test eax,eax
    jnz fail
    mov rcx,r13
    mov rdx,r12
    xor r8d,r8d
    mov rax,[r13]
    call qword ptr [rax+80]
    test eax,eax
    jnz fail
    mov rcx,r14
    mov edx,256
    lea r8,[rip+mesh_vertices]
    mov r9d,16
    call qword ptr [rip+__imp_SvWriteExperimentalBuffer]
    test eax,eax
    jnz fail
    mov rcx,r14
    mov edx,288
    lea r8,[rip+overlap_indices]
    mov r9d,12
    call qword ptr [rip+__imp_SvWriteExperimentalBuffer]
    test eax,eax
    jnz fail
    mov rcx,r13
    mov rdx,r15
    mov rax,[r13]
    call qword ptr [rax+240]
    mov rcx,r13
    xor edx,edx
    mov r8,[rsp+128]
    mov rax,[r13]
    call qword ptr [rax+304]
    mov rcx,r13
    mov edx,1
    mov r8d,0xff
    xor r9d,r9d
    mov rax,[r13]
    call qword ptr [rax+272]
    mov rcx,r13
    mov rdx,[rsp+144]
    mov rax,[r13]
    call qword ptr [rax+200]
    mov rcx,r13
    mov edx,4
    mov rax,[r13]
    call qword ptr [rax+160]
    mov rcx,r13
    mov edx,1
    lea r8,[rsp+160]
    xor r9d,r9d
    mov qword ptr [rsp+32],0
    mov rax,[r13]
    call qword ptr [rax+368]
    mov rcx,r13
    mov rdx,[rsp+160]
    lea r8,[rip+clear_color]
    xor r9d,r9d
    mov qword ptr [rsp+32],0
    mov rax,[r13]
    call qword ptr [rax+384]
    mov dword ptr [rsp+176],16
    mov rcx,r13
    xor edx,edx
    mov r8d,1
    lea r9,[rsp+168]
    mov rax,[r13]
    call qword ptr [rax+352]
    mov rax,[rsp+128]
    add rax,288
    mov [rsp+352],rax
    mov dword ptr [rsp+360],12
    mov dword ptr [rsp+364],57
    mov rcx,r13
    lea rdx,[rsp+352]
    mov rax,[r13]
    call qword ptr [rax+344]
    mov rcx,r13
    lea rdx,[rip+factor1]
    mov rax,[r13]
    call qword ptr [rax+184]
    mov rcx,r13
    mov edx,6
    mov r8d,1
    xor r9d,r9d
    mov qword ptr [rsp+32],0
    mov qword ptr [rsp+40],0
    mov rax,[r13]
    call qword ptr [rax+104]
    mov rcx,r13
    mov rax,[r13]
    call qword ptr [rax+72]
    test eax,eax
    jnz fail
    mov rcx,rsi
    mov edx,1
    lea r8,[rsp+88]
    mov rax,[rsi]
    call qword ptr [rax+80]
    mov rcx,rbx
    mov rax,[rbx]
    call qword ptr [rax+296]
    test eax,eax
    jnz fail
    xor edi,edi
overlap_row:
    mov rcx,[rsp+136]
    mov edx,edi
    shl edx,7
    lea r8,[rsp+192]
    mov r9d,128
    call qword ptr [rip+__imp_SvReadExperimentalBuffer]
    test eax,eax
    jnz fail
    xor ecx,ecx
overlap_pixel:
    mov eax,0xffff0000
    cmp edi,4
    jb overlap_check
    cmp ecx,4
    jb overlap_check
    lea edx,[rdi+rcx]
    cmp edx,27
    jae overlap_check
    mov eax,0xffff00c0
overlap_check:
    cmp [rsp+192+rcx*4],eax
    jne fail
    inc ecx
    cmp ecx,32
    jb overlap_pixel
    inc edi
    cmp edi,32
    jb overlap_row
    // A stale released pipeline must reject resubmission.
    mov rcx,[rsp+144]
    mov rax,[rcx]
    call qword ptr [rax+16]
    test eax,eax
    jnz fail
    mov rcx,rsi
    mov edx,1
    lea r8,[rsp+88]
    mov rax,[rsi]
    call qword ptr [rax+80]
    mov rcx,rbx
    mov rax,[rbx]
    call qword ptr [rax+296]
    cmp eax,0x887a0005
    jne fail
    mov rcx,[rsp+152]
    mov rax,[rcx]
    call qword ptr [rax+16]
    test eax,eax
    jnz fail
    mov rcx,[rsp+136]
    mov rax,[rcx]
    call qword ptr [rax+16]
    test eax,eax
    jnz fail
    mov rcx,r14
    mov rax,[r14]
    call qword ptr [rax+16]
    test eax,eax
    jnz fail
    mov rcx,r15
    mov rax,[r15]
    call qword ptr [rax+16]
    test eax,eax
    jnz fail
    mov rcx,r13
    mov rax,[r13]
    call qword ptr [rax+16]
    test eax,eax
    jnz fail
    mov rcx,r12
    mov rax,[r12]
    call qword ptr [rax+16]
    test eax,eax
    jnz fail
    mov rcx,rsi
    mov rax,[rsi]
    call qword ptr [rax+16]
    test eax,eax
    jnz fail
    mov rcx,rbx
    mov rax,[rbx]
    call qword ptr [rax+16]
    test eax,eax
    jnz fail
    call qword ptr [rip+__imp_GetCurrentProcessId]
    mov ecx,eax
    call qword ptr [rip+__imp_ExitProcess]
    ud2
fail_1:
fail_2:
fail_3:
fail_4:
fail_5:
fail:
    mov ecx,0xde5d
    call qword ptr [rip+__imp_ExitProcess]
    ud2
.section .rdata,"dr"
.p2align 3
properties:
    .long 1,0,0,1,1
.p2align 3
description:
    .long 1,0
    .quad 0,512
    .long 1
    .short 1,1
    .long 0,1,0,1,0,0
heap_desc:
    .long 0,4,0,0
device_iid:
    .byte 0xf1,0x19,0x98,0x18,0xb6,0x1d,0x57,0x4b,0xbe,0x54,0x18,0x21,0x33,0x9b,0x85,0xf7
resource_iid:
    .byte 0xbe,0x42,0x64,0x69,0x2e,0xa7,0x59,0x40,0xbc,0x79,0x5b,0x5c,0x98,0x04,0x0f,0xad
queue_iid:
    .byte 0xa6,0x70,0xc8,0x0e,0x7e,0x5d,0x22,0x4c,0x8c,0xfc,0x5b,0xaa,0xe0,0x76,0x16,0xed
alloc_iid:
    .byte 0xe4,0xde,0x02,0x61,0x59,0xaf,0x09,0x4b,0xb9,0x99,0xb4,0x4d,0x73,0xf0,0x9b,0x24
list_iid:
    .byte 0x0f,0x0d,0x16,0x5b,0x1b,0xac,0x85,0x41,0x8b,0xa8,0xb3,0xae,0x42,0xa5,0xa4,0x55
root_iid:
    .byte 0x66,0x6b,0x4a,0xc5,0xdf,0x72,0xe8,0x4e,0x8b,0xe5,0xa9,0x46,0xa1,0x42,0x92,0x14
root_blob:
    .ascii "SVROOT01"
    .byte 2,1,2,0,0,0,0,0
pso_iid:
    .byte 0xf3,0x30,0x5a,0x76,0x24,0xf6,0x6f,0x4c,0xa8,0x28,0xac,0xe9,0x48,0x62,0x24,0x45
.p2align 3
target_desc:
    .long 3,0
    .quad 0,32
    .long 32
    .short 1,1
    .long 28,1,0,0,1,0
rtv_heap_desc:
    .long 2,1,0,0
heap_iid:
    .byte 0x1d,0x47,0xfb,0x8e,0x6c,0x61,0x49,0x4f,0x90,0xf7,0x12,0x7b,0xb7,0x63,0xfa,0x51
clear_color:
    .long 0,0,0x3f800000,0x3f800000
vertices:
    .byte 4,4,0,0,24,4,0,0,4,24,0,0
mesh_vertices:
    .byte 4,4,255,255,24,4,255,255,4,24,255,255,24,24,255,255
mesh_indices:
    .short 0,1,2,2,1,3
overlap_indices:
    .short 0,1,2,0,1,2
factor1:
    .long 0x3f000000,0x3f000000,0x3f000000,0x3f000000
factor2:
    .long 0x3f000000,0x3f800000,0,0x3f800000
"#);
