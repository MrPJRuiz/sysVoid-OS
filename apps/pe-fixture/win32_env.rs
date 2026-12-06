#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_win32_env_entry
sysvoid_win32_env_entry:
    push rbx
    sub rsp, 96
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
    // Read process-local command line and case-insensitive environment.
    call qword ptr [rip + __imp_GetCommandLineW]
    mov r10,0x7f8000082000
    cmp rax,r10
    jne 9f
    cmp word ptr [rax],34
    jne 9f
    lea r10d,[ebx-0x4401+65]
    cmp word ptr [rax+90],r10w
    jne 9f
    cmp word ptr [rax+92],0
    jne 9f
    mov word ptr [rsp+64],r10w
    mov word ptr [rsp+66],0
    lea rcx,[rip+session_name]
    xor edx,edx
    xor r8d,r8d
    call qword ptr [rip+__imp_GetEnvironmentVariableW]
    cmp eax,2
    jne 9f
    mov dword ptr [rsp+72],0xa5a5a5a5
    lea rcx,[rip+session_name]
    lea rdx,[rsp+72]
    mov r8d,1
    call qword ptr [rip+__imp_GetEnvironmentVariableW]
    cmp eax,2
    jne 9f
    cmp dword ptr [rsp+72],0xa5a5a5a5
    jne 9f
    lea rcx,[rip+session_name]
    lea rdx,[rsp+72]
    mov r8d,2
    call qword ptr [rip+__imp_GetEnvironmentVariableW]
    cmp eax,1
    jne 9f
    mov ax,[rsp+64]
    cmp [rsp+72],ax
    jne 9f
    cmp word ptr [rsp+74],0
    jne 9f
    lea rcx,[rip+local_name]
    xor edx,edx
    xor r8d,r8d
    call qword ptr [rip+__imp_GetEnvironmentVariableW]
    test eax,eax
    jnz 9f
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,203
    jne 9f
    lea rcx,[rip+local_name]
    lea rdx,[rsp+64]
    call qword ptr [rip+__imp_SetEnvironmentVariableW]
    test eax,eax
    jz 9f
    lea rcx,[rip+local_name]
    mov edx,1
    call qword ptr [rip+__imp_SetEnvironmentVariableW]
    test eax,eax
    jnz 9f
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,998
    jne 9f
    lea rcx,[rip+local_name]
    lea rdx,[rsp+72]
    mov r8d,2
    call qword ptr [rip+__imp_GetEnvironmentVariableW]
    cmp eax,1
    jne 9f
    mov ax,[rsp+64]
    cmp [rsp+72],ax
    jne 9f
    lea rcx,[rip+temp_name]
    xor edx,edx
    call qword ptr [rip+__imp_SetEnvironmentVariableW]
    test eax,eax
    jz 9f
    lea rcx,[rip+temp_name]
    xor edx,edx
    xor r8d,r8d
    call qword ptr [rip+__imp_GetEnvironmentVariableW]
    test eax,eax
    jnz 9f
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,203
    jne 9f
    mov ecx, ebx
    call qword ptr [rip + __imp_SetLastError]
    mov ecx, ebx
    call qword ptr [rip + __imp_ExitProcess]
    ud2
9:
    mov ecx, 0xdead
    call qword ptr [rip + __imp_ExitProcess]
    ud2
.section .rdata,"dr"
.p2align 1
session_name:
    .short 115,121,115,118,111,105,100,95,115,101,115,115,105,111,110,0
local_name:
    .short 108,111,99,97,108,0
temp_name:
    .short 116,101,109,112,0
"#);
