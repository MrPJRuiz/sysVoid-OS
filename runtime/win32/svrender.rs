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
.globl sysvoid_SvUploadImage
sysvoid_SvUploadImage:
    mov eax,101
    int 0x80
    ret
.globl sysvoid_SvCreateSwapChain
sysvoid_SvCreateSwapChain:
    mov eax,102
    int 0x80
    ret
.globl sysvoid_SvBackBuffer
sysvoid_SvBackBuffer:
    mov eax,103
    int 0x80
    ret
.globl sysvoid_SvFlip
sysvoid_SvFlip:
    mov eax,104
    int 0x80
    ret
.globl sysvoid_SvFrontBuffer
sysvoid_SvFrontBuffer:
    mov eax,105
    int 0x80
    ret
.globl sysvoid_SvDestroySwapChain
sysvoid_SvDestroySwapChain:
    mov eax,106
    int 0x80
    ret
.globl sysvoid_SvInspectShader
sysvoid_SvInspectShader:
    mov eax,107
    int 0x80
    ret
"#);
