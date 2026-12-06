#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_CreateCompatibleDC
sysvoid_CreateCompatibleDC:
    mov eax,69
    int 0x80
    ret
.globl sysvoid_CreateCompatibleBitmap
sysvoid_CreateCompatibleBitmap:
    mov eax,70
    int 0x80
    ret
.globl sysvoid_SelectObject
sysvoid_SelectObject:
    mov eax,71
    int 0x80
    ret
.globl sysvoid_SetPixel
sysvoid_SetPixel:
    mov eax,72
    int 0x80
    ret
.globl sysvoid_GetPixel
sysvoid_GetPixel:
    mov eax,73
    int 0x80
    ret
.globl sysvoid_BitBlt
sysvoid_BitBlt:
    lea r10,[rsp+40]
    mov eax,74
    int 0x80
    ret
.globl sysvoid_DeleteObject
sysvoid_DeleteObject:
    mov eax,75
    int 0x80
    ret
.globl sysvoid_DeleteDC
sysvoid_DeleteDC:
    mov eax,76
    int 0x80
    ret
"#);
