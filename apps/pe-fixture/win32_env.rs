#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_win32_env_entry
sysvoid_win32_env_entry:
    push rbx
    sub rsp, 256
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
    // Executable filename: short output is NUL-terminated and reports 122.
    xor ecx,ecx
    lea rdx,[rsp+96]
    mov r8d,3
    call qword ptr [rip+__imp_GetModuleFileNameW]
    cmp eax,3
    jne 9f
    cmp dword ptr [rsp+96],0x003a0043
    jne 9f
    cmp word ptr [rsp+100],0
    jne 9f
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,122
    jne 9f
    xor ecx,ecx
    lea rdx,[rsp+96]
    mov r8d,64
    call qword ptr [rip+__imp_GetModuleFileNameW]
    cmp eax,32
    jne 9f
    cmp word ptr [rsp+160],0
    jne 9f
    mov rcx,1
    lea rdx,[rsp+96]
    mov r8d,64
    call qword ptr [rip+__imp_GetModuleFileNameW]
    test eax,eax
    jnz 9f
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,6
    jne 9f
    xor ecx,ecx
    xor edx,edx
    call qword ptr [rip+__imp_GetCurrentDirectoryW]
    cmp eax,25
    jne 9f
    lea rcx,[rip+cwd_a]
    cmp ebx,0x4401
    je 3f
    lea rcx,[rip+cwd_b]
3:
    call qword ptr [rip+__imp_SetCurrentDirectoryW]
    test eax,eax
    jz 9f
    lea rcx,[rip+cwd_bad]
    call qword ptr [rip+__imp_SetCurrentDirectoryW]
    test eax,eax
    jnz 9f
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,3
    jne 9f
    // Relative full path resolution, with a checked filename pointer.
    lea rcx,[rip+relative_file]
    mov edx,64
    lea r8,[rsp+96]
    lea r9,[rsp+232]
    call qword ptr [rip+__imp_GetFullPathNameW]
    mov r10d,15
    mov r11d,8
    cmp ebx,0x4401
    je 4f
    mov r10d,18
    mov r11d,11
4:
    cmp eax,r10d
    jne 9f
    lea rax,[rsp+96+r11*2]
    cmp [rsp+232],rax
    jne 9f
    cmp word ptr [rax],97
    jne 9f
    // A rejected traversal must not change the previous output.
    lea rcx,[rip+relative_bad]
    mov edx,64
    lea r8,[rsp+96]
    lea r9,[rsp+232]
    call qword ptr [rip+__imp_GetFullPathNameW]
    test eax,eax
    jnz 9f
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,123
    jne 9f
    cmp word ptr [rsp+96],67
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
cwd_a:
    .short 99,58,92,84,69,77,80,0
cwd_b:
    .short 67,58,92,87,105,110,100,111,119,115,0
cwd_bad:
    .short 67,58,92,77,105,115,115,105,110,103,0
relative_file:
    .short 97,112,112,46,101,120,101,0
relative_bad:
    .short 46,46,92,120,0
"#);
