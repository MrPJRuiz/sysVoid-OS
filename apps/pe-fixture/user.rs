//! Original import-free PE execution probe: CPL3, Win64 alignment/home space, private data.
#![no_std]
core::arch::global_asm!(r#"
.text
.globl sysvoid_pe_user_entry
sysvoid_pe_user_entry:
    mov ax, cs
    and eax, 3
    cmp eax, 3
    jne 2f
    mov rax, rsp
    and eax, 15
    cmp eax, 8
    jne 2f
    test rcx, rcx
    jne 2f
    test rdx, rdx
    jne 2f
    test r8, r8
    jne 2f
    test r9, r9
    jne 2f
    mov qword ptr [rsp + 8], 17
    mov qword ptr [rsp + 16], 34
    mov qword ptr [rsp + 24], 51
    mov qword ptr [rsp + 32], 68
    mov eax, dword ptr [rsp + 8]
    add eax, dword ptr [rsp + 16]
    add eax, dword ptr [rsp + 24]
    add eax, dword ptr [rsp + 32]
    cmp eax, 170
    jne 2f
    cmp dword ptr [rip + sysvoid_pe_state], 0
    jne 2f
    mov dword ptr [rip + sysvoid_pe_state], 42
    mov eax, dword ptr [rip + sysvoid_pe_state]
    ret
2:
    mov eax, 99
    ret
.data
.p2align 2
sysvoid_pe_state:
    .long 0
"#);
