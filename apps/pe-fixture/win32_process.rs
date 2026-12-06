#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_win32_process_entry
sysvoid_win32_process_entry:
    push rbx
    sub rsp, 32
    call qword ptr [rip + __imp_GetCurrentProcess]
    cmp rax, -1
    jne 2f
    call qword ptr [rip + __imp_GetCurrentProcessId]
    test eax, eax
    jz 2f
    mov ebx, eax
    call qword ptr [rip + __imp_GetCurrentProcessId]
    cmp eax, ebx
    jne 2f
    mov ecx, ebx
    call qword ptr [rip + __imp_ExitProcess]
    ud2
2:
    mov ecx, 0xdead
    call qword ptr [rip + __imp_ExitProcess]
    ud2
"#);
