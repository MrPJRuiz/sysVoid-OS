#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_d3d12_entry
sysvoid_d3d12_entry:
    sub rsp,56
    mov qword ptr [rsp+40],123
    xor ecx,ecx
    mov edx,0xc000
    lea r8,[rip+device_iid]
    lea r9,[rsp+40]
    call qword ptr [rip+__imp_D3D12CreateDevice]
    cmp eax,0x887a0004
    jne 9f
    cmp qword ptr [rsp+40],0
    jne 9f
    xor ecx,ecx
    mov edx,0xb000
    lea r8,[rip+device_iid]
    xor r9d,r9d
    call qword ptr [rip+__imp_D3D12CreateDevice]
    cmp eax,0x887a0004
    jne 9f
    call qword ptr [rip+__imp_GetCurrentProcessId]
    mov ecx,eax
    call qword ptr [rip+__imp_ExitProcess]
    ud2
9:
    mov ecx,0xdead
    call qword ptr [rip+__imp_ExitProcess]
    ud2
.section .rdata,"dr"
.p2align 3
device_iid:
    .byte 0xf1,0x19,0x98,0x18,0xb6,0x1d,0x57,0x4b,0xbe,0x54,0x18,0x21,0x33,0x9b,0x85,0xf7
"#);
