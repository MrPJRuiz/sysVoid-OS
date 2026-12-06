#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_svperspective_entry
sysvoid_svperspective_entry:
    push rbx
    push rsi
    push r12
    push r13
    push r14
    sub rsp,256
    xor ecx,ecx
    call qword ptr [rip+__imp_SvCreateImage]
    test rax,rax
    jz fail_1
    mov rbx,rax
    xor ecx,ecx
    mov edx,4096
    mov r8d,0x3000
    mov r9d,4
    call qword ptr [rip+__imp_VirtualAlloc]
    test rax,rax
    jz fail_2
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
    mov rcx,rbx
    mov edx,1
    mov r8d,4096
    call qword ptr [rip+__imp_SvUploadImage]
    cmp rax,0
    jne fail_3
    mov dword ptr [r12+4092],0xffffffff
    mov rcx,rbx
    mov rdx,r12
    mov r8d,4096
    call qword ptr [rip+__imp_SvUploadImage]
    cmp rax,0
    jne fail_4
    mov dword ptr [r12+4092],0x801f1f
    mov rcx,rbx
    mov rdx,r12
    mov r8d,4096
    call qword ptr [rip+__imp_SvUploadImage]
    cmp rax,1
    jne fail_5
    call qword ptr [rip+__imp_SvCreateSwapChain]
    cmp rax,1
    jne fail_6
    call qword ptr [rip+__imp_SvCreateSwapChain]
    cmp rax,0
    jne fail_7
    call qword ptr [rip+__imp_SvFrontBuffer]
    cmp rax,0
    jne fail_8
    call qword ptr [rip+__imp_SvBackBuffer]
    test rax,rax
    jz fail_9
    mov r13,rax
    mov rcx,r13
    call qword ptr [rip+__imp_SvReleaseImage]
    cmp rax,0
    jne fail_10
    xor ecx,ecx
    call qword ptr [rip+__imp_SvFlip]
    cmp rax,0
    jne fail_11
    lea rdi,[rsp+48]
    xor eax,eax
    mov ecx,24
    rep stosq
    // Transition texture to shader read.
    mov [rsp+56],rbx
    mov qword ptr [rsp+72],4
    // Clear back image.
    mov qword ptr [rsp+96],1
    mov [rsp+104],r13
    mov qword ptr [rsp+112],0x201008
    // Textured triangle: signed x/y/z, unsigned u/v.
    mov qword ptr [rsp+144],7
    mov [rsp+152],r13
    mov [rsp+160],rbx
    mov rax,0x00000010fff4fff4
    mov [rsp+168],rax
    mov rax,0x00100020ffe80008
    mov [rsp+176],rax
    mov rax,0x100000100004fff4
    mov [rsp+184],rax
    // Transition back buffer to Present.
    mov [rsp+200],r13
    mov qword ptr [rsp+208],2
    mov qword ptr [rsp+216],3
    // Late invalid texture coordinate must reject the whole batch.
    mov byte ptr [rsp+190],32
    mov ecx,1
    lea rdx,[rsp+48]
    mov r8d,4
    call qword ptr [rip+__imp_SvSubmit]
    cmp rax,0
    jne fail_12
    call qword ptr [rip+__imp_SvCompletedFence]
    cmp rax,0
    jne fail_13
    mov byte ptr [rsp+190],0
    mov ecx,1
    lea rdx,[rsp+48]
    mov r8d,4
    call qword ptr [rip+__imp_SvSubmit]
    cmp rax,1
    jne fail_14
    mov ecx,1
    call qword ptr [rip+__imp_SvFlip]
    cmp rax,1
    jne fail_15
    call qword ptr [rip+__imp_SvFrontBuffer]
    test rax,rax
    jz fail_16
    cmp rax,r13
    jne fail_17
    call qword ptr [rip+__imp_SvBackBuffer]
    test rax,rax
    jz fail_18
    cmp rax,r13
    je fail_19
    mov r14,rax
    mov rcx,r13
    call qword ptr [rip+__imp_SvReleaseImage]
    cmp rax,0
    jne fail_20
    mov rcx,r13
    mov rdx,r12
    mov r8d,4096
    call qword ptr [rip+__imp_SvReadPresent]
    cmp rax,1
    jne fail_21
    xor esi,esi
2:
    xor ebx,ebx
3:
    mov eax,0x201008
    cmp esi,4
    jb 4f
    cmp ebx,4
    jb 4f
    lea ecx,[rsi+rbx]
    cmp ecx,23
    ja 4f
    // Independent rational UV expectation at pixel center.
    lea ecx,[2*rbx-7]
    mov r8d,64
    sub r8d,ecx
    mov eax,ecx
    shl eax,4
    xor edx,edx
    div r8d
    mov r9d,eax
    lea eax,[2*rsi-7]
    shl eax,5
    xor edx,edx
    div r8d
    shl eax,8
    or eax,r9d
    or eax,0x800000
4:
    mov ecx,esi
    shl ecx,5
    add ecx,ebx
    cmp [r12+4*rcx],eax
    jne fail_22
    inc ebx
    cmp ebx,32
    jb 3b
    inc esi
    cmp esi,32
    jb 2b
    // A command targeting the published front is forbidden.
    lea rdi,[rsp+48]
    xor eax,eax
    mov ecx,12
    rep stosq
    mov [rsp+56],r13
    mov qword ptr [rsp+64],3
    mov qword ptr [rsp+72],2
    mov ecx,2
    lea rdx,[rsp+48]
    mov r8d,1
    call qword ptr [rip+__imp_SvSubmit]
    cmp rax,0
    jne fail_23
    call qword ptr [rip+__imp_SvCompletedFence]
    cmp rax,1
    jne fail_24
    // Produce the second frame.
    mov qword ptr [rsp+48],1
    mov [rsp+56],r14
    mov qword ptr [rsp+64],0xff00
    mov qword ptr [rsp+72],0
    mov [rsp+104],r14
    mov qword ptr [rsp+112],2
    mov qword ptr [rsp+120],3
    mov ecx,2
    lea rdx,[rsp+48]
    mov r8d,2
    call qword ptr [rip+__imp_SvSubmit]
    cmp rax,1
    jne fail_25
    mov ecx,1
    call qword ptr [rip+__imp_SvFlip]
    cmp rax,0
    jne fail_26
    mov ecx,2
    call qword ptr [rip+__imp_SvFlip]
    cmp rax,1
    jne fail_27
    call qword ptr [rip+__imp_SvFrontBuffer]
    test rax,rax
    jz fail_28
    cmp rax,r14
    jne fail_29
    call qword ptr [rip+__imp_SvBackBuffer]
    test rax,rax
    jz fail_30
    cmp rax,r13
    jne fail_31
    mov rcx,r13
    mov rdx,r12
    mov r8d,4096
    call qword ptr [rip+__imp_SvReadPresent]
    cmp rax,0
    jne fail_32
    mov rcx,r14
    mov rdx,r12
    mov r8d,4096
    call qword ptr [rip+__imp_SvReadPresent]
    cmp rax,1
    jne fail_33
    xor ecx,ecx
5:
    cmp dword ptr [r12+rcx*4],0xff00
    jne fail_34
    inc ecx
    cmp ecx,1024
    jb 5b
    call qword ptr [rip+__imp_SvDestroySwapChain]
    cmp rax,1
    jne fail_35
    call qword ptr [rip+__imp_SvFrontBuffer]
    cmp rax,0
    jne fail_36
    call qword ptr [rip+__imp_SvBackBuffer]
    cmp rax,0
    jne fail_37
    mov rcx,r14
    mov rdx,r12
    mov r8d,4096
    call qword ptr [rip+__imp_SvReadPresent]
    cmp rax,0
    jne fail_38
    mov rcx,r12
    xor edx,edx
    mov r8d,0x8000
    call qword ptr [rip+__imp_VirtualFree]
    cmp rax,1
    jne fail_39
    call qword ptr [rip+__imp_GetCurrentProcessId]
    mov ecx,eax
    call qword ptr [rip+__imp_ExitProcess]
    ud2
fail_1:
    mov ecx,57089
    jmp fail_exit
fail_2:
    mov ecx,57090
    jmp fail_exit
fail_3:
    mov ecx,57091
    jmp fail_exit
fail_4:
    mov ecx,57092
    jmp fail_exit
fail_5:
    mov ecx,57093
    jmp fail_exit
fail_6:
    mov ecx,57094
    jmp fail_exit
fail_7:
    mov ecx,57095
    jmp fail_exit
fail_8:
    mov ecx,57096
    jmp fail_exit
fail_9:
    mov ecx,57097
    jmp fail_exit
fail_10:
    mov ecx,57098
    jmp fail_exit
fail_11:
    mov ecx,57099
    jmp fail_exit
fail_12:
    mov ecx,57100
    jmp fail_exit
fail_13:
    mov ecx,57101
    jmp fail_exit
fail_14:
    mov ecx,57102
    jmp fail_exit
fail_15:
    mov ecx,57103
    jmp fail_exit
fail_16:
    mov ecx,57104
    jmp fail_exit
fail_17:
    mov ecx,57105
    jmp fail_exit
fail_18:
    mov ecx,57106
    jmp fail_exit
fail_19:
    mov ecx,57107
    jmp fail_exit
fail_20:
    mov ecx,57108
    jmp fail_exit
fail_21:
    mov ecx,57109
    jmp fail_exit
fail_22:
    mov ecx,57110
    jmp fail_exit
fail_23:
    mov ecx,57111
    jmp fail_exit
fail_24:
    mov ecx,57112
    jmp fail_exit
fail_25:
    mov ecx,57113
    jmp fail_exit
fail_26:
    mov ecx,57114
    jmp fail_exit
fail_27:
    mov ecx,57115
    jmp fail_exit
fail_28:
    mov ecx,57116
    jmp fail_exit
fail_29:
    mov ecx,57117
    jmp fail_exit
fail_30:
    mov ecx,57118
    jmp fail_exit
fail_31:
    mov ecx,57119
    jmp fail_exit
fail_32:
    mov ecx,57120
    jmp fail_exit
fail_33:
    mov ecx,57121
    jmp fail_exit
fail_34:
    mov ecx,57122
    jmp fail_exit
fail_35:
    mov ecx,57123
    jmp fail_exit
fail_36:
    mov ecx,57124
    jmp fail_exit
fail_37:
    mov ecx,57125
    jmp fail_exit
fail_38:
    mov ecx,57126
    jmp fail_exit
fail_39:
    mov ecx,57127
    jmp fail_exit
fail_exit:
    call qword ptr [rip+__imp_ExitProcess]
    ud2
"#);
