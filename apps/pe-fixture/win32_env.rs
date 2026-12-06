#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_win32_env_entry
sysvoid_win32_env_entry:
    push rbx
    sub rsp, 32
    call qword ptr [rip + __imp_GetCurrentProcessId]
    mov ebx, eax
    cmp qword ptr gs:[0x40], rbx
    jne 9f
    lea rax, [rbx + 0x10000]
    cmp qword ptr gs:[0x48], rax
    jne 9f
    mov rax, qword ptr gs:[0x30]
    mov r10, 0x7f8000080000
    cmp rax, r10
    jne 9f
    mov rax, qword ptr gs:[0x08]
    cmp rsp, rax
    jae 9f
    sub rax, 4096
    cmp qword ptr gs:[0x10], rax
    jne 9f
    cmp rsp, rax
    jb 9f
    mov rax, qword ptr gs:[0x60]
    mov r10, 0x7f8000081000
    cmp rax, r10
    jne 9f
    cmp byte ptr [rax + 2], 0
    jne 9f
    mov r10, 0x7f8000010000
    cmp qword ptr [rax + 0x10], r10
    jne 9f
    // Private scratch byte range outside the supported PEB prefix.
    cmp qword ptr [rax + 0xff0], 0
    jne 9f
    mov qword ptr [rax + 0xff0], rbx
    cmp dword ptr gs:[0x68], 0
    jne 9f
    mov dword ptr gs:[0x68], ebx
    call qword ptr [rip + __imp_GetLastError]
    cmp eax, ebx
    jne 9f
    mov ecx, 0x1234
    call qword ptr [rip + __imp_SetLastError]
    cmp dword ptr gs:[0x68], 0x1234
    jne 9f
    // Mutating guest-visible PID metadata must not alter kernel identity.
    mov qword ptr gs:[0x40], 0
    call qword ptr [rip + __imp_GetCurrentProcessId]
    cmp eax, ebx
    jne 9f
    mov qword ptr gs:[0x40], rbx
    mov ecx, ebx
    call qword ptr [rip + __imp_SetLastError]
    mov ecx, ebx
    call qword ptr [rip + __imp_ExitProcess]
    ud2
9:
    mov ecx, 0xdead
    call qword ptr [rip + __imp_ExitProcess]
    ud2
"#);
