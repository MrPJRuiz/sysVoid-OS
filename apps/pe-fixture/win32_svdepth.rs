#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_svdepth_entry
sysvoid_svdepth_entry:
    push rbx
    push rsi
    push r12
    push r13
    push r14
    sub rsp,448
    mov ecx,2
    call qword ptr [rip+__imp_SvCreateImage]
    test rax,rax
    jz fail_1
    mov rbx,rax
    xor ecx,ecx
    call qword ptr [rip+__imp_SvCreateImage]
    test rax,rax
    jz fail_2
    mov rsi,rax
    mov rcx,rbx
    mov rax,0x300000000
    xor rcx,rax
    call qword ptr [rip+__imp_SvReleaseImage]
    test rax,rax
    jnz fail_5
    lea rdi,[rsp+48]
    xor eax,eax
    mov ecx,48
    rep stosq
    mov qword ptr [rsp+48],1
    mov [rsp+56],rbx
    mov qword ptr [rsp+64],0x201008
    mov qword ptr [rsp+96],4
    mov [rsp+104],rbx
    mov qword ptr [rsp+112],65535
    mov qword ptr [rsp+144],5
    mov [rsp+152],rbx
    mov rax,0x7530041875300404
    mov [rsp+160],rax
    mov rax,0x10000ff75301804
    mov [rsp+168],rax
    mov rax,0x300000002000000
    mov [rsp+176],rax
    mov rax,0x0
    mov [rsp+184],rax
    mov qword ptr [rsp+192],5
    mov [rsp+200],rbx
    mov rax,0xc350041c2710040c
    mov [rsp+208],rax
    mov rax,0x18010202710140c
    mov [rsp+216],rax
    mov rax,0x300040002000004
    mov [rsp+224],rax
    mov rax,0x0
    mov [rsp+232],rax
    mov qword ptr [rsp+240],5
    mov [rsp+248],rbx
    mov rax,0xea60140cea60040c
    mov [rsp+256],rax
    mov rax,0x100ff00ea60041c
    mov [rsp+264],rax
    mov rax,0x300000002000000
    mov [rsp+272],rax
    mov rax,0x0
    mov [rsp+280],rax
    mov qword ptr [rsp+288],0
    mov [rsp+296],rbx
    mov qword ptr [rsp+304],2
    mov qword ptr [rsp+312],1
    mov qword ptr [rsp+336],2
    mov [rsp+344],rsi
    mov [rsp+352],rbx
    mov qword ptr [rsp+384],0
    mov [rsp+392],rsi
    mov qword ptr [rsp+400],0
    mov qword ptr [rsp+408],3
    // Reject malformed late shader (including all preceding commands).
    mov byte ptr [rsp+287],1
    mov ecx,1
    lea rdx,[rsp+48]
    mov r8d,8
    call qword ptr [rip+__imp_SvSubmit]
    test rax,rax
    jnz fail_6
    mov byte ptr [rsp+287],0
    call qword ptr [rip+__imp_SvCompletedFence]
    test rax,rax
    jnz fail_7
    mov ecx,1
    lea rdx,[rsp+48]
    mov r8d,8
    call qword ptr [rip+__imp_SvSubmit]
    cmp eax,1
    jne fail_10
    call qword ptr [rip+__imp_SvCompletedFence]
    cmp rax,1
    jne fail_11
    // Failed output doesn't mutate resources.
    mov rcx,rsi
    mov edx,1
    mov r8d,4096
    call qword ptr [rip+__imp_SvReadPresent]
    test rax,rax
    jnz fail_8
    xor ecx,ecx
    mov edx,4096
    mov r8d,0x3000
    mov r9d,4
    call qword ptr [rip+__imp_VirtualAlloc]
    test rax,rax
    jz fail_3
    mov r12,rax
    mov rcx,rsi
    mov rdx,r12
    mov r8d,4096
    call qword ptr [rip+__imp_SvReadPresent]
    cmp eax,1
    jne fail_12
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
    ja 4f
    mov eax,0xff
4:
    cmp r14d,12
    jb 3f
    cmp ecx,31
    ja 3f
    cmp r14d,20
    jb 5f
    cmp ecx,27
    jbe 3f
5:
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
    jne fail_13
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
    jne fail_14
    mov rcx,rbx
    call qword ptr [rip+__imp_SvReleaseImage]
    cmp eax,1
    jne fail_15
    mov rcx,rbx
    call qword ptr [rip+__imp_SvReleaseImage]
    test rax,rax
    jnz fail_9
    mov ecx,3
    call qword ptr [rip+__imp_SvCreateImage]
    test rax,rax
    jz fail_4
    cmp rax,rbx
    je fail_16
    // Leave two live resources for scheduler teardown.
    call qword ptr [rip+__imp_GetCurrentProcessId]
    mov ecx,eax
    call qword ptr [rip+__imp_ExitProcess]
    ud2
fail_1:
    mov ecx,56833
    jmp fail_exit
fail_2:
    mov ecx,56834
    jmp fail_exit
fail_3:
    mov ecx,56835
    jmp fail_exit
fail_4:
    mov ecx,56836
    jmp fail_exit
fail_5:
    mov ecx,56837
    jmp fail_exit
fail_6:
    mov ecx,56838
    jmp fail_exit
fail_7:
    mov ecx,56839
    jmp fail_exit
fail_8:
    mov ecx,56840
    jmp fail_exit
fail_9:
    mov ecx,56841
    jmp fail_exit
fail_10:
    mov ecx,56842
    jmp fail_exit
fail_11:
    mov ecx,56843
    jmp fail_exit
fail_12:
    mov ecx,56844
    jmp fail_exit
fail_13:
    mov ecx,56845
    jmp fail_exit
fail_14:
    mov ecx,56846
    jmp fail_exit
fail_15:
    mov ecx,56847
    jmp fail_exit
fail_16:
    mov ecx,56848
    jmp fail_exit
fail_exit:
    call qword ptr [rip+__imp_ExitProcess]
    ud2
"#);
