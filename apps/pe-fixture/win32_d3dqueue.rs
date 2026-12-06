#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_d3dqueue_entry
sysvoid_d3dqueue_entry:
    push rbx
    push rsi
    push r12
    push r13
    push r14
    sub rsp,160
    lea rcx,[rip+device_iid]
    lea rdx,[rsp+64]
    call qword ptr [rip+__imp_SvCreateExperimentalD3D12Device]
    test eax,eax
    jne fail_1
    mov rbx,[rsp+64]
    mov qword ptr [rsp+96],0
    mov qword ptr [rsp+104],0
    mov rcx,rbx
    lea rdx,[rsp+96]
    lea r8,[rip+queue_iid]
    lea r9,[rsp+72]
    mov rax,[rbx]
    call qword ptr [rax+64]
    cmp eax,0
    jne fail_2
    mov rsi,[rsp+72]
    mov rcx,rbx
    xor edx,edx
    lea r8,[rip+alloc_iid]
    lea r9,[rsp+80]
    mov rax,[rbx]
    call qword ptr [rax+72]
    cmp eax,0
    jne fail_3
    mov r12,[rsp+80]
    mov rcx,rbx
    xor edx,edx
    xor r8d,r8d
    mov r9,r12
    mov qword ptr [rsp+32],0
    lea rax,[rip+list_iid]
    mov [rsp+40],rax
    lea rax,[rsp+88]
    mov [rsp+48],rax
    mov rax,[rbx]
    call qword ptr [rax+96]
    cmp eax,0
    jne fail_4
    mov r13,[rsp+88]
    mov rcx,r13

    mov rax,[r13]
    call qword ptr [rax+64]
    cmp eax,0
    jne fail_5
    mov rcx,r12

    mov rax,[r12]
    call qword ptr [rax+64]
    cmp eax,0x80004005
    jne fail_6
    mov rcx,r13

    mov rax,[r13]
    call qword ptr [rax+72]
    cmp eax,0
    jne fail_7
    mov rcx,rsi
    mov edx,1
    lea r8,[rsp+88]
    mov rax,[rsi]
    call qword ptr [rax+80]
    mov rcx,rbx

    mov rax,[rbx]
    call qword ptr [rax+296]
    cmp eax,0
    jne fail_8
    mov rcx,rbx
    xor edx,edx
    xor r8d,r8d
    lea r9,[rip+fence_iid]
    lea rax,[rsp+112]
    mov [rsp+32],rax
    mov rax,[rbx]
    call qword ptr [rax+288]
    cmp eax,0
    jne fail_9
    mov r14,[rsp+112]
    mov rcx,rsi
    mov rdx,r14
    mov r8d,42
    mov rax,[rsi]
    call qword ptr [rax+112]
    cmp eax,0
    jne fail_10
    mov rcx,r14

    mov rax,[r14]
    call qword ptr [rax+64]
    cmp eax,42
    jne fail_11
    mov rcx,rsi
    mov rdx,r14
    mov r8d,42
    mov rax,[rsi]
    call qword ptr [rax+120]
    cmp eax,0
    jne fail_12
    mov rcx,rsi
    mov rdx,r14
    mov r8d,43
    mov rax,[rsi]
    call qword ptr [rax+120]
    cmp eax,0x80004001
    jne fail_13
    mov rcx,r12

    mov rax,[r12]
    call qword ptr [rax+64]
    cmp eax,0
    jne fail_14
    mov rcx,r13
    mov rdx,r12
    xor r8d,r8d
    mov rax,[r13]
    call qword ptr [rax+80]
    cmp eax,0
    jne fail_15
    mov rcx,r13

    mov rax,[r13]
    call qword ptr [rax+72]
    cmp eax,0
    jne fail_16
    mov rcx,rsi
    mov edx,1
    lea r8,[rsp+88]
    mov rax,[rsi]
    call qword ptr [rax+80]
    mov rcx,rbx

    mov rax,[rbx]
    call qword ptr [rax+296]
    cmp eax,0
    jne fail_17
    mov rcx,r12

    mov rax,[r12]
    call qword ptr [rax+64]
    cmp eax,0
    jne fail_18
    mov rcx,rsi
    mov edx,1
    lea r8,[rsp+88]
    mov rax,[rsi]
    call qword ptr [rax+80]
    mov rcx,rbx

    mov rax,[rbx]
    call qword ptr [rax+296]
    cmp eax,0x887a0005
    jne fail_19
    mov rcx,rsi
    mov rdx,r14
    mov r8d,99
    mov rax,[rsi]
    call qword ptr [rax+112]
    cmp eax,0x887a0005
    jne fail_20
    mov rcx,r14

    mov rax,[r14]
    call qword ptr [rax+64]
    cmp eax,42
    jne fail_21
    mov rcx,r13

    mov rax,[r13]
    call qword ptr [rax+16]
    cmp eax,0
    jne fail_22
    mov rcx,r12

    mov rax,[r12]
    call qword ptr [rax+16]
    cmp eax,0
    jne fail_23
    mov rcx,rsi

    mov rax,[rsi]
    call qword ptr [rax+16]
    cmp eax,0
    jne fail_24
    mov rcx,r14

    mov rax,[r14]
    call qword ptr [rax+16]
    cmp eax,0
    jne fail_25
    mov rcx,rbx

    mov rax,[rbx]
    call qword ptr [rax+16]
    cmp eax,0
    jne fail_26
    call qword ptr [rip+__imp_GetCurrentProcessId]
    mov ecx,eax
    call qword ptr [rip+__imp_ExitProcess]
    ud2
fail_1:
    mov ecx,55297
    jmp fail_exit
fail_2:
    mov ecx,55298
    jmp fail_exit
fail_3:
    mov ecx,55299
    jmp fail_exit
fail_4:
    mov ecx,55300
    jmp fail_exit
fail_5:
    mov ecx,55301
    jmp fail_exit
fail_6:
    mov ecx,55302
    jmp fail_exit
fail_7:
    mov ecx,55303
    jmp fail_exit
fail_8:
    mov ecx,55304
    jmp fail_exit
fail_9:
    mov ecx,55305
    jmp fail_exit
fail_10:
    mov ecx,55306
    jmp fail_exit
fail_11:
    mov ecx,55307
    jmp fail_exit
fail_12:
    mov ecx,55308
    jmp fail_exit
fail_13:
    mov ecx,55309
    jmp fail_exit
fail_14:
    mov ecx,55310
    jmp fail_exit
fail_15:
    mov ecx,55311
    jmp fail_exit
fail_16:
    mov ecx,55312
    jmp fail_exit
fail_17:
    mov ecx,55313
    jmp fail_exit
fail_18:
    mov ecx,55314
    jmp fail_exit
fail_19:
    mov ecx,55315
    jmp fail_exit
fail_20:
    mov ecx,55316
    jmp fail_exit
fail_21:
    mov ecx,55317
    jmp fail_exit
fail_22:
    mov ecx,55318
    jmp fail_exit
fail_23:
    mov ecx,55319
    jmp fail_exit
fail_24:
    mov ecx,55320
    jmp fail_exit
fail_25:
    mov ecx,55321
    jmp fail_exit
fail_26:
    mov ecx,55322
    jmp fail_exit
fail_exit:
    call qword ptr [rip+__imp_ExitProcess]
    ud2
.section .rdata,"dr"
.p2align 3
device_iid:
    .byte 0xf1,0x19,0x98,0x18,0xb6,0x1d,0x57,0x4b,0xbe,0x54,0x18,0x21,0x33,0x9b,0x85,0xf7
fence_iid:
    .byte 0xcf,0x3d,0x75,0x0a,0xd8,0xc4,0x91,0x4b,0xad,0xf6,0xbe,0x5a,0x60,0xd9,0x5a,0x76
queue_iid:
    .byte 0xa6,0x70,0xc8,0x0e,0x7e,0x5d,0x22,0x4c,0x8c,0xfc,0x5b,0xaa,0xe0,0x76,0x16,0xed
alloc_iid:
    .byte 0xe4,0xde,0x02,0x61,0x59,0xaf,0x09,0x4b,0xb9,0x99,0xb4,0x4d,0x73,0xf0,0x9b,0x24
list_iid:
    .byte 0x0f,0x0d,0x16,0x5b,0x1b,0xac,0x85,0x41,0x8b,0xa8,0xb3,0xae,0x42,0xa5,0xa4,0x55
"#);
