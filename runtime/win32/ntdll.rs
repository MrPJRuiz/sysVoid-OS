//! Original x64 runtime helpers for sysVoid's initial private TEB/PEB ABI.
#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_rtl_get_last_error
sysvoid_rtl_get_last_error:
    mov eax, dword ptr gs:[0x68]
    ret
.globl sysvoid_rtl_set_last_error
sysvoid_rtl_set_last_error:
    mov dword ptr gs:[0x68], ecx
    ret
.globl sysvoid_rtl_get_current_peb
sysvoid_rtl_get_current_peb:
    mov rax, qword ptr gs:[0x60]
    ret
"#);
