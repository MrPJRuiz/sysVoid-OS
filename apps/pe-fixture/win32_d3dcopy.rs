#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_d3dcopy_entry
sysvoid_d3dcopy_entry:
    push rbx
    push rsi
    push r12
    push r13
    push r14
    push r15
    push rdi
    sub rsp,256
    lea rcx,[rip+device_iid]
    lea rdx,[rsp+64]
    call qword ptr [rip+__imp_SvCreateExperimentalD3D12Device]
    cmp eax,0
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
    mov rcx,rbx
    lea rdx,[rip+properties]
    xor r8d,r8d
    lea r9,[rip+description]
    mov qword ptr [rsp+32],0
    mov qword ptr [rsp+40],0
    lea rax,[rip+resource_iid]
    mov [rsp+48],rax
    lea rax,[rsp+112]
    mov [rsp+56],rax
    mov rax,[rbx]
    call qword ptr [rax+216]
    cmp eax,0
    jne fail_5
    mov r14,[rsp+112]
    mov rcx,rbx
    lea rdx,[rip+properties]
    xor r8d,r8d
    lea r9,[rip+description]
    mov qword ptr [rsp+32],0
    mov qword ptr [rsp+40],0
    lea rax,[rip+resource_iid]
    mov [rsp+48],rax
    lea rax,[rsp+120]
    mov [rsp+56],rax
    mov rax,[rbx]
    call qword ptr [rax+216]
    cmp eax,0
    jne fail_6
    mov r15,[rsp+120]
    cmp r14,r15
    je fail_7
    mov dword ptr [rsp+224],0x12345678
    mov rcx,r14
    mov edx,60
    lea r8,[rsp+224]
    mov r9d,4
    call qword ptr [rip+__imp_SvWriteExperimentalBuffer]
    cmp eax,0
    jne fail_8
    lea rdi,[rsp+128]
    xor eax,eax
    mov ecx,8
    rep stosq
    mov [rsp+136],r14
    mov dword ptr [rsp+144],-1
    mov dword ptr [rsp+152],0x800
    mov [rsp+168],r15
    mov dword ptr [rsp+176],-1
    mov dword ptr [rsp+184],0x400
    mov rcx,r13
    mov edx,2
    lea r8,[rsp+128]
    mov rax,[r13]
    call qword ptr [rax+208]
    mov rcx,r13
    mov rdx,r15
    mov r8d,4
    mov r9,r14
    mov qword ptr [rsp+32],60
    mov qword ptr [rsp+40],4
    mov rax,[r13]
    call qword ptr [rax+120]
    mov rcx,r13

    mov rax,[r13]
    call qword ptr [rax+72]
    cmp eax,0
    jne fail_9
    mov rcx,r15
    mov edx,4
    lea r8,[rsp+228]
    mov r9d,4
    call qword ptr [rip+__imp_SvReadExperimentalBuffer]
    cmp eax,0
    jne fail_10
    cmp dword ptr [rsp+228],0
    jne fail_11
    mov rcx,rsi
    mov edx,1
    lea r8,[rsp+88]
    mov rax,[rsi]
    call qword ptr [rax+80]
    mov rcx,rbx

    mov rax,[rbx]
    call qword ptr [rax+296]
    cmp eax,0
    jne fail_12
    mov rcx,r15
    mov edx,4
    lea r8,[rsp+228]
    mov r9d,4
    call qword ptr [rip+__imp_SvReadExperimentalBuffer]
    cmp eax,0
    jne fail_13
    cmp dword ptr [rsp+228],0x12345678
    jne fail_14
    mov rcx,r12

    mov rax,[r12]
    call qword ptr [rax+64]
    cmp eax,0
    jne fail_15
    mov rcx,r13
    mov rdx,r12
    xor r8d,r8d
    mov rax,[r13]
    call qword ptr [rax+80]
    cmp eax,0
    jne fail_16
    mov dword ptr [rsp+224],0x55667788
    mov rcx,r14
    mov edx,60
    lea r8,[rsp+224]
    mov r9d,4
    call qword ptr [rip+__imp_SvWriteExperimentalBuffer]
    cmp eax,0
    jne fail_17
    mov rcx,r13
    mov rdx,r15
    mov r8d,4
    mov r9,r14
    mov qword ptr [rsp+32],60
    mov qword ptr [rsp+40],4
    mov rax,[r13]
    call qword ptr [rax+120]
    mov dword ptr [rsp+184],0x800
    mov rcx,r13
    mov edx,1
    lea r8,[rsp+160]
    mov rax,[r13]
    call qword ptr [rax+208]
    mov rcx,r13

    mov rax,[r13]
    call qword ptr [rax+72]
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
    mov rcx,r15
    mov edx,4
    lea r8,[rsp+228]
    mov r9d,4
    call qword ptr [rip+__imp_SvReadExperimentalBuffer]
    cmp eax,0
    jne fail_20
    cmp dword ptr [rsp+228],0x12345678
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
    mov rcx,r15

    mov rax,[r15]
    call qword ptr [rax+16]
    cmp eax,0
    jne fail_26
    mov rcx,rbx

    mov rax,[rbx]
    call qword ptr [rax+16]
    cmp eax,0
    jne fail_27
    call qword ptr [rip+__imp_GetCurrentProcessId]
    mov ecx,eax
    call qword ptr [rip+__imp_ExitProcess]
    ud2
fail_1:
    mov ecx,55809
    jmp fail_exit
fail_2:
    mov ecx,55810
    jmp fail_exit
fail_3:
    mov ecx,55811
    jmp fail_exit
fail_4:
    mov ecx,55812
    jmp fail_exit
fail_5:
    mov ecx,55813
    jmp fail_exit
fail_6:
    mov ecx,55814
    jmp fail_exit
fail_7:
    mov ecx,55815
    jmp fail_exit
fail_8:
    mov ecx,55816
    jmp fail_exit
fail_9:
    mov ecx,55817
    jmp fail_exit
fail_10:
    mov ecx,55818
    jmp fail_exit
fail_11:
    mov ecx,55819
    jmp fail_exit
fail_12:
    mov ecx,55820
    jmp fail_exit
fail_13:
    mov ecx,55821
    jmp fail_exit
fail_14:
    mov ecx,55822
    jmp fail_exit
fail_15:
    mov ecx,55823
    jmp fail_exit
fail_16:
    mov ecx,55824
    jmp fail_exit
fail_17:
    mov ecx,55825
    jmp fail_exit
fail_18:
    mov ecx,55826
    jmp fail_exit
fail_19:
    mov ecx,55827
    jmp fail_exit
fail_20:
    mov ecx,55828
    jmp fail_exit
fail_21:
    mov ecx,55829
    jmp fail_exit
fail_22:
    mov ecx,55830
    jmp fail_exit
fail_23:
    mov ecx,55831
    jmp fail_exit
fail_24:
    mov ecx,55832
    jmp fail_exit
fail_25:
    mov ecx,55833
    jmp fail_exit
fail_26:
    mov ecx,55834
    jmp fail_exit
fail_27:
    mov ecx,55835
    jmp fail_exit
fail_exit:
    call qword ptr [rip+__imp_ExitProcess]
    ud2
.section .rdata,"dr"
.p2align 3
properties:
    .long 1,0,0,1,1
.p2align 3
description:
    .long 1,0
    .quad 0,64
    .long 1
    .short 1,1
    .long 0,1,0,1,0,0
heap_desc:
    .long 0,4,0,0
device_iid:
    .byte 0xf1,0x19,0x98,0x18,0xb6,0x1d,0x57,0x4b,0xbe,0x54,0x18,0x21,0x33,0x9b,0x85,0xf7
resource_iid:
    .byte 0xbe,0x42,0x64,0x69,0x2e,0xa7,0x59,0x40,0xbc,0x79,0x5b,0x5c,0x98,0x04,0x0f,0xad
queue_iid:
    .byte 0xa6,0x70,0xc8,0x0e,0x7e,0x5d,0x22,0x4c,0x8c,0xfc,0x5b,0xaa,0xe0,0x76,0x16,0xed
alloc_iid:
    .byte 0xe4,0xde,0x02,0x61,0x59,0xaf,0x09,0x4b,0xb9,0x99,0xb4,0x4d,0x73,0xf0,0x9b,0x24
list_iid:
    .byte 0x0f,0x0d,0x16,0x5b,0x1b,0xac,0x85,0x41,0x8b,0xa8,0xb3,0xae,0x42,0xa5,0xa4,0x55
"#);
