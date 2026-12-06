#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_fixture_add_one
sysvoid_fixture_add_one:
    lea eax, [rcx + 1]
    ret
.data
.globl sysvoid_fixture_value
sysvoid_fixture_value:
    .long 41
"#);
