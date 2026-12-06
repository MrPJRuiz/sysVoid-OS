#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_D3D12CreateDevice
sysvoid_D3D12CreateDevice:
    mov eax,95
    int 0x80
    ret
.globl sysvoid_SvCreateExperimentalD3D12Device
sysvoid_SvCreateExperimentalD3D12Device:
    lea r8,[rip+device]
    lea r9,[rip+fence]
    mov eax,107
    int 0x80
    ret
query:
    mov eax,108
    int 0x80
    ret
addref:
    mov eax,109
    int 0x80
    ret
release:
    mov eax,110
    int 0x80
    ret
node_count:
    mov eax,111
    int 0x80
    ret
create_fence:
    mov r10,[rsp+40]
    mov eax,112
    int 0x80
    ret
get_device:
    mov eax,113
    int 0x80
    ret
completed:
    mov eax,114
    int 0x80
    ret
signal:
    mov eax,115
    int 0x80
    ret
event:
    mov eax,116
    int 0x80
    ret
removed:
    mov eax,117
    int 0x80
    ret
unsupported:
    mov eax,0x80004001
    ret
.section .rdata,"dr"
.p2align 3
device:
    .quad device_table
fence:
    .quad fence_table
device_table:
    .quad query
    .quad addref
    .quad release
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad node_count
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad create_fence
    .quad removed
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
fence_table:
    .quad query
    .quad addref
    .quad release
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad unsupported
    .quad get_device
    .quad completed
    .quad event
    .quad signal
"#);
