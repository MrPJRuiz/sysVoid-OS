#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_win32_multi_entry
sysvoid_win32_multi_entry:
    push rbx
    sub rsp, 32
    call qword ptr [rip + __imp_GetCurrentProcessId]
    mov ebx, eax
    call qword ptr [rip + __imp_RtlGetCurrentPeb]
    cmp rax, qword ptr gs:[0x60]
    jne 9f
    mov r10, 0x7f8000010000
    cmp qword ptr [rax+0x10], r10
    jne 9f
    call qword ptr [rip + __imp_RtlGetLastWin32Error]
    test eax, eax
    jnz 9f
    mov ecx, ebx
    call qword ptr [rip + __imp_RtlSetLastWin32Error]
    call qword ptr [rip + __imp_GetLastError]
    cmp eax, ebx
    jne 9f
    mov ecx, 0x1234
    call qword ptr [rip + __imp_SetLastError]
    call qword ptr [rip + __imp_RtlGetLastWin32Error]
    cmp eax, 0x1234
    jne 9f
    mov ecx, ebx
    call qword ptr [rip + __imp_RtlSetLastWin32Error]
    mov ecx, ebx
    call qword ptr [rip + __imp_ExitProcess]
    ud2
9:
    mov ecx, 0xdead
    call qword ptr [rip + __imp_ExitProcess]
    ud2
"#);
