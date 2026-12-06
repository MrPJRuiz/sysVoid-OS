#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_win32_registry_restore_entry
sysvoid_win32_registry_restore_entry:
    push rbx
    push rsi
    push r12
    sub rsp, 96
    call qword ptr [rip+__imp_GetCurrentProcessId]
    mov esi,eax
    // Open existing, do not create or set anything in restored hives.
    mov rcx,0xffffffff80000001
    lea rdx,[rip+key_name]
    xor r8d,r8d
    mov r9d,1
    lea rax,[rsp+64]
    mov [rsp+32],rax
    call qword ptr [rip+__imp_RegOpenKeyExW]
    test eax,eax
    jnz 9f
    mov rbx,[rsp+64]
    mov rcx,rbx
    lea rdx,[rip+value_name]
    xor r8d,r8d
    lea r9,[rsp+72]
    lea rax,[rsp+80]
    mov [rsp+32],rax
    lea rax,[rsp+76]
    mov dword ptr [rsp+76],4
    mov [rsp+40],rax
    call qword ptr [rip+__imp_RegQueryValueExW]
    test eax,eax
    jnz 9f
    cmp dword ptr [rsp+72],4
    jne 9f
    cmp dword ptr [rsp+76],4
    jne 9f
    lea eax,[esi-0x100]
    cmp [rsp+80],eax
    jne 9f
    mov rcx,rbx
    call qword ptr [rip+__imp_RegCloseKey]
    test eax,eax
    jnz 9f
    mov ecx,esi
    call qword ptr [rip+__imp_ExitProcess]
    ud2
9:
    mov ecx,0xdead
    call qword ptr [rip+__imp_ExitProcess]
    ud2
.section .rdata,"dr"
.p2align 1
key_name:
    .short 83,111,102,116,119,97,114,101,92,83,121,115,86,111,105,100,0
value_name:
    .short 80,105,100,0
"#);
