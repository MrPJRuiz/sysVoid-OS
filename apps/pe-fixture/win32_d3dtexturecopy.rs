#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_d3dtexturecopy_entry
sysvoid_d3dtexturecopy_entry:
    push rbx
    push rsi
    push r12
    push r13
    push r14
    push r15
    push rdi
    sub rsp,640
    mov dword ptr [rsp+480],0
    lea rcx,[rip+device_iid]
    lea rdx,[rsp+64]
    call qword ptr [rip+__imp_SvCreateExperimentalD3D12Device]
    cmp eax,0
    jne fail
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
    jne fail
    mov rsi,[rsp+72]
    mov rcx,rbx
    xor edx,edx
    lea r8,[rip+alloc_iid]
    lea r9,[rsp+80]
    mov rax,[rbx]
    call qword ptr [rax+72]
    cmp eax,0
    jne fail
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
    jne fail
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
    jne fail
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
    jne fail
    mov r15,[rsp+120]
    cmp r14,r15
    je fail
    // Two RGBA8 textures, a two-slot RTV heap, and original software clears.
    mov rcx,rbx
    lea rdx,[rip+rtv_heap_desc]
    lea r8,[rip+heap_iid]
    lea r9,[rsp+128]
    mov rax,[rbx]
    call qword ptr [rax+112]
    test eax,eax
    jnz fail
    mov rcx,[rsp+128]
    call qword ptr [rip+__imp_SvExperimentalCpuDescriptorStart]
    mov [rsp+136],rax
    add rax,32
    mov [rsp+144],rax
    mov rcx,rbx
    mov rdx,r14
    xor r8d,r8d
    mov r9,[rsp+136]
    mov rax,[rbx]
    call qword ptr [rax+160]
    mov rcx,rbx
    mov rdx,r15
    xor r8d,r8d
    mov r9,[rsp+144]
    mov rax,[rbx]
    call qword ptr [rax+160]
    mov dword ptr [rsp+480],1
    mov qword ptr [rsp+288],0
    mov [rsp+296],r14
    mov dword ptr [rsp+304],-1
    mov dword ptr [rsp+308],0
    mov dword ptr [rsp+312],4
    mov dword ptr [rsp+316],0
    mov qword ptr [rsp+320],0
    mov [rsp+328],r15
    mov dword ptr [rsp+336],-1
    mov dword ptr [rsp+340],0
    mov dword ptr [rsp+344],4
    mov dword ptr [rsp+348],0
    mov rcx,r13
    mov edx,2
    lea r8,[rsp+288]
    mov rax,[r13]
    call qword ptr [rax+208]
    mov rcx,r13
    mov rdx,[rsp+136]
    lea r8,[rip+red]
    xor r9d,r9d
    mov qword ptr [rsp+32],0
    mov rax,[r13]
    call qword ptr [rax+384]
    mov rcx,r13
    mov rdx,[rsp+144]
    lea r8,[rip+blue]
    xor r9d,r9d
    mov qword ptr [rsp+32],0
    mov rax,[r13]
    call qword ptr [rax+384]
    mov qword ptr [rsp+288],0
    mov [rsp+296],r14
    mov dword ptr [rsp+304],-1
    mov dword ptr [rsp+308],4
    mov dword ptr [rsp+312],2048
    mov dword ptr [rsp+316],0
    mov qword ptr [rsp+320],0
    mov [rsp+328],r15
    mov dword ptr [rsp+336],-1
    mov dword ptr [rsp+340],4
    mov dword ptr [rsp+344],1024
    mov dword ptr [rsp+348],0
    mov rcx,r13
    mov edx,2
    lea r8,[rsp+288]
    mov rax,[r13]
    call qword ptr [rax+208]
    lea rdi,[rsp+160]
    xor eax,eax
    mov ecx,12
    rep stosq
    mov [rsp+160],r15
    mov [rsp+208],r14
    mov dword ptr [rsp+256],4
    mov dword ptr [rsp+260],6
    mov dword ptr [rsp+264],0
    mov dword ptr [rsp+268],12
    mov dword ptr [rsp+272],14
    mov dword ptr [rsp+276],1
    mov rcx,r13
    lea rdx,[rsp+160]
    mov r8d,10
    mov r9d,16
    mov qword ptr [rsp+32],0
    lea rax,[rsp+208]
    mov [rsp+40],rax
    lea rax,[rsp+256]
    mov [rsp+48],rax
    mov rax,[r13]
    call qword ptr [rax+128]
    // Recorded location and box values must be owned by the command.
    mov qword ptr [rsp+160],0
    mov qword ptr [rsp+208],0
    mov dword ptr [rsp+256],99
    mov rcx,r13
    mov rax,[r13]
    call qword ptr [rax+72]
    test eax,eax
    jnz fail
    mov rcx,r15
    mov edx,2088
    lea r8,[rsp+352]
    mov r9d,4
    call qword ptr [rip+__imp_SvReadExperimentalBuffer]
    test eax,eax
    jnz fail
    cmp dword ptr [rsp+352],0
    jne fail
    mov rcx,rsi
    mov edx,1
    lea r8,[rsp+88]
    mov rax,[rsi]
    call qword ptr [rax+80]
    mov rcx,rbx
    mov rax,[rbx]
    call qword ptr [rax+296]
    test eax,eax
    jnz fail
    xor edi,edi
row_1:
    mov rcx,r15
    mov edx,edi
    shl edx,7
    lea r8,[rsp+352]
    mov r9d,128
    call qword ptr [rip+__imp_SvReadExperimentalBuffer]
    test eax,eax
    jnz fail
    xor ecx,ecx
pixel_1:
    mov eax,0xffff0000
    cmp ecx,10
    jb check_1
    cmp ecx,18
    jae check_1
    cmp edi,16
    jb check_1
    cmp edi,24
    jae check_1
    mov eax,0xff0000ff
check_1:
    cmp [rsp+352+rcx*4],eax
    jne fail
    inc ecx
    cmp ecx,32
    jb pixel_1
    inc edi
    cmp edi,32
    jb row_1
    mov dword ptr [rsp+480],2
    mov rcx,r12
    mov rax,[r12]
    call qword ptr [rax+64]
    test eax,eax
    jnz fail
    mov rcx,r13
    mov rdx,r12
    xor r8d,r8d
    mov rax,[r13]
    call qword ptr [rax+80]
    test eax,eax
    jnz fail
    mov qword ptr [rsp+288],0
    mov [rsp+296],r14
    mov dword ptr [rsp+304],-1
    mov dword ptr [rsp+308],2048
    mov dword ptr [rsp+312],1024
    mov dword ptr [rsp+316],0
    mov qword ptr [rsp+320],0
    mov [rsp+328],r15
    mov dword ptr [rsp+336],-1
    mov dword ptr [rsp+340],1024
    mov dword ptr [rsp+344],2048
    mov dword ptr [rsp+348],0
    mov rcx,r13
    mov edx,2
    lea r8,[rsp+288]
    mov rax,[r13]
    call qword ptr [rax+208]
    lea rdi,[rsp+160]
    xor eax,eax
    mov ecx,12
    rep stosq
    mov [rsp+160],r14
    mov [rsp+208],r15
    mov dword ptr [rsp+256],8
    mov dword ptr [rsp+260],14
    mov dword ptr [rsp+264],0
    mov dword ptr [rsp+268],20
    mov dword ptr [rsp+272],26
    mov dword ptr [rsp+276],1
    mov rcx,r13
    lea rdx,[rsp+160]
    mov r8d,2
    mov r9d,3
    mov qword ptr [rsp+32],0
    lea rax,[rsp+208]
    mov [rsp+40],rax
    lea rax,[rsp+256]
    mov [rsp+48],rax
    mov rax,[r13]
    call qword ptr [rax+128]
    mov rcx,r13
    mov rax,[r13]
    call qword ptr [rax+72]
    test eax,eax
    jnz fail
    mov rcx,rsi
    mov edx,1
    lea r8,[rsp+88]
    mov rax,[rsi]
    call qword ptr [rax+80]
    mov rcx,rbx
    mov rax,[rbx]
    call qword ptr [rax+296]
    test eax,eax
    jnz fail
    xor edi,edi
row_2:
    mov rcx,r14
    mov edx,edi
    shl edx,7
    lea r8,[rsp+352]
    mov r9d,128
    call qword ptr [rip+__imp_SvReadExperimentalBuffer]
    test eax,eax
    jnz fail
    xor ecx,ecx
pixel_2:
    mov eax,0xff0000ff
    cmp ecx,2
    jb check_2
    cmp ecx,14
    jae check_2
    cmp edi,3
    jb check_2
    cmp edi,15
    jae check_2
    mov eax,0xffff0000
    cmp ecx,4
    jb check_2
    cmp ecx,12
    jae check_2
    cmp edi,5
    jb check_2
    cmp edi,13
    jae check_2
    mov eax,0xff0000ff
check_2:
    cmp [rsp+352+rcx*4],eax
    jne fail
    inc ecx
    cmp ecx,32
    jb pixel_2
    inc edi
    cmp edi,32
    jb row_2
    mov dword ptr [rsp+480],3
    mov rcx,r12
    mov rax,[r12]
    call qword ptr [rax+64]
    test eax,eax
    jnz fail
    mov rcx,r13
    mov rdx,r12
    xor r8d,r8d
    mov rax,[r13]
    call qword ptr [rax+80]
    test eax,eax
    jnz fail
    mov qword ptr [rsp+288],0
    mov [rsp+296],r14
    mov dword ptr [rsp+304],-1
    mov dword ptr [rsp+308],1024
    mov dword ptr [rsp+312],2048
    mov dword ptr [rsp+316],0
    mov qword ptr [rsp+320],0
    mov [rsp+328],r15
    mov dword ptr [rsp+336],-1
    mov dword ptr [rsp+340],2048
    mov dword ptr [rsp+344],1024
    mov dword ptr [rsp+348],0
    mov rcx,r13
    mov edx,2
    lea r8,[rsp+288]
    mov rax,[r13]
    call qword ptr [rax+208]
    lea rdi,[rsp+160]
    xor eax,eax
    mov ecx,12
    rep stosq
    mov [rsp+160],r15
    mov [rsp+208],r14
    mov rcx,r13
    lea rdx,[rsp+160]
    mov r8d,0
    mov r9d,0
    mov qword ptr [rsp+32],0
    lea rax,[rsp+208]
    mov [rsp+40],rax
    mov qword ptr [rsp+48],0
    mov rax,[r13]
    call qword ptr [rax+128]
    mov rcx,r13
    mov rax,[r13]
    call qword ptr [rax+72]
    test eax,eax
    jnz fail
    mov rcx,rsi
    mov edx,1
    lea r8,[rsp+88]
    mov rax,[rsi]
    call qword ptr [rax+80]
    mov rcx,rbx
    mov rax,[rbx]
    call qword ptr [rax+296]
    test eax,eax
    jnz fail
    xor edi,edi
row_3:
    mov rcx,r15
    mov edx,edi
    shl edx,7
    lea r8,[rsp+352]
    mov r9d,128
    call qword ptr [rip+__imp_SvReadExperimentalBuffer]
    test eax,eax
    jnz fail
    xor ecx,ecx
pixel_3:
    mov eax,0xff0000ff
    cmp ecx,2
    jb check_3
    cmp ecx,14
    jae check_3
    cmp edi,3
    jb check_3
    cmp edi,15
    jae check_3
    mov eax,0xffff0000
    cmp ecx,4
    jb check_3
    cmp ecx,12
    jae check_3
    cmp edi,5
    jb check_3
    cmp edi,13
    jae check_3
    mov eax,0xff0000ff
check_3:
    cmp [rsp+352+rcx*4],eax
    jne fail
    inc ecx
    cmp ecx,32
    jb pixel_3
    inc edi
    cmp edi,32
    jb row_3
    mov dword ptr [rsp+480],4
    mov rcx,r12
    mov rax,[r12]
    call qword ptr [rax+64]
    test eax,eax
    jnz fail
    mov rcx,r13
    mov rdx,r12
    xor r8d,r8d
    mov rax,[r13]
    call qword ptr [rax+80]
    test eax,eax
    jnz fail
    lea rdi,[rsp+160]
    xor eax,eax
    mov ecx,12
    rep stosq
    mov [rsp+160],r15
    mov [rsp+208],r14
    mov dword ptr [rsp+256],32
    mov dword ptr [rsp+260],0
    mov dword ptr [rsp+264],0
    mov dword ptr [rsp+268],32
    mov dword ptr [rsp+272],32
    mov dword ptr [rsp+276],1
    mov rcx,r13
    lea rdx,[rsp+160]
    mov r8d,32
    mov r9d,0
    mov qword ptr [rsp+32],0
    lea rax,[rsp+208]
    mov [rsp+40],rax
    lea rax,[rsp+256]
    mov [rsp+48],rax
    mov rax,[r13]
    call qword ptr [rax+128]
    mov dword ptr [rsp+256],0
    mov dword ptr [rsp+260],0
    mov dword ptr [rsp+264],0
    mov dword ptr [rsp+268],1
    mov dword ptr [rsp+272],1
    mov dword ptr [rsp+276],1
    mov rcx,r13
    lea rdx,[rsp+160]
    mov r8d,2
    mov r9d,3
    mov qword ptr [rsp+32],0
    lea rax,[rsp+208]
    mov [rsp+40],rax
    lea rax,[rsp+256]
    mov [rsp+48],rax
    mov rax,[r13]
    call qword ptr [rax+128]
    mov qword ptr [rsp+288],0
    mov [rsp+296],r14
    mov dword ptr [rsp+304],-1
    mov dword ptr [rsp+308],1024
    mov dword ptr [rsp+312],0
    mov dword ptr [rsp+316],0
    mov rcx,r13
    mov edx,1
    lea r8,[rsp+288]
    mov rax,[r13]
    call qword ptr [rax+208]
    mov rcx,r13
    mov rax,[r13]
    call qword ptr [rax+72]
    test eax,eax
    jnz fail
    mov rcx,rsi
    mov edx,1
    lea r8,[rsp+88]
    mov rax,[rsi]
    call qword ptr [rax+80]
    mov rcx,rbx
    mov rax,[rbx]
    call qword ptr [rax+296]
    cmp eax,0x887a0005
    jne fail
    xor edi,edi
row_4:
    mov rcx,r15
    mov edx,edi
    shl edx,7
    lea r8,[rsp+352]
    mov r9d,128
    call qword ptr [rip+__imp_SvReadExperimentalBuffer]
    test eax,eax
    jnz fail
    xor ecx,ecx
pixel_4:
    mov eax,0xff0000ff
    cmp ecx,2
    jb check_4
    cmp ecx,14
    jae check_4
    cmp edi,3
    jb check_4
    cmp edi,15
    jae check_4
    mov eax,0xffff0000
    cmp ecx,4
    jb check_4
    cmp ecx,12
    jae check_4
    cmp edi,5
    jb check_4
    cmp edi,13
    jae check_4
    mov eax,0xff0000ff
check_4:
    cmp [rsp+352+rcx*4],eax
    jne fail
    inc ecx
    cmp ecx,32
    jb pixel_4
    inc edi
    cmp edi,32
    jb row_4
    mov rcx,[rsp+128]
    mov rax,[rcx]
    call qword ptr [rax+16]
    test eax,eax
    jnz fail
    mov rcx,r13
    mov rax,[rcx]
    call qword ptr [rax+16]
    test eax,eax
    jnz fail
    mov rcx,r12
    mov rax,[rcx]
    call qword ptr [rax+16]
    test eax,eax
    jnz fail
    mov rcx,r14
    mov rax,[rcx]
    call qword ptr [rax+16]
    test eax,eax
    jnz fail
    mov rcx,r15
    mov rax,[rcx]
    call qword ptr [rax+16]
    test eax,eax
    jnz fail
    mov rcx,rsi
    mov rax,[rcx]
    call qword ptr [rax+16]
    test eax,eax
    jnz fail
    mov rcx,rbx
    mov rax,[rcx]
    call qword ptr [rax+16]
    test eax,eax
    jnz fail
    call qword ptr [rip+__imp_GetCurrentProcessId]
    mov ecx,eax
    call qword ptr [rip+__imp_ExitProcess]
    ud2
fail:
    mov ecx,[rsp+480]
    add ecx,0xde60
    call qword ptr [rip+__imp_ExitProcess]
    ud2
.section .rdata,"dr"
.p2align 3
properties:
    .long 1,0,0,1,1
.p2align 3
description:
    .long 3,0
    .quad 0,32
    .long 32
    .short 1,1
    .long 28,1,0,0,1,0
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
rtv_heap_desc:
    .long 2,2,0,0
heap_iid:
    .byte 0x1d,0x47,0xfb,0x8e,0x6c,0x61,0x49,0x4f,0x90,0xf7,0x12,0x7b,0xb7,0x63,0xfa,0x51
red:
    .long 0x3f800000,0,0,0x3f800000
blue:
    .long 0,0,0x3f800000,0x3f800000
"#);
