
#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_D3D12CreateDevice
sysvoid_D3D12CreateDevice:
    mov eax,95
    int 0x80
    ret
"#);
