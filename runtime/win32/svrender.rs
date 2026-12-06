#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_SvCreateImage
sysvoid_SvCreateImage:
    mov eax,96
    int 0x80
    ret
.globl sysvoid_SvSubmit
sysvoid_SvSubmit:
    mov eax,97
    int 0x80
    ret
.globl sysvoid_SvReadPresent
sysvoid_SvReadPresent:
    mov eax,98
    int 0x80
    ret
.globl sysvoid_SvReleaseImage
sysvoid_SvReleaseImage:
    mov eax,99
    int 0x80
    ret
.globl sysvoid_SvCompletedFence
sysvoid_SvCompletedFence:
    mov eax,100
    int 0x80
    ret
"#);
