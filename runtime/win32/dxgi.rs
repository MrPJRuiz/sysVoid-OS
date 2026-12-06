#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_CreateDXGIFactory
sysvoid_CreateDXGIFactory:
    lea r8,[rip+factory]
    mov eax,85
    int 0x80
    ret
.globl sysvoid_CreateDXGIFactory1
sysvoid_CreateDXGIFactory1:
    lea r8,[rip+factory]
    mov eax,86
    int 0x80
    ret
query:
    mov eax,87
    int 0x80
    ret
addref:
    mov eax,88
    int 0x80
    ret
release:
    mov eax,89
    int 0x80
    ret
enum_adapter:
    lea r9,[rip+adapter]
    mov eax,90
    int 0x80
    ret
desc:
    mov eax,91
    int 0x80
    ret
desc1:
    mov eax,92
    int 0x80
    ret
current:
    mov eax,93
    int 0x80
    ret
enum_output:
    mov eax,94
    int 0x80
    ret
unsupported:
    mov eax,0x80004001
    ret
.section .rdata,"dr"
.p2align 3
factory:
    .quad factory_vtable
adapter:
    .quad adapter_vtable
factory_vtable:
    .quad query,addref,release
    .quad unsupported,unsupported,unsupported,unsupported
    .quad enum_adapter,unsupported,unsupported,unsupported,unsupported
    .quad enum_adapter,current
adapter_vtable:
    .quad query,addref,release
    .quad unsupported,unsupported,unsupported,unsupported
    .quad enum_output,desc,unsupported,desc1
"#);
