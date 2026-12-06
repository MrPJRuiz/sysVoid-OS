#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_spawn_child_entry
sysvoid_spawn_child_entry:
    push rbx
    sub rsp,32
    call qword ptr [rip+__imp_GetCurrentProcessId]
    cmp eax,0x4a02
    jne 9f
    mov rax,gs:[0x60]
    cmp qword ptr [rax+0xff0],0
    jne 9f
    mov qword ptr [rax+0xff0],0x4a02
    // A guessed parent handle never grants the child authority.
    mov rcx,0x5350000000000001
    xor edx,edx
    call qword ptr [rip+__imp_WaitForSingleObject]
    cmp eax,-1
    jne 9f
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,6
    jne 9f
    mov ecx,0x4a02
    call qword ptr [rip+__imp_ExitProcess]
    ud2
9:
    mov ecx,0xdead
    call qword ptr [rip+__imp_ExitProcess]
    ud2
"#);
