#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_d3dshader_entry
sysvoid_d3dshader_entry:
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
    // Copy original shader into writable user stack, then create private PSO.
    lea rsi,[rip+shader_bytes]
    lea rdi,[rsp+384]
    mov ecx,shader_end-shader_bytes
    rep movsb
    mov rax,0x3130524448535653
    mov [rsp+136],rax
    lea rax,[rsp+384]
    mov [rsp+144],rax
    mov qword ptr [rsp+152],shader_end-shader_bytes
    mov [rsp+160],rax
    mov qword ptr [rsp+168],shader_end-shader_bytes
    mov rcx,rbx
    lea rdx,[rsp+136]
    lea r8,[rip+pso_iid]
    lea r9,[rsp+120]
    xor r10d,r10d
    mov eax,171
    int 0x80
    test eax,eax
    jnz fail
    mov r15,[rsp+120]
    mov qword ptr [rsp+384],0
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
    // Each task submits a different blue uniform; check all RGBA pixels.
    call qword ptr [rip+__imp_GetCurrentProcessId]
    and eax,1
    mov [rsp+180],eax
    lea rsi,[rip+registers]
    lea rdi,[rsp+240]
    mov ecx,80
    rep movsb
    cmp dword ptr [rsp+180],0
    je record
    mov dword ptr [rsp+312],0x3f000000
record:
    mov rcx,r13
    mov rdx,r14
    lea r8,[rsp+240]
    mov r9,r15
    xor r10d,r10d
    mov eax,172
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
    cmp edi,4
    jb check
    cmp ecx,4
    jb check
    lea edx,[rdi+rcx]
    cmp edx,27
    ja check
    lea eax,[rcx+8]
    imul eax,eax,255
    add eax,16
    shr eax,5
    lea edx,[rdi+4]
    imul edx,edx,255
    add edx,16
    shr edx,5
    shl edx,8
    or eax,edx
    or eax,0x40400000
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
    mov ecx,0xde69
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
    .float -0.875,0.875,0.0,1.0
    .float 0.375,0.875,0.0,1.0
    .float -0.875,-0.375,0.0,1.0
    .float 0.125,-0.125,0.0,0.0
    .float 0.25,0.125,0.25,0.25
shader_bytes:
    .byte 66,67,192,222,33,12,0,0,14,0,0,0,11,130,32,17,3,0,0,0,4,0,0,0,11,130,97,3,48,70,32,128,85,4,16,4,1,0,0,0,67,6,1,0,194,48,0,0,3,0,0,0,11,130,96,194,32,4,192,148,32,0,0,0,0,0,0,0
shader_end:
"#);
