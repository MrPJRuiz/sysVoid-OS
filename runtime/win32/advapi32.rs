#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_RegCreateKeyExW
sysvoid_RegCreateKeyExW:
    lea r10, [rsp + 40]
    mov eax, 37
    int 0x80
    ret
.globl sysvoid_RegOpenKeyExW
sysvoid_RegOpenKeyExW:
    lea r10, [rsp + 40]
    mov eax, 38
    int 0x80
    ret
.globl sysvoid_RegSetValueExW
sysvoid_RegSetValueExW:
    lea r10, [rsp + 40]
    mov eax, 39
    int 0x80
    ret
.globl sysvoid_RegQueryValueExW
sysvoid_RegQueryValueExW:
    lea r10, [rsp + 40]
    mov eax, 40
    int 0x80
    ret
.globl sysvoid_RegCloseKey
sysvoid_RegCloseKey:
    mov eax, 41
    int 0x80
    ret

.globl sysvoid_RegDeleteValueW
sysvoid_RegDeleteValueW:
    mov eax, 42
    int 0x80
    ret
.globl sysvoid_RegEnumValueW
sysvoid_RegEnumValueW:
    lea r10, [rsp + 40]
    mov eax, 43
    int 0x80
    ret

.globl sysvoid_RegEnumKeyExW
sysvoid_RegEnumKeyExW:
    lea r10, [rsp + 40]
    mov eax, 44
    int 0x80
    ret
.globl sysvoid_RegDeleteKeyW
sysvoid_RegDeleteKeyW:
    mov eax, 45
    int 0x80
    ret
"#);
