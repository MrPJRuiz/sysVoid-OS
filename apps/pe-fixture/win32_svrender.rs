#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_svrender_entry
sysvoid_svrender_entry:
    push rbx
    push rsi
    push r12
    push r13
    push r14
    sub rsp,320
    mov ecx,2
    call qword ptr [rip+__imp_SvCreateImage]
    test rax,rax
    jz 9f
    mov rbx,rax
    xor ecx,ecx
    call qword ptr [rip+__imp_SvCreateImage]
    test rax,rax
    jz 9f
    mov rsi,rax
    mov rcx,rbx
    mov rax,0x300000000
    xor rcx,rax
    call qword ptr [rip+__imp_SvReleaseImage]
    test rax,rax
    jnz 9f
    // Command records are 48 bytes, with six 64-bit words.
    lea rdi,[rsp+48]
    xor eax,eax
    mov ecx,30
    rep stosq
    mov qword ptr [rsp+48],1
    mov [rsp+56],rbx
    mov qword ptr [rsp+64],0x201008
    mov qword ptr [rsp+96],3
    mov [rsp+104],rbx
    mov rax,0x180404180404
    mov [rsp+112],rax
    // RGB base 32,16,128; x weights 4,0,0; y weights 0,4,0.
    mov rax,0x0400000004801020
    mov [rsp+120],rax
    mov qword ptr [rsp+144],0
    mov [rsp+152],rbx
    mov qword ptr [rsp+160],2
    mov qword ptr [rsp+168],1
    mov qword ptr [rsp+192],2
    mov [rsp+200],rsi
    mov [rsp+208],rbx
    mov qword ptr [rsp+240],0
    mov [rsp+248],rsi
    mov qword ptr [rsp+256],0
    mov qword ptr [rsp+264],3
    // Refuse a late invalid copy without executing the earlier commands.
    mov qword ptr [rsp+208],0
    mov ecx,1
    lea rdx,[rsp+48]
    mov r8d,5
    call qword ptr [rip+__imp_SvSubmit]
    test rax,rax
    jnz 9f
    call qword ptr [rip+__imp_SvCompletedFence]
    test rax,rax
    jnz 9f
    mov [rsp+208],rbx
    mov ecx,1
    lea rdx,[rsp+48]
    mov r8d,5
    call qword ptr [rip+__imp_SvSubmit]
    cmp eax,1
    jne 9f
    call qword ptr [rip+__imp_SvCompletedFence]
    cmp rax,1
    jne 9f
    // Failed output doesn't mutate resources.
    mov rcx,rsi
    mov edx,1
    mov r8d,4096
    call qword ptr [rip+__imp_SvReadPresent]
    test rax,rax
    jnz 9f
    xor ecx,ecx
    mov edx,4096
    mov r8d,0x3000
    mov r9d,4
    call qword ptr [rip+__imp_VirtualAlloc]
    test rax,rax
    jz 9f
    mov r12,rax
    mov rcx,rsi
    mov rdx,r12
    mov r8d,4096
    call qword ptr [rip+__imp_SvReadPresent]
    cmp eax,1
    jne 9f
    xor r13d,r13d
1:
    xor r14d,r14d
2:
    mov eax,0x201008
    cmp r13d,4
    jb 3f
    cmp r14d,4
    jb 3f
    lea ecx,[r13+r14]
    cmp ecx,27
    ja 3f
    lea eax,[4*r14+32]
    lea ecx,[4*r13+16]
    shl ecx,8
    or eax,ecx
    or eax,0x800000
3:
    mov ecx,r13d
    shl ecx,5
    add ecx,r14d
    cmp [r12+4*rcx],eax
    jne 9f
    inc r14d
    cmp r14d,32
    jb 2b
    inc r13d
    cmp r13d,32
    jb 1b
    mov rcx,r12
    xor edx,edx
    mov r8d,0x8000
    call qword ptr [rip+__imp_VirtualFree]
    cmp eax,1
    jne 9f
    mov rcx,rbx
    call qword ptr [rip+__imp_SvReleaseImage]
    cmp eax,1
    jne 9f
    mov rcx,rbx
    call qword ptr [rip+__imp_SvReleaseImage]
    test rax,rax
    jnz 9f
    mov ecx,3
    call qword ptr [rip+__imp_SvCreateImage]
    test rax,rax
    jz 9f
    cmp rax,rbx
    je 9f
    // Leave two live resources for scheduler teardown.
    call qword ptr [rip+__imp_GetCurrentProcessId]
    mov ecx,eax
    call qword ptr [rip+__imp_ExitProcess]
    ud2
9:
    mov ecx,0xdead
    call qword ptr [rip+__imp_ExitProcess]
    ud2
"#);
