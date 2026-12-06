#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_compositor_entry
sysvoid_compositor_entry:
    push rbx
    push rsi
    push r12
    push r13
    push r14
    sub rsp,256
    call qword ptr [rip+__imp_GetCurrentProcessId]
    mov r12d,eax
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
    mov eax,200
    mov dword ptr [rsp+232],0xff
    cmp r12d,0x4f01
    je 1f
    mov eax,208
    mov dword ptr [rsp+232],0xff0000
1:
    mov [rsp+32],rax
    mov [rsp+40],rax
    mov qword ptr [rsp+48],16
    mov qword ptr [rsp+56],16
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
    xor r13d,r13d
2:
    xor r14d,r14d
3:
    mov rcx,rsi
    mov edx,r14d
    mov r8d,r13d
    mov r9d,[rsp+232]
    call qword ptr [rip+__imp_SetPixel]
    cmp eax,[rsp+232]
    jne 9f
    inc r14d
    cmp r14d,16
    jb 3b
    inc r13d
    cmp r13d,16
    jb 2b
    mov rcx,rbx
    mov rdx,rsi
    call qword ptr [rip+__imp_ReleaseDC]
    cmp eax,1
    jne 9f
    // Trusted scheduler freezes both clients at this surface publication,
    // composites their pixels, and delivers a click to each proper owner.
    lea rcx,[rsp+176]
    xor edx,edx
    xor r8d,r8d
    xor r9d,r9d
    mov qword ptr [rsp+32],1
    call qword ptr [rip+__imp_PeekMessageW]
    cmp eax,1
    jne 9f
    cmp [rsp+176],rbx
    jne 9f
    cmp dword ptr [rsp+184],0x201
    jne 9f
    cmp qword ptr [rsp+192],1
    jne 9f
    mov eax,0x10001
    cmp r12d,0x4f01
    je 4f
    mov eax,0x20002
4:
    cmp [rsp+200],rax
    jne 9f
    lea rcx,[rsp+176]
    call qword ptr [rip+__imp_DispatchMessageW]
    cmp eax,0x1234
    jne 9f
    lea rcx,[rsp+176]
    xor edx,edx
    xor r8d,r8d
    xor r9d,r9d
    call qword ptr [rip+__imp_PeekMessageW]
    cmp r12d,0x4f01
    jne 5f
    cmp eax,1
    jne 9f
    cmp dword ptr [rsp+184],0x100
    jne 9f
    cmp qword ptr [rsp+192],67
    jne 9f
    lea rcx,[rsp+176]
    call qword ptr [rip+__imp_DispatchMessageW]
    cmp eax,0x5678
    jne 9f
    lea rcx,[rsp+176]
    xor edx,edx
    xor r8d,r8d
    xor r9d,r9d
    call qword ptr [rip+__imp_PeekMessageW]
5:
    test eax,eax
    jnz 9f
    mov ecx,r12d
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
    cmp edx,0x201
    jne 6f
    mov eax,0x1234
    ret
6:
    cmp edx,0x100
    jne 8f
    mov eax,0x5678
    ret
8:
    xor eax,eax
    ret
.section .rdata,"dr"
.p2align 1
class:
    .short 83,86,71,85,73,0
title:
    .short 67,111,109,112,111,115,105,116,111,114,0
"#);
