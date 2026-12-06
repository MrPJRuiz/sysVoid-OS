#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_spawn_parent_entry
sysvoid_spawn_parent_entry:
    push rbx
    push rsi
    push r12
    sub rsp, 320
    // Win64 STARTUPINFOW, zero all fields except cb=104.
    lea rdi,[rsp+96]
    xor eax,eax
    mov ecx,13
    rep stosq
    mov dword ptr [rsp+96],104
    mov qword ptr [rsp+32],0
    mov qword ptr [rsp+40],0
    mov qword ptr [rsp+48],0
    mov qword ptr [rsp+56],0
    lea rax,[rsp+96]
    mov [rsp+64],rax
    mov qword ptr [rsp+72],1
    lea rcx,[rip+app_name]
    xor edx,edx
    xor r8d,r8d
    xor r9d,r9d
    call qword ptr [rip+__imp_CreateProcessW]
    test eax,eax
    jnz 9f
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,998
    jne 9f
    // Disallowed executable path must leave output untouched.
    lea rax,[rsp+208]
    mov [rsp+72],rax
    mov qword ptr [rsp+208],0x11223344
    lea rcx,[rip+bad_name]
    xor edx,edx
    xor r8d,r8d
    xor r9d,r9d
    call qword ptr [rip+__imp_CreateProcessW]
    test eax,eax
    jnz 9f
    cmp qword ptr [rsp+208],0x11223344
    jne 9f
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,2
    jne 9f
    lea rcx,[rip+app_name]
    xor edx,edx
    xor r8d,r8d
    xor r9d,r9d
    call qword ptr [rip+__imp_CreateProcessW]
    test eax,eax
    jz 9f
    mov rbx,[rsp+208]
    mov rsi,[rsp+216]
    cmp dword ptr [rsp+224],0x4a02
    jne 9f
    cmp dword ptr [rsp+228],0x14a02
    jne 9f
    cmp rbx,rsi
    je 9f
    // Both processes use the same virtual PEB address, different pages.
    mov rax,gs:[0x60]
    mov qword ptr [rax+0xff0],0x4a01
    // Nonzero waits are explicitly unsupported by this first implementation.
    mov rcx,rbx
    mov edx,1
    call qword ptr [rip+__imp_WaitForSingleObject]
    cmp eax,-1
    jne 9f
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,50
    jne 9f
    mov rcx,rbx
    mov edx,1
    call qword ptr [rip+__imp_GetExitCodeProcess]
    test eax,eax
    jnz 9f
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,998
    jne 9f
    mov r12d,128
1:
    mov rcx,rbx
    xor edx,edx
    call qword ptr [rip+__imp_WaitForSingleObject]
    test eax,eax
    jz 2f
    cmp eax,258
    jne 9f
    dec r12d
    jnz 1b
    jmp 9f
2:
    mov rcx,rbx
    lea rdx,[rsp+240]
    call qword ptr [rip+__imp_GetExitCodeProcess]
    test eax,eax
    jz 9f
    cmp dword ptr [rsp+240],0x4a02
    jne 9f
    mov rcx,rsi
    lea rdx,[rsp+240]
    call qword ptr [rip+__imp_GetExitCodeThread]
    test eax,eax
    jz 9f
    cmp dword ptr [rsp+240],0x4a02
    jne 9f
    mov rcx,rsi
    call qword ptr [rip+__imp_CloseHandle]
    test eax,eax
    jz 9f
    mov rcx,rsi
    call qword ptr [rip+__imp_CloseHandle]
    test eax,eax
    jnz 9f
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,6
    jne 9f
    mov rcx,rbx
    xor edx,edx
    call qword ptr [rip+__imp_WaitForSingleObject]
    test eax,eax
    jnz 9f
    // Leave process handle open for exit cleanup.
    mov rax,gs:[0x60]
    cmp qword ptr [rax+0xff0],0x4a01
    jne 9f
    mov ecx,0x4a01
    call qword ptr [rip+__imp_ExitProcess]
    ud2
9:
    mov ecx,0xdead
    call qword ptr [rip+__imp_ExitProcess]
    ud2
.section .rdata,"dr"
.p2align 1
app_name:
    .short 67,58,92,80,114,111,103,114,97,109,32,70,105,108,101,115,92,115,121,115,86,111,105,100,92,99,104,105,108,100,46,101,120,101,0
bad_name:
    .short 67,58,92,98,97,100,46,101,120,101,0
"#);
