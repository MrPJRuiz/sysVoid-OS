#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_win32_files_entry
sysvoid_win32_files_entry:
    push rbx
    push rsi
    push r12
    sub rsp, 80
    call qword ptr [rip + __imp_GetCurrentProcessId]
    mov esi, eax
    // Open existing, generic read, share read, no security/template.
    lea rcx, [rip + bad_path]
    mov edx, 0x80000000
    mov r8d, 1
    xor r9d, r9d
    mov qword ptr [rsp+32], 3
    mov qword ptr [rsp+40], 128
    mov qword ptr [rsp+48], 0
    call qword ptr [rip + __imp_CreateFileW]
    cmp rax, -1
    jne 9f
    call qword ptr [rip + __imp_GetLastError]
    cmp eax, 123
    jne 9f
    lea rcx, [rip + good_path]
    mov edx, 0x80000000
    mov r8d, 1
    xor r9d, r9d
    call qword ptr [rip + __imp_CreateFileW]
    cmp rax, -1
    je 9f
    mov rbx, rax
    // Native file calls must not bypass the restricted Windows namespace.
    // RSI is the native buffer argument; save the Win64 probe's PID first.
    mov r12, rsi
    mov rdi, rbx
    lea rsi, [rsp+68]
    mov edx, 4
    mov eax, 11
    int 0x80
    mov rsi, r12
    cmp rdx, 4
    jne 9f
    // The second task must not read the first task's opaque handle.
    cmp esi, 0x4602
    jne 1f
    mov rcx, 0x100000003
    lea rdx, [rsp+68]
    mov r8d, 4
    lea r9, [rsp+64]
    mov qword ptr [rsp+32], 0
    call qword ptr [rip + __imp_ReadFile]
    test eax, eax
    jnz 9f
    call qword ptr [rip + __imp_GetLastError]
    cmp eax, 6
    jne 9f
1:
    // A bad output pointer must not advance the native file cursor.
    mov rcx, rbx
    xor edx, edx
    mov r8d, 4
    lea r9, [rsp+64]
    mov qword ptr [rsp+32], 0
    call qword ptr [rip + __imp_ReadFile]
    test eax, eax
    jnz 9f
    call qword ptr [rip + __imp_GetLastError]
    cmp eax, 998
    jne 9f
    mov rcx, rbx
    lea rdx, [rsp+68]
    mov r8d, 4
    lea r9, [rsp+64]
    call qword ptr [rip + __imp_ReadFile]
    test eax, eax
    jz 9f
    cmp dword ptr [rsp+64], 4
    jne 9f
    cmp dword ptr [rsp+68], 0x56737973
    jne 9f
    mov rcx, rbx
    lea rdx, [rsp+68]
    mov r8d, 12
    lea r9, [rsp+64]
    call qword ptr [rip + __imp_ReadFile]
    test eax, eax
    jz 9f
    cmp dword ptr [rsp+64], 9
    jne 9f
    cmp dword ptr [rsp+68], 0x2064696f
    jne 9f
    mov rcx, rbx
    lea rdx, [rsp+68]
    mov r8d, 12
    lea r9, [rsp+64]
    call qword ptr [rip + __imp_ReadFile]
    test eax, eax
    jz 9f
    cmp dword ptr [rsp+64], 0
    jne 9f
    // Leave the second task's handle open to test scheduler cleanup.
    cmp esi, 0x4602
    je 2f
    mov rcx, rbx
    call qword ptr [rip + __imp_CloseHandle]
    test eax, eax
    jz 9f
    mov rcx, rbx
    call qword ptr [rip + __imp_CloseHandle]
    test eax, eax
    jnz 9f
    call qword ptr [rip + __imp_GetLastError]
    cmp eax, 6
    jne 9f
2:
    mov ecx, esi
    call qword ptr [rip + __imp_ExitProcess]
    ud2
9:
    mov ecx, 0xdead
    call qword ptr [rip + __imp_ExitProcess]
    ud2
.section .rdata,"dr"
.p2align 1
good_path:
    .short 67,58,92,82,101,97,100,77,101,46,84,88,84,0
bad_path:
    .short 67,58,92,46,46,92,115,101,99,114,101,116,0
"#);
