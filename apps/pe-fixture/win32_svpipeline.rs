#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_svpipeline_entry
sysvoid_svpipeline_entry:
    push rbx
    push rsi
    push r12
    push r13
    push r14
    sub rsp,256
    // Synthetic structurally valid container; never execute its bitcode.
    lea rcx,[rip+shader]
    mov edx,88
    lea r8,[rsp+48]
    call qword ptr [rip+__imp_SvInspectShader]
    cmp eax,1
    jne fail
    cmp dword ptr [rsp+48],1
    jne fail
    cmp dword ptr [rsp+52],0x60
    jne fail
    cmp dword ptr [rsp+56],0x100
    jne fail
    cmp dword ptr [rsp+60],72
    jne fail
    cmp dword ptr [rsp+64],4
    jne fail
    cmp dword ptr [rsp+68],1
    jne fail
    lea rcx,[rip+shader]
    mov edx,87
    lea r8,[rsp+48]
    call qword ptr [rip+__imp_SvInspectShader]
    test eax,eax
    jnz fail
    lea rcx,[rip+shader]
    mov edx,88
    mov r8,1
    call qword ptr [rip+__imp_SvInspectShader]
    test eax,eax
    jnz fail
    xor ecx,ecx
    mov edx,4096
    mov r8d,0x3000
    mov r9d,4
    call qword ptr [rip+__imp_VirtualAlloc]
    test rax,rax
    jz fail
    mov r12,rax
    xor ecx,ecx
1:
    mov eax,ecx
    and eax,31
    mov edx,ecx
    shr edx,5
    shl edx,8
    or eax,edx
    or eax,0x800000
    mov [r12+rcx*4],eax
    inc ecx
    cmp ecx,1024
    jb 1b
    xor ecx,ecx
    call qword ptr [rip+__imp_SvCreateImage]
    test rax,rax
    jz fail
    mov rbx,rax
    mov rcx,rbx
    mov rdx,r12
    mov r8d,4096
    call qword ptr [rip+__imp_SvUploadImage]
    cmp eax,1
    jne fail
    call qword ptr [rip+__imp_SvCreateSwapChain]
    cmp eax,1
    jne fail
    call qword ptr [rip+__imp_SvCreateSwapChain]
    test eax,eax
    jnz fail
    call qword ptr [rip+__imp_SvFrontBuffer]
    test rax,rax
    jnz fail
    call qword ptr [rip+__imp_SvBackBuffer]
    test rax,rax
    jz fail
    mov rsi,rax
    // Cannot independently release chain-owned images.
    mov rcx,rsi
    call qword ptr [rip+__imp_SvReleaseImage]
    test eax,eax
    jnz fail
    lea rdi,[rsp+48]
    xor eax,eax
    mov ecx,24
    rep stosq
    // Barrier: texture CopyDest -> ShaderRead.
    mov [rsp+56],rbx
    mov qword ptr [rsp+72],4
    // Clear and textured triangle.
    mov qword ptr [rsp+96],1
    mov [rsp+104],rsi
    mov qword ptr [rsp+112],0x201008
    mov qword ptr [rsp+144],6
    mov [rsp+152],rsi
    mov [rsp+160],rbx
    mov rax,0xfff4fff4
    mov [rsp+168],rax
    mov rax,0x100000fff40004
    mov [rsp+176],rax
    mov rax,0x100000000004fff4
    mov [rsp+184],rax
    // Barrier: back buffer RenderTarget -> Present.
    mov [rsp+200],rsi
    mov qword ptr [rsp+208],2
    mov qword ptr [rsp+216],3
    // Reject invalid UV and preserve fence and states.
    mov byte ptr [rsp+190],255
    mov ecx,1
    lea rdx,[rsp+48]
    mov r8d,4
    call qword ptr [rip+__imp_SvSubmit]
    test eax,eax
    jnz fail
    call qword ptr [rip+__imp_SvCompletedFence]
    test rax,rax
    jnz fail
    mov byte ptr [rsp+190],0
    mov ecx,1
    lea rdx,[rsp+48]
    mov r8d,4
    call qword ptr [rip+__imp_SvSubmit]
    cmp eax,1
    jne fail
    mov ecx,1
    call qword ptr [rip+__imp_SvFlip]
    cmp eax,1
    jne fail
    call qword ptr [rip+__imp_SvFrontBuffer]
    cmp rax,rsi
    jne fail
    mov rcx,rsi
    mov rdx,r12
    mov r8d,4096
    call qword ptr [rip+__imp_SvReadPresent]
    cmp eax,1
    jne fail
    xor r13d,r13d
2:
    xor r14d,r14d
3:
    mov eax,0x201008
    cmp r13d,4
    jb 4f
    cmp r14d,4
    jb 4f
    lea ecx,[r13+r14]
    cmp ecx,23
    ja 4f
    lea eax,[r14-4]
    lea ecx,[r13-4]
    shl ecx,8
    or eax,ecx
    or eax,0x800000
4:
    mov ecx,r13d
    shl ecx,5
    add ecx,r14d
    cmp [r12+rcx*4],eax
    jne fail
    inc r14d
    cmp r14d,32
    jb 3b
    inc r13d
    cmp r13d,32
    jb 2b
    // Front buffer cannot be transitioned or written by guest.
    lea rdi,[rsp+48]
    xor eax,eax
    mov ecx,12
    rep stosq
    mov [rsp+56],rsi
    mov qword ptr [rsp+64],3
    mov qword ptr [rsp+72],2
    mov ecx,2
    lea rdx,[rsp+48]
    mov r8d,1
    call qword ptr [rip+__imp_SvSubmit]
    test eax,eax
    jnz fail
    call qword ptr [rip+__imp_SvBackBuffer]
    test rax,rax
    jz fail
    cmp rax,rsi
    je fail
    mov r13,rax
    lea rdi,[rsp+48]
    xor eax,eax
    mov ecx,12
    rep stosq
    mov qword ptr [rsp+48],1
    mov [rsp+56],r13
    mov qword ptr [rsp+64],0xff00
    mov [rsp+104],r13
    mov qword ptr [rsp+112],2
    mov qword ptr [rsp+120],3
    mov ecx,2
    lea rdx,[rsp+48]
    mov r8d,2
    call qword ptr [rip+__imp_SvSubmit]
    cmp eax,1
    jne fail
    call qword ptr [rip+__imp_SvFrontBuffer]
    cmp rax,rsi
    jne fail
    mov ecx,2
    call qword ptr [rip+__imp_SvFlip]
    cmp eax,1
    jne fail
    call qword ptr [rip+__imp_SvFrontBuffer]
    cmp rax,r13
    jne fail
    call qword ptr [rip+__imp_SvBackBuffer]
    cmp rax,rsi
    jne fail
    mov rcx,rsi
    mov rdx,r12
    mov r8d,4096
    call qword ptr [rip+__imp_SvReadPresent]
    test eax,eax
    jnz fail
    mov rcx,r13
    mov rdx,r12
    mov r8d,4096
    call qword ptr [rip+__imp_SvReadPresent]
    cmp eax,1
    jne fail
    xor ecx,ecx
5:
    cmp dword ptr [r12+rcx*4],0xff00
    jne fail
    inc ecx
    cmp ecx,1024
    jb 5b
    call qword ptr [rip+__imp_SvDestroySwapChain]
    cmp eax,1
    jne fail
    call qword ptr [rip+__imp_SvBackBuffer]
    test rax,rax
    jnz fail
    mov rcx,rbx
    call qword ptr [rip+__imp_SvReleaseImage]
    cmp eax,1
    jne fail
    mov rcx,r12
    xor edx,edx
    mov r8d,0x8000
    call qword ptr [rip+__imp_VirtualFree]
    cmp eax,1
    jne fail
    call qword ptr [rip+__imp_GetCurrentProcessId]
    mov ecx,eax
    call qword ptr [rip+__imp_ExitProcess]
    ud2
fail:
    mov ecx,0xdead
    call qword ptr [rip+__imp_ExitProcess]
    ud2
.section .rdata,"dr"
.p2align 2
shader:
    .ascii "DXBC"
    .zero 16
    .long 1,88,2,40,76
    .ascii "DXIL"
    .long 28,0x00010060,7
    .ascii "DXIL"
    .long 0x100,16,4
    .byte 0x42,0x43,0xc0,0xde
    .ascii "RTS0"
    .long 4,0
"#);
