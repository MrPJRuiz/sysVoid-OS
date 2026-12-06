#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_win32_memory_entry
sysvoid_win32_memory_entry:
    push rbx
    push rsi
    sub rsp, 40
    call qword ptr [rip + __imp_GetCurrentProcessId]
    mov esi, eax
    call qword ptr [rip + __imp_GetLastError]
    test eax, eax
    jnz 9f
    mov ecx, esi
    call qword ptr [rip + __imp_SetLastError]
    call qword ptr [rip + __imp_GetLastError]
    cmp eax, esi
    jne 9f
    xor ecx, ecx
    mov edx, 16385
    mov r8d, 0x3000
    mov r9d, 4
    call qword ptr [rip + __imp_VirtualAlloc]
    test rax, rax
    jnz 9f
    call qword ptr [rip + __imp_GetLastError]
    cmp eax, 8
    jne 9f
    xor ecx, ecx
    mov edx, 4096
    mov r8d, 0x3000
    mov r9d, 4
    call qword ptr [rip + __imp_VirtualAlloc]
    test rax, rax
    jz 9f
    mov rbx, rax
    call qword ptr [rip + __imp_GetLastError]
    cmp eax, 8
    jne 9f
    cmp dword ptr [rbx], 0
    jne 9f
    mov [rbx], esi
    mov rcx, rbx
    mov edx, 4096
    mov r8d, 2
    xor r9d, r9d
    call qword ptr [rip + __imp_VirtualProtect]
    test eax, eax
    jnz 9f
    call qword ptr [rip + __imp_GetLastError]
    cmp eax, 998
    jne 9f
    mov [rbx], esi
    mov rcx, rbx
    mov edx, 4096
    mov r8d, 2
    lea r9, [rsp + 32]
    call qword ptr [rip + __imp_VirtualProtect]
    test eax, eax
    jz 9f
    cmp dword ptr [rsp + 32], 4
    jne 9f
    cmp [rbx], esi
    jne 9f
    mov rcx, rbx
    mov edx, 4096
    mov r8d, 0x40
    lea r9, [rsp + 32]
    call qword ptr [rip + __imp_VirtualProtect]
    test eax, eax
    jnz 9f
    cmp dword ptr [rsp + 32], 4
    jne 9f
    mov rcx, rbx
    mov edx, 4096
    mov r8d, 4
    lea r9, [rsp + 32]
    call qword ptr [rip + __imp_VirtualProtect]
    test eax, eax
    jz 9f
    cmp dword ptr [rsp + 32], 2
    jne 9f
    cmp [rbx], esi
    jne 9f
    mov dword ptr [rbx + 4092], 0x12345678
    mov rcx, rbx
    mov edx, 1
    mov r8d, 0x8000
    call qword ptr [rip + __imp_VirtualFree]
    test eax, eax
    jnz 9f
    mov rcx, rbx
    xor edx, edx
    mov r8d, 0x8000
    call qword ptr [rip + __imp_VirtualFree]
    test eax, eax
    jz 9f
    mov rcx, rbx
    xor edx, edx
    mov r8d, 0x8000
    call qword ptr [rip + __imp_VirtualFree]
    test eax, eax
    jnz 9f
    xor ecx, ecx
    mov edx, 4096
    mov r8d, 0x3000
    mov r9d, 4
    call qword ptr [rip + __imp_VirtualAlloc]
    cmp rax, rbx
    jne 9f
    cmp dword ptr [rbx], 0
    jne 9f
    cmp dword ptr [rbx + 4092], 0
    jne 9f
    mov rcx, rbx
    xor edx, edx
    mov r8d, 0x8000
    call qword ptr [rip + __imp_VirtualFree]
    test eax, eax
    jz 9f
    // Allocate a 3-page region and three independent additional slots.
    xor ecx, ecx
    mov edx, 8193
    mov r8d, 0x3000
    mov r9d, 4
    call qword ptr [rip + __imp_VirtualAlloc]
    test rax, rax
    jz 9f
    mov rbx, rax
    cmp dword ptr [rbx + 8192], 0
    jne 9f
    mov [rbx + 8192], esi
    xor ecx, ecx
    mov edx, 4096
    mov r8d, 0x3000
    mov r9d, 4
    call qword ptr [rip + __imp_VirtualAlloc]
    test rax, rax
    jz 9f
    mov r12, rax
    cmp r12, rbx
    je 9f
    mov [r12], esi
    xor ecx, ecx
    mov edx, 4096
    mov r8d, 0x3000
    mov r9d, 4
    call qword ptr [rip + __imp_VirtualAlloc]
    test rax, rax
    jz 9f
    mov r13, rax
    xor ecx, ecx
    mov edx, 4096
    mov r8d, 0x3000
    mov r9d, 4
    call qword ptr [rip + __imp_VirtualAlloc]
    test rax, rax
    jz 9f
    mov r14, rax
    xor ecx, ecx
    mov edx, 1
    mov r8d, 0x3000
    mov r9d, 4
    call qword ptr [rip + __imp_VirtualAlloc]
    test rax, rax
    jnz 9f
    call qword ptr [rip + __imp_GetLastError]
    cmp eax, 8
    jne 9f
    // An unaligned range crosses two pages but does not touch the third.
    lea rcx, [rbx + 4095]
    mov edx, 2
    mov r8d, 2
    lea r9, [rsp + 32]
    call qword ptr [rip + __imp_VirtualProtect]
    test eax, eax
    jz 9f
    cmp dword ptr [rsp + 32], 4
    jne 9f
    cmp [rbx + 8192], esi
    jne 9f
    mov [rbx + 8192], esi
    // A range spilling outside the committed region must fail.
    lea rcx, [rbx + 12287]
    mov edx, 2
    mov r8d, 2
    lea r9, [rsp + 32]
    call qword ptr [rip + __imp_VirtualProtect]
    test eax, eax
    jnz 9f
    call qword ptr [rip + __imp_GetLastError]
    cmp eax, 487
    jne 9f
    mov rcx, rbx
    xor edx, edx
    mov r8d, 0x8000
    call qword ptr [rip + __imp_VirtualFree]
    test eax, eax
    jz 9f
    cmp [r12], esi
    jne 9f
    mov rcx, r12
    xor edx, edx
    mov r8d, 0x8000
    call qword ptr [rip + __imp_VirtualFree]
    test eax, eax
    jz 9f
    mov rcx, r13
    xor edx, edx
    mov r8d, 0x8000
    call qword ptr [rip + __imp_VirtualFree]
    test eax, eax
    jz 9f
    mov rcx, r14
    xor edx, edx
    mov r8d, 0x8000
    call qword ptr [rip + __imp_VirtualFree]
    test eax, eax
    jz 9f
    mov ecx, esi
    call qword ptr [rip + __imp_SetLastError]
    call qword ptr [rip + __imp_GetLastError]
    cmp eax, esi
    jne 9f
    mov ecx, esi
    call qword ptr [rip + __imp_ExitProcess]
    ud2
9:
    mov ecx, 0xdead
    call qword ptr [rip + __imp_ExitProcess]
    ud2
"#);
