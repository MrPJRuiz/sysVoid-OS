#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_dxgi_entry
sysvoid_dxgi_entry:
    push rbx
    push rsi
    push r12
    sub rsp,416
    lea rcx,[rip+factory_iid]
    lea rdx,[rsp+40]
    call qword ptr [rip+__imp_CreateDXGIFactory1]
    test eax,eax
    jnz 9f
    mov rbx,[rsp+40]
    test rbx,rbx
    jz 9f
    mov rax,[rbx]
    mov rcx,rbx
    call qword ptr [rax+104]
    cmp eax,1
    jne 9f
    mov rax,[rbx]
    mov rcx,rbx
    lea rdx,[rip+unknown_iid]
    lea r8,[rsp+48]
    call qword ptr [rax]
    test eax,eax
    jnz 9f
    cmp [rsp+48],rbx
    jne 9f
    mov rax,[rbx]
    mov rcx,rbx
    call qword ptr [rax+16]
    cmp eax,1
    jne 9f
    mov rax,[rbx]
    mov rcx,rbx
    lea rdx,[rip+bad_iid]
    lea r8,[rsp+48]
    call qword ptr [rax]
    cmp eax,0x80004002
    jne 9f
    cmp qword ptr [rsp+48],0
    jne 9f
    mov rax,[rbx]
    mov rcx,rbx
    mov edx,1
    lea r8,[rsp+56]
    call qword ptr [rax+96]
    cmp eax,0x887a0002
    jne 9f
    cmp qword ptr [rsp+56],0
    jne 9f
    mov rax,[rbx]
    mov rcx,rbx
    xor edx,edx
    lea r8,[rsp+56]
    call qword ptr [rax+96]
    test eax,eax
    jnz 9f
    mov rsi,[rsp+56]
    test rsi,rsi
    jz 9f
    mov rax,[rsi]
    mov rcx,rsi
    lea rdx,[rsp+80]
    call qword ptr [rax+80]
    test eax,eax
    jnz 9f
    cmp dword ptr [rsp+384],2
    jne 9f
    cmp qword ptr [rsp+352],0
    jne 9f
    cmp word ptr [rsp+80],115
    jne 9f
    mov rax,[rsi]
    mov rcx,rsi
    xor edx,edx
    lea r8,[rsp+64]
    call qword ptr [rax+56]
    cmp eax,0x887a0002
    jne 9f
    cmp qword ptr [rsp+64],0
    jne 9f
    mov rax,[rsi]
    mov rcx,rsi
    call qword ptr [rax+16]
    test eax,eax
    jnz 9f
    mov rax,[rbx]
    mov rcx,rbx
    call qword ptr [rax+16]
    test eax,eax
    jnz 9f
    // Legacy factory entry point requests the restricted base interface.
    lea rcx,[rip+base_factory_iid]
    lea rdx,[rsp+40]
    call qword ptr [rip+__imp_CreateDXGIFactory]
    test eax,eax
    jnz 9f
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
factory_iid:
    .byte 0x78,0xae,0x0a,0x77,0x6f,0xf2,0xba,0x4d,0xa8,0x29,0x25,0x3c,0x83,0xd1,0xb3,0x87
base_factory_iid:
    .byte 0xec,0x66,0x71,0x7b,0xc7,0x21,0xae,0x44,0xb2,0x1a,0xc9,0xae,0x32,0x1a,0xe3,0x69
unknown_iid:
    .byte 0,0,0,0,0,0,0,0,0xc0,0,0,0,0,0,0,0x46
bad_iid:
    .zero 16
"#);
