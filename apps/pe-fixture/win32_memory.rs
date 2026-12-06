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
    xor ecx, ecx
    mov edx, 4097
    mov r8d, 0x3000
    mov r9d, 4
    call qword ptr [rip + __imp_VirtualAlloc]
    test rax, rax
    jnz 9f
    xor ecx, ecx
    mov edx, 4096
    mov r8d, 0x3000
    mov r9d, 4
    call qword ptr [rip + __imp_VirtualAlloc]
    test rax, rax
    jz 9f
    mov rbx, rax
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
    mov ecx, esi
    call qword ptr [rip + __imp_ExitProcess]
    ud2
9:
    mov ecx, 0xdead
    call qword ptr [rip + __imp_ExitProcess]
    ud2
"#);
