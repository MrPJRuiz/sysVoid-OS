#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_d3dview_entry
sysvoid_d3dview_entry:
    push rbx
    push rsi
    push r12
    sub rsp,448
    lea rcx,[rip+device_iid]
    lea rdx,[rsp+80]
    call qword ptr [rip+__imp_SvCreateExperimentalD3D12Device]
    test eax,eax
    jnz 9f
    mov rbx,[rsp+80]
    mov rcx,rbx
    lea rdx,[rip+properties]
    xor r8d,r8d
    lea r9,[rip+description]
    mov qword ptr [rsp+32],0
    mov qword ptr [rsp+40],0
    lea rax,[rip+resource_iid]
    mov [rsp+48],rax
    lea rax,[rsp+88]
    mov [rsp+56],rax
    mov rax,[rbx]
    call qword ptr [rax+216]
    test eax,eax
    jnz 9f
    mov rsi,[rsp+88]
    mov rcx,rsi
    mov rax,[rsi]
    call qword ptr [rax+88]
    test rax,rax
    jz 9f
    add rax,256
    mov [rsp+112],rax
    mov dword ptr [rsp+120],256
    mov dword ptr [rsp+124],0
    mov dword ptr [rsp+400],0x12345678
    mov rcx,rsi
    mov edx,256
    lea r8,[rsp+400]
    mov r9d,4
    call qword ptr [rip+__imp_SvWriteExperimentalBuffer]
    test eax,eax
    jnz 9f
    mov rcx,rbx
    xor edx,edx
    mov rax,[rbx]
    call qword ptr [rax+120]
    cmp eax,32
    jne 9f
    mov rcx,rbx
    lea rdx,[rip+heap_desc]
    lea r8,[rip+heap_iid]
    lea r9,[rsp+96]
    mov rax,[rbx]
    call qword ptr [rax+112]
    test eax,eax
    jnz 9f
    mov r12,[rsp+96]
    mov rcx,r12
    call qword ptr [rip+__imp_SvExperimentalDescriptorCount]
    cmp eax,4
    jne 9f
    mov rcx,r12
    call qword ptr [rip+__imp_SvExperimentalCpuDescriptorStart]
    test rax,rax
    jz 9f
    mov [rsp+104],rax
    mov rcx,rbx
    lea rdx,[rsp+112]
    mov r8,rax
    mov rax,[rbx]
    call qword ptr [rax+136]
    mov rcx,rbx
    mov edx,1
    mov r9,[rsp+104]
    lea r8,[r9+32]
    mov qword ptr [rsp+32],0
    mov rax,[rbx]
    call qword ptr [rax+192]
    mov rcx,r12
    mov rdx,[rsp+104]
    add rdx,32
    lea r8,[rsp+128]
    mov r9d,256
    call qword ptr [rip+__imp_SvReadExperimentalView]
    test eax,eax
    jnz 9f
    cmp dword ptr [rsp+128],0x12345678
    jne 9f
    mov ecx,4
1:
    cmp byte ptr [rsp+128+rcx],0
    jne 9f
    inc ecx
    cmp ecx,256
    jb 1b
    mov rcx,rsi
    mov rax,[rsi]
    call qword ptr [rax+16]
    test eax,eax
    jnz 9f
    mov rcx,r12
    mov rdx,[rsp+104]
    add rdx,32
    lea r8,[rsp+128]
    mov r9d,256
    call qword ptr [rip+__imp_SvReadExperimentalView]
    cmp eax,0x80070057
    jne 9f
    // Recreate the same object slot. Old views must not alias new storage.
    mov rcx,rbx
    lea rdx,[rip+properties]
    xor r8d,r8d
    lea r9,[rip+description]
    mov qword ptr [rsp+32],0
    mov qword ptr [rsp+40],0
    lea rax,[rip+resource_iid]
    mov [rsp+48],rax
    lea rax,[rsp+88]
    mov [rsp+56],rax
    mov rax,[rbx]
    call qword ptr [rax+216]
    test eax,eax
    jnz 9f
    mov rsi,[rsp+88]
    mov rcx,r12
    mov rdx,[rsp+104]
    add rdx,32
    lea r8,[rsp+128]
    mov r9d,256
    call qword ptr [rip+__imp_SvReadExperimentalView]
    cmp eax,0x80070057
    jne 9f
    // Invalid descriptor creation must latch device removal.
    mov rcx,rbx
    lea rdx,[rsp+112]
    mov r8,[rsp+104]
    mov rax,[rbx]
    call qword ptr [rax+136]
    mov rcx,rbx
    mov rax,[rbx]
    call qword ptr [rax+296]
    cmp eax,0x887a0005
    jne 9f
    mov rcx,r12
    mov rax,[r12]
    call qword ptr [rax+16]
    test eax,eax
    jnz 9f
    mov rcx,rsi
    mov rax,[rsi]
    call qword ptr [rax+16]
    test eax,eax
    jnz 9f
    mov rcx,rbx
    mov rax,[rbx]
    call qword ptr [rax+16]
    test eax,eax
    jnz 9f
    call qword ptr [rip+__imp_GetCurrentProcessId]
    mov ecx,eax
    call qword ptr [rip+__imp_ExitProcess]
    ud2
9:
    mov ecx,0xde59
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
heap_iid:
    .byte 0x1d,0x47,0xfb,0x8e,0x6c,0x61,0x49,0x4f,0x90,0xf7,0x12,0x7b,0xb7,0x63,0xfa,0x51
"#);
