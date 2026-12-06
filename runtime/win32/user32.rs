#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_CreateWindowExW
sysvoid_CreateWindowExW:
    lea r10,[rsp+40]
    mov eax,61
    int 0x80
    ret
.globl sysvoid_DestroyWindow
sysvoid_DestroyWindow:
    mov eax,62
    int 0x80
    ret
.globl sysvoid_IsWindow
sysvoid_IsWindow:
    mov eax,63
    int 0x80
    ret
.globl sysvoid_SetWindowTextW
sysvoid_SetWindowTextW:
    mov eax,64
    int 0x80
    ret
.globl sysvoid_GetWindowTextW
sysvoid_GetWindowTextW:
    mov eax,65
    int 0x80
    ret
.globl sysvoid_GetClientRect
sysvoid_GetClientRect:
    mov eax,66
    int 0x80
    ret
.globl sysvoid_ShowWindow
sysvoid_ShowWindow:
    mov eax,67
    int 0x80
    ret
.globl sysvoid_IsWindowVisible
sysvoid_IsWindowVisible:
    mov eax,68
    int 0x80
    ret
.globl sysvoid_PostMessageW
sysvoid_PostMessageW:
    mov eax,77
    int 0x80
    ret
.globl sysvoid_PeekMessageW
sysvoid_PeekMessageW:
    lea r10,[rsp+40]
    mov eax,78
    int 0x80
    ret
.globl sysvoid_PostQuitMessage
sysvoid_PostQuitMessage:
    mov eax,79
    int 0x80
    ret
.globl sysvoid_GetDC
sysvoid_GetDC:
    mov eax,80
    int 0x80
    ret
.globl sysvoid_ReleaseDC
sysvoid_ReleaseDC:
    mov eax,81
    int 0x80
    ret
"#);
