#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_present_entry
sysvoid_present_entry:
    push rbx
    push rsi
    push r12
    sub rsp,96
    mov qword ptr [rsp+32],96
    mov qword ptr [rsp+40],96
    mov qword ptr [rsp+48],64
    mov qword ptr [rsp+56],64
    mov qword ptr [rsp+64],0
    mov qword ptr [rsp+72],0
    mov qword ptr [rsp+80],0
    mov qword ptr [rsp+88],0
    xor ecx,ecx
    lea rdx,[rip+class]
    lea r8,[rip+title]
    mov r9d,0x90000000
    call qword ptr [rip+__imp_CreateWindowExW]
    test rax,rax
    jz 9f
    mov rbx,rax
    mov rcx,rbx
    call qword ptr [rip+__imp_GetDC]
    test rax,rax
    jz 9f
    mov rsi,rax
    xor r12d,r12d
1:
    mov rcx,rsi
    mov edx,r12d
    mov r8d,r12d
    mov r9d,0xffff00
    call qword ptr [rip+__imp_SetPixel]
    cmp eax,0xffff00
    jne 9f
    mov rcx,rsi
    mov edx,63
    sub edx,r12d
    mov r8d,r12d
    mov r9d,0x0080ff
    call qword ptr [rip+__imp_SetPixel]
    cmp eax,0x0080ff
    jne 9f
    inc r12d
    cmp r12d,64
    jb 1b
    mov rcx,rbx
    mov rdx,rsi
    call qword ptr [rip+__imp_ReleaseDC]
    cmp eax,1
    jne 9f
    mov rcx,rsi
    xor edx,edx
    xor r8d,r8d
    call qword ptr [rip+__imp_GetPixel]
    cmp eax,-1
    jne 9f
    mov rcx,rbx
    call qword ptr [rip+__imp_GetDC]
    test rax,rax
    jz 9f
    cmp rax,rsi
    je 9f
    mov rsi,rax
    mov rcx,rsi
    xor edx,edx
    xor r8d,r8d
    call qword ptr [rip+__imp_GetPixel]
    cmp eax,0xffff00
    jne 9f
    mov rcx,rbx
    mov rdx,rsi
    call qword ptr [rip+__imp_ReleaseDC]
    cmp eax,1
    jne 9f
    mov ecx,0x4e01
    call qword ptr [rip+__imp_ExitProcess]
    ud2
9:
    mov ecx,0xdead
    call qword ptr [rip+__imp_ExitProcess]
    ud2
.section .rdata,"dr"
.p2align 1
class:
    .short 83,84,65,84,73,67,0
title:
    .short 115,121,115,86,111,105,100,0
"#);
