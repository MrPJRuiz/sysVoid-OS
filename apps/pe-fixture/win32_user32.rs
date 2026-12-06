#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_user32_entry
sysvoid_user32_entry:
    push rbx
    push rsi
    push r12
    sub rsp,192
    call qword ptr [rip+__imp_GetCurrentProcessId]
    mov r12d,eax
    mov qword ptr [rsp+32],20
    mov qword ptr [rsp+40],30
    mov qword ptr [rsp+48],320
    mov qword ptr [rsp+56],200
    mov qword ptr [rsp+64],0
    mov qword ptr [rsp+72],0
    mov qword ptr [rsp+80],0
    mov qword ptr [rsp+88],0
    xor ecx,ecx
    lea rdx,[rip+bad_class]
    lea r8,[rip+title]
    mov r9d,0x80000000
    call qword ptr [rip+__imp_CreateWindowExW]
    test rax,rax
    jnz 9f
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,1407
    jne 9f
    xor ecx,ecx
    lea rdx,[rip+class]
    lea r8,[rip+title]
    mov r9d,0x80000000
    call qword ptr [rip+__imp_CreateWindowExW]
    test rax,rax
    jz 9f
    mov rbx,rax
    mov rcx,rbx
    call qword ptr [rip+__imp_IsWindow]
    cmp eax,1
    jne 9f
    mov rcx,rbx
    xor rcx,0x10000
    call qword ptr [rip+__imp_IsWindow]
    test eax,eax
    jnz 9f
    mov rcx,rbx
    call qword ptr [rip+__imp_IsWindowVisible]
    test eax,eax
    jnz 9f
    mov rcx,rbx
    mov edx,5
    call qword ptr [rip+__imp_ShowWindow]
    test eax,eax
    jnz 9f
    mov rcx,rbx
    call qword ptr [rip+__imp_IsWindowVisible]
    cmp eax,1
    jne 9f
    mov rcx,rbx
    lea rdx,[rsp+112]
    call qword ptr [rip+__imp_GetClientRect]
    test eax,eax
    jz 9f
    cmp qword ptr [rsp+112],0
    jne 9f
    cmp dword ptr [rsp+120],320
    jne 9f
    cmp dword ptr [rsp+124],200
    jne 9f
    mov rcx,rbx
    mov edx,1
    call qword ptr [rip+__imp_SetWindowTextW]
    test eax,eax
    jnz 9f
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,998
    jne 9f
    mov rcx,rbx
    lea rdx,[rsp+128]
    mov r8d,2
    call qword ptr [rip+__imp_GetWindowTextW]
    cmp eax,1
    jne 9f
    cmp dword ptr [rsp+128],65
    jne 9f
    mov rcx,rbx
    lea rdx,[rip+updated]
    call qword ptr [rip+__imp_SetWindowTextW]
    test eax,eax
    jz 9f
    mov rcx,rbx
    lea rdx,[rsp+128]
    mov r8d,8
    call qword ptr [rip+__imp_GetWindowTextW]
    cmp eax,2
    jne 9f
    cmp dword ptr [rsp+128],0x00440043
    jne 9f
    mov rcx,rbx
    xor edx,edx
    call qword ptr [rip+__imp_ShowWindow]
    cmp eax,1
    jne 9f
    mov rcx,rbx
    call qword ptr [rip+__imp_DestroyWindow]
    cmp eax,1
    jne 9f
    mov rcx,rbx
    call qword ptr [rip+__imp_DestroyWindow]
    test eax,eax
    jnz 9f
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,1400
    jne 9f
    // Create a second window; leave it for scheduler teardown.
    xor ecx,ecx
    lea rdx,[rip+class]
    lea r8,[rip+title]
    mov r9d,0x90000000
    call qword ptr [rip+__imp_CreateWindowExW]
    test rax,rax
    jz 9f
    cmp rax,rbx
    je 9f
    mov ecx,r12d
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
bad_class:
    .short 66,65,68,0
title:
    .short 65,66,0
updated:
    .short 67,68,0
"#);
