#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_dynamic_entry
sysvoid_dynamic_entry:
    push rbx
    push rsi
    push r12
    sub rsp,32
    call qword ptr [rip+__imp_GetCurrentProcessId]
    mov r12d,eax
    xor ecx,ecx
    call qword ptr [rip+__imp_GetModuleHandleW]
    mov r10,0x7f8000010000
    cmp rax,r10
    jne 9f
    lea rcx,[rip+kernel]
    call qword ptr [rip+__imp_GetModuleHandleW]
    mov r10,0x7f8000020000
    cmp rax,r10
    jne 9f
    mov rcx,rax
    lea rdx,[rip+pid_name]
    call qword ptr [rip+__imp_GetProcAddress]
    test rax,rax
    jz 9f
    call rax
    cmp eax,r12d
    jne 9f
    lea rcx,[rip+nt]
    call qword ptr [rip+__imp_GetModuleHandleW]
    test rax,rax
    jnz 9f
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,126
    jne 9f
    lea rcx,[rip+bad]
    call qword ptr [rip+__imp_LoadLibraryW]
    test rax,rax
    jnz 9f
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,126
    jne 9f
    lea rcx,[rip+nt]
    call qword ptr [rip+__imp_LoadLibraryW]
    mov r10,0x7f8000030000
    cmp rax,r10
    jne 9f
    mov rbx,rax
    lea rcx,[rip+nt]
    call qword ptr [rip+__imp_LoadLibraryW]
    cmp rax,rbx
    jne 9f
    mov rcx,rbx
    lea rdx,[rip+unknown_name]
    call qword ptr [rip+__imp_GetProcAddress]
    test rax,rax
    jnz 9f
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,127
    jne 9f
    mov rcx,rbx
    lea rdx,[rip+set_name]
    call qword ptr [rip+__imp_GetProcAddress]
    test rax,rax
    jz 9f
    mov ecx,r12d
    call rax
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,r12d
    jne 9f
    mov rcx,rbx
    call qword ptr [rip+__imp_FreeLibrary]
    test eax,eax
    jz 9f
    lea rcx,[rip+nt]
    call qword ptr [rip+__imp_GetModuleHandleW]
    cmp rax,rbx
    jne 9f
    mov rcx,rbx
    lea rdx,[rip+get_name]
    call qword ptr [rip+__imp_GetProcAddress]
    test rax,rax
    jz 9f
    mov rsi,rax
    call rsi
    cmp eax,r12d
    jne 9f
    mov rcx,rbx
    call qword ptr [rip+__imp_FreeLibrary]
    test eax,eax
    jz 9f
    mov rcx,rbx
    lea rdx,[rip+get_name]
    call qword ptr [rip+__imp_GetProcAddress]
    test rax,rax
    jnz 9f
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,6
    jne 9f
    mov rcx,rbx
    call qword ptr [rip+__imp_FreeLibrary]
    test eax,eax
    jnz 9f
    // Reload and leave one reference live; scheduler teardown must unmap it.
    lea rcx,[rip+nt]
    call qword ptr [rip+__imp_LoadLibraryW]
    cmp rax,rbx
    jne 9f
    mov rcx,rbx
    lea rdx,[rip+get_name]
    call qword ptr [rip+__imp_GetProcAddress]
    test rax,rax
    jz 9f
    call rax
    cmp eax,6
    jne 9f
    mov ecx,r12d
    call qword ptr [rip+__imp_ExitProcess]
    ud2
9:
    mov ecx,0xdead
    call qword ptr [rip+__imp_ExitProcess]
    ud2
.section .rdata,"dr"
.p2align 1
kernel:
    .short 75,101,114,110,101,108,51,50,46,100,108,108,0
nt:
    .short 78,84,68,76,76,46,68,76,76,0
bad:
    .short 98,97,100,46,100,108,108,0
pid_name:
    .asciz "GetCurrentProcessId"
unknown_name:
    .asciz "NotAnExport"
set_name:
    .asciz "RtlSetLastWin32Error"
get_name:
    .asciz "RtlGetLastWin32Error"
"#);
