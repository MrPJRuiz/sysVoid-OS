#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_d3dlayout_entry
sysvoid_d3dlayout_entry:
    push rbx
    push rsi
    push r12
    push r13
    push r14
    push r15
    push rdi
    sub rsp,640
    mov dword ptr [rsp+632],0
    lea rcx,[rip+device_iid]
    lea rdx,[rsp+64]
    call qword ptr [rip+__imp_SvCreateExperimentalD3D12Device]
    cmp eax,0
    jne fail
    mov rbx,[rsp+64]
    mov rcx,rbx
    lea rdx,[rip+tile_desc]
    mov r8d,0
    mov r9d,1
    mov qword ptr [rsp+32],512
    lea rax,[rsp+512]
    mov [rsp+40],rax
    lea rax,[rsp+544]
    mov [rsp+48],rax
    lea rax,[rsp+552]
    mov [rsp+56],rax
    lea rax,[rsp+560]
    mov [rsp+64],rax
    mov rax,[rbx]
    call qword ptr [rax+304]
    cmp qword ptr [rsp+512],512
    jne fail
    cmp dword ptr [rsp+520],28
    jne fail
    cmp dword ptr [rsp+524],8
    jne fail
    cmp dword ptr [rsp+528],8
    jne fail
    cmp dword ptr [rsp+532],1
    jne fail
    cmp dword ptr [rsp+536],256
    jne fail
    cmp dword ptr [rsp+544],8
    jne fail
    cmp qword ptr [rsp+552],32
    jne fail
    cmp qword ptr [rsp+560],1824
    jne fail
    mov rcx,rbx
    lea rdx,[rip+texture_desc]
    mov r8d,0
    mov r9d,1
    mov qword ptr [rsp+32],0
    mov qword ptr [rsp+40],0
    mov qword ptr [rsp+48],0
    mov qword ptr [rsp+56],0
    lea rax,[rsp+568]
    mov [rsp+64],rax
    mov rax,[rbx]
    call qword ptr [rax+304]
    cmp qword ptr [rsp+568],8064
    jne fail
    mov rcx,rbx
    lea rdx,[rip+bad_desc]
    mov r8d,0
    mov r9d,1
    mov qword ptr [rsp+32],0
    mov qword ptr [rsp+40],0
    mov qword ptr [rsp+48],0
    mov qword ptr [rsp+56],0
    lea rax,[rsp+568]
    mov [rsp+64],rax
    mov rax,[rbx]
    call qword ptr [rax+304]
    cmp qword ptr [rsp+568],-1
    jne fail
    mov rcx,rbx
    lea rdx,[rip+tile_desc]
    mov r8d,1
    mov r9d,0
    mov qword ptr [rsp+32],0
    mov qword ptr [rsp+40],0
    mov qword ptr [rsp+48],0
    mov qword ptr [rsp+56],0
    lea rax,[rsp+568]
    mov [rsp+64],rax
    mov rax,[rbx]
    call qword ptr [rax+304]
    cmp qword ptr [rsp+568],0
    jne fail
    mov rcx,rbx
    mov rax,[rbx]
    call qword ptr [rax+296]
    test eax,eax
    jnz fail
    lea rsi,[rip+description]
    lea rdi,[rsp+576]
    mov ecx,7
    rep movsq
    mov rax,[rsp+512]
    add rax,[rsp+560]
    cmp rax,2336
    jne fail
    mov [rsp+592],rax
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
    lea r9,[rsp+576]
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
    lea r9,[rip+texture_desc]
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
    mov dword ptr [rsp+632],1
    xor edi,edi
fill_row:
    xor ecx,ecx
fill_pixel:
    mov r8d,ecx
    mov r9d,edi
    mov eax,r8d
    shl eax,16
    mov edx,r9d
    shl edx,8
    or eax,edx
    add r8d,r9d
    or eax,r8d
    or eax,0x80000000
    mov [rsp+352+rcx*4],eax
    inc ecx
    cmp ecx,8
    jb fill_pixel
    mov rcx,r14
    mov edx,edi
    shl edx,8
    add edx,512
    lea r8,[rsp+352]
    mov r9d,32
    call qword ptr [rip+__imp_SvWriteExperimentalBuffer]
    test eax,eax
    jnz fail
    inc edi
    cmp edi,8
    jb fill_row
    mov qword ptr [rsp+288],0
    mov [rsp+296],r15
    mov dword ptr [rsp+304],-1
    mov dword ptr [rsp+308],0
    mov dword ptr [rsp+312],1024
    mov dword ptr [rsp+316],0
    mov rcx,r13
    mov edx,1
    lea r8,[rsp+288]
    mov rax,[r13]
    call qword ptr [rax+208]
    lea rdi,[rsp+160]
    xor eax,eax
    mov ecx,12
    rep stosq
    mov [rsp+160],r15
    mov [rsp+208],r14
    mov dword ptr [rsp+216],1
    mov rax,[rsp+512]
    mov [rsp+224],rax
    mov rax,[rsp+520]
    mov [rsp+232],rax
    mov rax,[rsp+528]
    mov [rsp+240],rax
    mov rax,[rsp+536]
    mov [rsp+248],rax
    mov rcx,r13
    lea rdx,[rsp+160]
    mov r8d,4
    mov r9d,6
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
tex_upload_row:
    mov rcx,r15
    mov edx,edi
    shl edx,7
    lea r8,[rsp+352]
    mov r9d,128
    call qword ptr [rip+__imp_SvReadExperimentalBuffer]
    test eax,eax
    jnz fail
    xor ecx,ecx
tex_upload_pixel:
    xor eax,eax
    cmp ecx,4
    jb tex_upload_check
    cmp ecx,12
    jae tex_upload_check
    cmp edi,6
    jb tex_upload_check
    cmp edi,14
    jae tex_upload_check
    lea r8d,[rcx-4]
    lea r9d,[rdi-6]
    mov eax,r8d
    shl eax,16
    mov edx,r9d
    shl edx,8
    or eax,edx
    add r8d,r9d
    or eax,r8d
    or eax,0x80000000
tex_upload_check:
    cmp [rsp+352+rcx*4],eax
    jne fail
    inc ecx
    cmp ecx,32
    jb tex_upload_pixel
    inc edi
    cmp edi,32
    jb tex_upload_row
    mov dword ptr [rsp+632],2
    mov rcx,rbx
    lea rdx,[rip+tile_desc]
    mov r8d,0
    mov r9d,1
    mov qword ptr [rsp+32],0
    lea rax,[rsp+512]
    mov [rsp+40],rax
    lea rax,[rsp+544]
    mov [rsp+48],rax
    lea rax,[rsp+552]
    mov [rsp+56],rax
    lea rax,[rsp+560]
    mov [rsp+64],rax
    mov rax,[rbx]
    call qword ptr [rax+304]
    cmp qword ptr [rsp+560],1824
    jne fail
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
    mov [rsp+296],r15
    mov dword ptr [rsp+304],-1
    mov dword ptr [rsp+308],1024
    mov dword ptr [rsp+312],2048
    mov dword ptr [rsp+316],0
    mov rcx,r13
    mov edx,1
    lea r8,[rsp+288]
    mov rax,[r13]
    call qword ptr [rax+208]
    lea rdi,[rsp+160]
    xor eax,eax
    mov ecx,12
    rep stosq
    mov [rsp+160],r14
    mov [rsp+208],r15
    mov dword ptr [rsp+168],1
    mov rax,[rsp+512]
    mov [rsp+176],rax
    mov rax,[rsp+520]
    mov [rsp+184],rax
    mov rax,[rsp+528]
    mov [rsp+192],rax
    mov rax,[rsp+536]
    mov [rsp+200],rax
    mov dword ptr [rsp+256],4
    mov dword ptr [rsp+260],6
    mov dword ptr [rsp+264],0
    mov dword ptr [rsp+268],12
    mov dword ptr [rsp+272],14
    mov dword ptr [rsp+276],1
    mov rcx,r13
    lea rdx,[rsp+160]
    mov r8d,0
    mov r9d,0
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
tex_readback_row:
    mov rcx,r15
    mov edx,edi
    shl edx,7
    lea r8,[rsp+352]
    mov r9d,128
    call qword ptr [rip+__imp_SvReadExperimentalBuffer]
    test eax,eax
    jnz fail
    xor ecx,ecx
tex_readback_pixel:
    xor eax,eax
    cmp ecx,4
    jb tex_readback_check
    cmp ecx,12
    jae tex_readback_check
    cmp edi,6
    jb tex_readback_check
    cmp edi,14
    jae tex_readback_check
    lea r8d,[rcx-4]
    lea r9d,[rdi-6]
    mov eax,r8d
    shl eax,16
    mov edx,r9d
    shl edx,8
    or eax,edx
    add r8d,r9d
    or eax,r8d
    or eax,0x80000000
tex_readback_check:
    cmp [rsp+352+rcx*4],eax
    jne fail
    inc ecx
    cmp ecx,32
    jb tex_readback_pixel
    inc edi
    cmp edi,32
    jb tex_readback_row
    xor edi,edi
buffer_row:
    mov rcx,r14
    mov edx,edi
    shl edx,8
    lea r8,[rsp+352]
    mov r9d,256
    cmp edi,9
    jne buffer_read
    mov r9d,32
buffer_read:
    call qword ptr [rip+__imp_SvReadExperimentalBuffer]
    test eax,eax
    jnz fail
    xor ecx,ecx
buffer_pixel:
    xor eax,eax
    cmp ecx,8
    jae buffer_check
    mov r8d,ecx
    mov r9d,edi
    cmp edi,8
    jb buffer_shade
    sub r9d,2
buffer_shade:
    mov eax,r8d
    shl eax,16
    mov edx,r9d
    shl edx,8
    or eax,edx
    add r8d,r9d
    or eax,r8d
    or eax,0x80000000
buffer_check:
    cmp [rsp+352+rcx*4],eax
    jne fail
    inc ecx
    cmp edi,9
    je buffer_last
    cmp ecx,64
    jb buffer_pixel
    jmp buffer_next
buffer_last:
    cmp ecx,8
    jb buffer_pixel
buffer_next:
    inc edi
    cmp edi,10
    jb buffer_row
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
    mov ecx,[rsp+632]
    add ecx,0xde80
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
texture_desc:
    .long 3,0
    .quad 0,32
    .long 32
    .short 1,1
    .long 28,1,0,0,1,0
tile_desc:
    .long 3,0
    .quad 0,8
    .long 8
    .short 1,1
    .long 28,1,0,0,0,0
bad_desc:
    .long 3,0
    .quad 0,0
    .long 8
    .short 1,1
    .long 28,1,0,0,0,0
"#);
