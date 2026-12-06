#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_d3dobjects_entry
sysvoid_d3dobjects_entry:
    push rbx
    push rsi
    push r12
    sub rsp,96
    // Standard constructor must still refuse unsupported feature levels.
    xor ecx,ecx
    mov edx,0xc000
    lea r8,[rip+device_iid]
    lea r9,[rsp+48]
    call qword ptr [rip+__imp_D3D12CreateDevice]
    cmp eax,0x887a0004
    jne 9f
    cmp qword ptr [rsp+48],0
    jne 9f
    lea rcx,[rip+device_iid]
    lea rdx,[rsp+48]
    call qword ptr [rip+__imp_SvCreateExperimentalD3D12Device]
    test eax,eax
    jnz 9f
    mov rbx,[rsp+48]
    test rbx,rbx
    jz 9f
    mov rax,[rbx]
    mov rcx,rbx
    call qword ptr [rax+56]
    cmp eax,1
    jne 9f
    mov rax,[rbx]
    mov rcx,rbx
    call qword ptr [rax+296]
    test eax,eax
    jnz 9f
    // CheckFeatureSupport remains explicitly unsupported.
    mov rax,[rbx]
    mov rcx,rbx
    xor edx,edx
    xor r8d,r8d
    xor r9d,r9d
    call qword ptr [rax+104]
    cmp eax,0x80004001
    jne 9f
    mov rax,[rbx]
    mov rcx,rbx
    mov edx,7
    mov r8d,1
    lea r9,[rip+fence_iid]
    lea r12,[rsp+56]
    mov [rsp+32],r12
    call qword ptr [rax+288]
    cmp eax,0x80070057
    jne 9f
    cmp qword ptr [rsp+56],0
    jne 9f
    mov rax,[rbx]
    mov rcx,rbx
    mov edx,7
    xor r8d,r8d
    lea r9,[rip+fence_iid]
    mov [rsp+32],r12
    call qword ptr [rax+288]
    test eax,eax
    jnz 9f
    mov rsi,[rsp+56]
    test rsi,rsi
    jz 9f
    mov rax,[rsi]
    mov rcx,rsi
    call qword ptr [rax+64]
    cmp rax,7
    jne 9f
    mov rax,[rsi]
    mov rcx,rsi
    mov edx,12
    call qword ptr [rax+80]
    test eax,eax
    jnz 9f
    mov rax,[rsi]
    mov rcx,rsi
    mov edx,3
    call qword ptr [rax+80]
    test eax,eax
    jnz 9f
    mov rax,[rsi]
    mov rcx,rsi
    call qword ptr [rax+64]
    cmp rax,3
    jne 9f
    mov rax,[rsi]
    mov rcx,rsi
    mov edx,3
    xor r8d,r8d
    call qword ptr [rax+72]
    test eax,eax
    jnz 9f
    mov rax,[rsi]
    mov rcx,rsi
    mov edx,4
    xor r8d,r8d
    call qword ptr [rax+72]
    cmp eax,0x80004001
    jne 9f
    // Child keeps the device alive after the external device release.
    mov rax,[rbx]
    mov rcx,rbx
    call qword ptr [rax+16]
    cmp eax,1
    jne 9f
    mov rax,[rsi]
    mov rcx,rsi
    lea rdx,[rip+device_iid]
    lea r8,[rsp+64]
    call qword ptr [rax+56]
    test eax,eax
    jnz 9f
    cmp [rsp+64],rbx
    jne 9f
    mov rax,[rbx]
    mov rcx,rbx
    call qword ptr [rax+16]
    cmp eax,1
    jne 9f
    mov rax,[rsi]
    mov rcx,rsi
    lea rdx,[rip+unknown_iid]
    lea r8,[rsp+64]
    call qword ptr [rax]
    test eax,eax
    jnz 9f
    cmp [rsp+64],rsi
    jne 9f
    mov rax,[rsi]
    mov rcx,rsi
    call qword ptr [rax+16]
    cmp eax,1
    jne 9f
    mov rax,[rsi]
    mov rcx,rsi
    call qword ptr [rax+16]
    test eax,eax
    jnz 9f
    // Test-only stale pointer fails closed; not a public COM guarantee.
    mov rax,[rsi]
    mov rcx,rsi
    call qword ptr [rax+64]
    cmp rax,-1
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
fence_iid:
    .byte 0xcf,0x3d,0x75,0x0a,0xd8,0xc4,0x91,0x4b,0xad,0xf6,0xbe,0x5a,0x60,0xd9,0x5a,0x76
unknown_iid:
    .byte 0,0,0,0,0,0,0,0,0xc0,0,0,0,0,0,0,0x46
"#);
