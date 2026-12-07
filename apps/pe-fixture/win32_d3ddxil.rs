#![no_std]
use core::arch::global_asm;
global_asm!(concat!(r#"
.text
.globl sysvoid_d3ddxil_entry
sysvoid_d3ddxil_entry:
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
    jne fail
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
    jne fail
    mov rsi,[rsp+72]
    mov rcx,rbx
    xor edx,edx
    lea r8,[rip+alloc_iid]
    lea r9,[rsp+80]
    mov rax,[rbx]
    call qword ptr [rax+72]
    cmp eax,0
    jne fail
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
    jne fail
    mov r13,[rsp+88]
    mov rcx,rbx
    lea rdx,[rip+properties]
    xor r8d,r8d
    lea r9,[rip+target_desc]
    mov qword ptr [rsp+32],0
    mov qword ptr [rsp+40],0
    lea rax,[rip+resource_iid]
    mov [rsp+48],rax
    lea rax,[rsp+112]
    mov [rsp+56],rax
    mov rax,[rbx]
    call qword ptr [rax+216]
    test eax,eax
    jnz fail
    mov r14,[rsp+112]
    // Exercise the actual public CreateRootSignature Win64 vtable thunk.
    // Each isolated process uses a different DXC root signature version.
    call qword ptr [rip+__imp_GetCurrentProcessId]
    test eax,1
    jz root11
    lea r8,[rip+root10_bytes]
    lea r9,[rip+root10_end]
    jmp root_create
root11:
    lea r8,[rip+root11_bytes]
    lea r9,[rip+root11_end]
root_create:
    sub r9,r8
    mov rcx,rbx
    xor edx,edx
    lea rax,[rip+root_iid]
    mov [rsp+32],rax
    lea rax,[rsp+184]
    mov [rsp+40],rax
    mov rax,[rbx]
    call qword ptr [rax+128]
    test eax,eax
    jnz fail
    mov rcx,[rsp+184]
    mov rax,[rcx]
    call qword ptr [rax+16]
    test eax,eax
    jnz fail
    // Create a bounded standard DXIL pipeline from read-only embedded DXC blobs.
    mov rax,0x31304c4958445653
    mov [rsp+136],rax
    lea rax,[rip+vertex_bytes]
    mov [rsp+144],rax
    lea rdx,[rip+vertex_end]
    sub rdx,rax
    mov [rsp+152],rdx
    lea rax,[rip+pixel_bytes]
    mov [rsp+160],rax
    lea rdx,[rip+pixel_end]
    sub rdx,rax
    mov [rsp+168],rdx
    mov rcx,rbx
    lea rdx,[rsp+136]
    lea r8,[rip+pso_iid]
    lea r9,[rsp+120]
    xor r10d,r10d
    mov eax,173
    int 0x80
    test eax,eax
    jnz fail
    mov r15,[rsp+120]
    // Transition COMMON -> RENDER_TARGET.
    mov qword ptr [rsp+320],0
    mov [rsp+328],r14
    mov dword ptr [rsp+336],-1
    mov dword ptr [rsp+340],0
    mov dword ptr [rsp+344],4
    mov dword ptr [rsp+348],0
    mov rcx,r13
    mov edx,1
    lea r8,[rsp+320]
    mov rax,[r13]
    call qword ptr [rax+208]
    // Give each isolated task a different constant clip-space depth.
    call qword ptr [rip+__imp_GetCurrentProcessId]
    and eax,1
    mov [rsp+180],eax
    lea rsi,[rip+registers]
    lea rdi,[rsp+240]
    mov ecx,48
    rep movsb
    cmp dword ptr [rsp+180],0
    je record
    mov dword ptr [rsp+248],0x3f000000
    mov dword ptr [rsp+264],0x3f000000
    mov dword ptr [rsp+280],0x3f000000
record:
    mov rcx,r13
    mov rdx,r14
    lea r8,[rsp+240]
    mov r9,r15
    xor r10d,r10d
    mov eax,174
    int 0x80
    test eax,eax
    jnz fail
    mov dword ptr [rsp+240],0x7f800000
    mov rcx,r13
    mov rax,[r13]
    call qword ptr [rax+72]
    test eax,eax
    jnz fail
    mov rsi,[rsp+72]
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
row:
    mov rcx,r14
    mov edx,edi
    shl edx,7
    lea r8,[rsp+192]
    mov r9d,128
    call qword ptr [rip+__imp_SvReadExperimentalBuffer]
    test eax,eax
    jnz fail
    xor ecx,ecx
pixel:
    xor eax,eax
    lea edx,[rdi+rcx]
    cmp edx,15
    jae check
    mov eax,0xff40ffff
    test edi,edi
    jne green
    mov al,128
green:
    test ecx,ecx
    jne blue
    and eax,0xffff00ff
    or eax,0x8000
blue:
    cmp dword ptr [rsp+180],0
    je check
    xor eax,0x00c00000
check:
    cmp [rsp+192+rcx*4],eax
    jne fail
    inc ecx
    cmp ecx,32
    jb pixel
    inc edi
    cmp edi,32
    jb row
    mov rcx,r15
    mov rax,[r15]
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
    // Task-exit cleanup also reclaims the remaining resource and objects.
    call qword ptr [rip+__imp_GetCurrentProcessId]
    mov ecx,eax
    call qword ptr [rip+__imp_ExitProcess]
    ud2
fail:
    mov ecx,0xde6a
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
pso_iid:
    .byte 0xf3,0x30,0x5a,0x76,0x24,0xf6,0x6f,0x4c,0xa8,0x28,0xac,0xe9,0x48,0x62,0x24,0x45
.p2align 3
target_desc:
    .long 3,0
    .quad 0,32
    .long 32
    .short 1,1
    .long 28,1,0,0,1,0
registers:
    .float -1.0,1.0,0.25,1.0
    .float 0.0,1.0,0.25,1.0
    .float -1.0,0.0,0.25,1.0
.p2align 3
vertex_bytes:
"#, ".incbin \"", env!("SYSVOID_DXIL_VERTEX_FIXTURE"), "\"\n", r#"
vertex_end:
.p2align 3
pixel_bytes:
"#, ".incbin \"", env!("SYSVOID_DXIL_PIXEL_FIXTURE"), "\"\n", r#"
pixel_end:
.p2align 3
root10_bytes:
"#, ".incbin \"", env!("SYSVOID_DXIL_ROOT10_FIXTURE"), "\"\n", r#"
root10_end:
.p2align 3
root11_bytes:
"#, ".incbin \"", env!("SYSVOID_DXIL_ROOT11_FIXTURE"), "\"\n", r#"
root11_end:
"#));
