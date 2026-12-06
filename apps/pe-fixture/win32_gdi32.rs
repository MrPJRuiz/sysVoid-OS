#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_gdi32_entry
sysvoid_gdi32_entry:
    push rbx
    push rsi
    push r12
    push r13
    push r14
    sub rsp,96
    xor ecx,ecx
    call qword ptr [rip+__imp_CreateCompatibleDC]
    test rax,rax
    jz 9f
    mov rbx,rax
    xor ecx,ecx
    call qword ptr [rip+__imp_CreateCompatibleDC]
    test rax,rax
    jz 9f
    mov rsi,rax
    mov rcx,rbx
    mov edx,8
    mov r8d,8
    call qword ptr [rip+__imp_CreateCompatibleBitmap]
    test rax,rax
    jz 9f
    mov r12,rax
    mov rcx,rsi
    mov edx,8
    mov r8d,8
    call qword ptr [rip+__imp_CreateCompatibleBitmap]
    test rax,rax
    jz 9f
    mov r13,rax
    mov rcx,rbx
    mov rdx,r12
    call qword ptr [rip+__imp_SelectObject]
    test rax,rax
    jz 9f
    mov r14,rax
    mov rcx,rsi
    mov rdx,r12
    call qword ptr [rip+__imp_SelectObject]
    test rax,rax
    jnz 9f
    mov rcx,rsi
    mov rdx,r13
    call qword ptr [rip+__imp_SelectObject]
    test rax,rax
    jz 9f
    mov rcx,r12
    call qword ptr [rip+__imp_DeleteObject]
    test eax,eax
    jnz 9f
    mov rcx,rbx
    mov edx,2
    mov r8d,3
    mov r9d,0x123456
    call qword ptr [rip+__imp_SetPixel]
    cmp eax,0x123456
    jne 9f
    mov rcx,rbx
    mov edx,2
    mov r8d,3
    call qword ptr [rip+__imp_GetPixel]
    cmp eax,0x123456
    jne 9f
    // Source copy into independent bitmap.
    mov rcx,rsi
    mov edx,4
    mov r8d,5
    mov r9d,1
    mov qword ptr [rsp+32],1
    mov [rsp+40],rbx
    mov qword ptr [rsp+48],2
    mov qword ptr [rsp+56],3
    mov qword ptr [rsp+64],0xcc0020
    call qword ptr [rip+__imp_BitBlt]
    test eax,eax
    jz 9f
    mov rcx,rsi
    mov edx,4
    mov r8d,5
    call qword ptr [rip+__imp_GetPixel]
    cmp eax,0x123456
    jne 9f
    mov rcx,rsi
    mov edx,8
    xor r8d,r8d
    call qword ptr [rip+__imp_GetPixel]
    cmp eax,-1
    jne 9f
    mov rcx,rbx
    mov rdx,r14
    call qword ptr [rip+__imp_SelectObject]
    cmp rax,r12
    jne 9f
    mov rcx,r12
    call qword ptr [rip+__imp_DeleteObject]
    test eax,eax
    jz 9f
    mov rcx,rbx
    call qword ptr [rip+__imp_DeleteDC]
    test eax,eax
    jz 9f
    mov rcx,rbx
    call qword ptr [rip+__imp_DeleteDC]
    test eax,eax
    jnz 9f
    // Second DC and bitmap deliberately left for cleanup.
    call qword ptr [rip+__imp_GetCurrentProcessId]
    mov ecx,eax
    call qword ptr [rip+__imp_ExitProcess]
    ud2
9:
    mov ecx,0xdead
    call qword ptr [rip+__imp_ExitProcess]
    ud2
"#);
