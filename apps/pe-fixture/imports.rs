#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_pe_import_entry
sysvoid_pe_import_entry:
    sub rsp, 40
    mov ecx, 41
    call qword ptr [rip + __imp_AddOne]
    mov ecx, eax
    call qword ptr [rip + __imp_OrdinalOnly]
    add rsp, 40
    ret
"#);
