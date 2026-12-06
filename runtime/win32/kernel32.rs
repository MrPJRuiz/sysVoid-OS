//! Original sysVoid implementation of a small documented Win64 API subset.
//! This is not Microsoft's DLL and does not implement Windows kernel syscalls.
#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_get_current_process_id
sysvoid_get_current_process_id:
    mov eax, 4
    int 0x80
    ret

.globl sysvoid_get_current_process
sysvoid_get_current_process:
    mov rax, -1
    ret

.globl sysvoid_exit_process
sysvoid_exit_process:
    mov edi, ecx
    mov eax, 1
    int 0x80
    ud2

// Win64 argument registers are passed unchanged to the native dispatcher.
// All three calls return in RAX; nonvolatile registers are preserved.
.globl sysvoid_virtual_alloc
sysvoid_virtual_alloc:
    mov eax, 5
    int 0x80
    ret
.globl sysvoid_virtual_free
sysvoid_virtual_free:
    mov eax, 6
    int 0x80
    ret
.globl sysvoid_virtual_protect
sysvoid_virtual_protect:
    mov eax, 7
    int 0x80
    ret

.globl sysvoid_get_last_error
sysvoid_get_last_error:
    mov eax, 8
    int 0x80
    ret
.globl sysvoid_set_last_error
sysvoid_set_last_error:
    mov eax, 9
    int 0x80
    ret
"#);
