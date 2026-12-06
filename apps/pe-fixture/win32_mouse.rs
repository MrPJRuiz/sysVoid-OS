#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_present_entry
sysvoid_present_entry:
    push rbx
    push rsi
    push r12
    sub rsp,256
    // Build WNDCLASSW on the private stack. No callback runs in the kernel.
    lea rdi,[rsp+96]
    xor eax,eax
    mov ecx,9
    rep stosq
    lea rax,[rip+title]
    mov [rsp+104],rax
    lea rax,[rip+class]
    mov [rsp+160],rax
    lea rcx,[rsp+96]
    call qword ptr [rip+__imp_RegisterClassW]
    test eax,eax
    jnz 9f
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,998
    jne 9f
    lea rax,[rip+window_proc]
    mov [rsp+104],rax
    lea rcx,[rsp+96]
    call qword ptr [rip+__imp_RegisterClassW]
    cmp eax,0xc000
    jne 9f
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
    // Trusted harness injected one key and one client-coordinate click.
    lea rcx,[rsp+176]
    xor edx,edx
    xor r8d,r8d
    xor r9d,r9d
    mov qword ptr [rsp+32],1
    call qword ptr [rip+__imp_PeekMessageW]
    cmp eax,1
    jne 9f
    cmp dword ptr [rsp+184],0x100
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
    cmp eax,1
    jne 9f
    cmp dword ptr [rsp+184],0x201
    jne 9f
    lea rcx,[rsp+176]
    call qword ptr [rip+__imp_DispatchMessageW]
    cmp eax,0x5678
    jne 9f
    mov rcx,rbx
    mov edx,0x8001
    mov r8d,42
    mov r9d,43
    call qword ptr [rip+__imp_PostMessageW]
    cmp eax,1
    jne 9f
    lea rcx,[rsp+176]
    xor edx,edx
    xor r8d,r8d
    xor r9d,r9d
    call qword ptr [rip+__imp_PeekMessageW]
    cmp eax,1
    jne 9f
    lea rcx,[rsp+176]
    call qword ptr [rip+__imp_DispatchMessageW]
    cmp eax,85
    jne 9f
    // Default processing is a deliberately restricted no-op.
    mov rcx,rbx
    mov edx,0x8001
    xor r8d,r8d
    xor r9d,r9d
    call qword ptr [rip+__imp_DefWindowProcW]
    test rax,rax
    jnz 9f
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
    // A real device event must have reached the queue after initial rendering.
    lea rcx,[rsp+176]
    xor edx,edx
    xor r8d,r8d
    xor r9d,r9d
    mov qword ptr [rsp+32],1
    call qword ptr [rip+__imp_PeekMessageW]
    cmp eax,1
    jne 9f
    cmp dword ptr [rsp+184],0x100
    jne 9f
    cmp qword ptr [rsp+192],66
    jne 9f
    lea rcx,[rsp+176]
    call qword ptr [rip+__imp_DispatchMessageW]
    cmp eax,0x4321
    jne 9f
    // The callback's result causes a visible color change.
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
    // A device click after the keyboard-driven update must reach the window.
    lea rcx,[rsp+176]
    xor edx,edx
    xor r8d,r8d
    xor r9d,r9d
    mov qword ptr [rsp+32],1
    call qword ptr [rip+__imp_PeekMessageW]
    cmp eax,1
    jne 9f
    cmp dword ptr [rsp+184],0x201
    jne 9f
    cmp qword ptr [rsp+192],1
    jne 9f
    cmp qword ptr [rsp+200],0xa000c
    jne 9f
    lea rcx,[rsp+176]
    call qword ptr [rip+__imp_DispatchMessageW]
    cmp eax,0x789a
    jne 9f
    mov rcx,rbx
    call qword ptr [rip+__imp_GetDC]
    test rax,rax
    jz 9f
    mov rsi,rax
    mov rcx,rsi
    mov edx,12
    mov r8d,10
    mov r9d,0x0000ff
    call qword ptr [rip+__imp_SetPixel]
    cmp eax,0x0000ff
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
window_proc:
    mov ax,cs
    and eax,3
    cmp eax,3
    jne 8f
    cmp rcx,rbx
    jne 8f
    cmp edx,0x100
    jne 2f
    cmp r9,1
    jne 8f
    cmp r8,66
    je 7f
    cmp r8,65
    jne 8f
    mov eax,0x1234
    ret
7:
    mov eax,0x4321
    ret
2:
    cmp edx,0x201
    jne 3f
    cmp r8,1
    jne 8f
    cmp r9,0xa000c
    je 6f
    cmp r9,0x40003
    jne 8f
    mov eax,0x5678
    ret
6:
    mov eax,0x789a
    ret
3:
    cmp edx,0x8001
    jne 8f
    lea rax,[r8+r9]
    ret
8:
    xor eax,eax
    ret
.section .rdata,"dr"
.p2align 1
class:
    .short 83,86,71,85,73,0
title:
    .short 115,121,115,86,111,105,100,0
"#);
