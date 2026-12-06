#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_pe_reloc_entry
sysvoid_pe_reloc_entry:
    // Both an absolute code operand and a data pointer require DIR64 fixups.
    movabs rax, offset sysvoid_pe_pointer
    mov rax, [rax]
    cmp dword ptr [rax], 41
    jne 1f
    inc dword ptr [rax]
    mov eax, [rax]
    ret
1:
    mov eax, 99
    ret
.data
.p2align 3
sysvoid_pe_pointer:
    .quad sysvoid_pe_value
sysvoid_pe_value:
    .long 41
"#);
