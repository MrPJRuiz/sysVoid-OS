#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_desktop_entry
sysvoid_desktop_entry:
    push rbx
    push rsi
    push r12
    sub rsp,256
    lea rdi,[rsp+96]
    xor eax,eax
    mov ecx,9
    rep stosq
    lea rax,[rip+window_proc]
    mov [rsp+104],rax
    lea rax,[rip+class]
    mov [rsp+160],rax
    lea rcx,[rsp+96]
    call qword ptr [rip+__imp_RegisterClassW]
    cmp eax,0xc000
    jne 9f
    mov qword ptr [rsp+32],0
    mov qword ptr [rsp+40],0
    mov qword ptr [rsp+48],32
    mov qword ptr [rsp+56],32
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
    inc r12d
    cmp r12d,32
    jb 1b
    mov rcx,rbx
    mov rdx,rsi
    call qword ptr [rip+__imp_ReleaseDC]
    cmp eax,1
    jne 9f
2:
    lea rcx,[rsp+176]
    xor edx,edx
    xor r8d,r8d
    xor r9d,r9d
    mov qword ptr [rsp+32],1
    call qword ptr [rip+__imp_PeekMessageW]
    test eax,eax
    jz 2b
    lea rcx,[rsp+176]
    call qword ptr [rip+__imp_DispatchMessageW]
    cmp eax,81
    je 4f
    cmp eax,66
    jne 2b
    mov rcx,rbx
    call qword ptr [rip+__imp_GetDC]
    test rax,rax
    jz 9f
    mov rsi,rax
    mov rcx,rsi
    xor edx,edx
    xor r8d,r8d
    mov r9d,0x00ff00
    call qword ptr [rip+__imp_SetPixel]
    cmp eax,0x00ff00
    jne 9f
    mov rcx,rbx
    mov rdx,rsi
    call qword ptr [rip+__imp_ReleaseDC]
    cmp eax,1
    jne 9f
    jmp 2b
4:
    mov rcx,rbx
    call qword ptr [rip+__imp_DestroyWindow]
    cmp eax,1
    jne 9f
    call qword ptr [rip+__imp_GetCurrentProcessId]
    mov ecx,eax
    call qword ptr [rip+__imp_ExitProcess]
    ud2
9:
    mov ecx,0xdead
    call qword ptr [rip+__imp_ExitProcess]
    ud2
window_proc:
    mov ax,cs
    and eax,3
    cmp eax,3
    jne 8f
    cmp rcx,rbx
    jne 8f
    cmp edx,0x100
    jne 8f
    mov eax,r8d
    ret
8:
    xor eax,eax
    ret
.section .rdata,"dr"
.p2align 1
class:
    .short 83,86,68,69,77,79,0
title:
    .short 115,121,115,86,111,105,100,0
"#);
