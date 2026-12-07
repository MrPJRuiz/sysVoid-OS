#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_d3dmap_entry
sysvoid_d3dmap_entry:
    push rbx
    push rsi
    push r12
    push r13
    push r14
    push r15
    push rdi
    sub rsp,640
    mov dword ptr [rsp+164],0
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
    lea rdx,[rip+upload_properties]
    xor r8d,r8d
    lea r9,[rip+description]
    mov qword ptr [rsp+32],0xac3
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
    lea rdx,[rip+readback_properties]
    xor r8d,r8d
    lea r9,[rip+description]
    mov qword ptr [rsp+32],0x400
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
    mov rcx,r14
    lea rdx,[rsp+200]
    lea r8,[rsp+224]
    mov rax,[r14]
    call qword ptr [rax+112]
    test eax,eax
    jnz fail
    cmp dword ptr [rsp+200],2
    jne fail
    cmp dword ptr [rsp+224],0
    jne fail
    mov rcx,r15
    lea rdx,[rsp+200]
    lea r8,[rsp+224]
    mov rax,[r15]
    call qword ptr [rax+112]
    test eax,eax
    jnz fail
    cmp dword ptr [rsp+200],3
    jne fail
    cmp dword ptr [rsp+224],0
    jne fail
    mov rcx,rbx
    xor edx,edx
    xor r8d,r8d
    lea r9,[rip+fence_iid]
    lea rax,[rsp+232]
    mov [rsp+32],rax
    mov rax,[rbx]
    call qword ptr [rax+288]
    test eax,eax
    jnz fail
    mov rcx,r14
    xor edx,edx
    lea r8,[rip+empty_range]
    lea r9,[rsp+128]
    mov rax,[r14]
    call qword ptr [rax+64]
    test eax,eax
    jnz fail
    mov rcx,r15
    xor edx,edx
    xor r8d,r8d
    lea r9,[rsp+136]
    mov rax,[r15]
    call qword ptr [rax+64]
    test eax,eax
    jnz fail
    mov rax,[rsp+136]
    cmp dword ptr [rax],0
    jne fail
    mov rcx,r15
    xor edx,edx
    lea r8,[rip+read_range]
    lea r9,[rsp+144]
    mov rax,[r15]
    call qword ptr [rax+64]
    test eax,eax
    jnz fail
    mov rax,[rsp+136]
    cmp rax,[rsp+144]
    jne fail
    mov rcx,r15
    xor edx,edx
    lea r8,[rip+empty_range]
    mov rax,[r15]
    call qword ptr [rax+72]
    mov rcx,r14
    xor edx,edx
    xor r8d,r8d
    lea r9,[rsp+144]
    mov rax,[r14]
    call qword ptr [rax+64]
    test eax,eax
    jnz fail
    mov rax,[rsp+128]
    cmp rax,[rsp+144]
    jne fail
    mov rcx,r14
    xor edx,edx
    lea r8,[rip+empty_range]
    mov rax,[r14]
    call qword ptr [rax+72]
    mov rcx,r14
    xor edx,edx
    xor r8d,r8d
    xor r9d,r9d
    mov rax,[r14]
    call qword ptr [rax+64]
    test eax,eax
    jnz fail
    mov rcx,r14
    xor edx,edx
    lea r8,[rip+empty_range]
    mov rax,[r14]
    call qword ptr [rax+72]
    call qword ptr [rip+__imp_GetCurrentProcessId]
    mov [rsp+160],eax
    mov dword ptr [rsp+164],1
phase:
    cmp dword ptr [rsp+164],1
    je fill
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
fill:
    mov rdx,[rsp+128]
    xor edi,edi
fill_word:
    mov eax,[rsp+164]
    shl eax,16
    xor eax,[rsp+160]
    xor eax,edi
    mov [rdx+rdi*4],eax
    inc edi
    cmp edi,64
    jb fill_word
    mov rcx,r13
    mov rdx,r15
    xor r8d,r8d
    mov r9,r14
    mov qword ptr [rsp+32],0
    mov qword ptr [rsp+40],256
    mov rax,[r13]
    call qword ptr [rax+120]
    cmp dword ptr [rsp+164],3
    jne close
    // CPU heap resources cannot transition away from their fixed state.
    mov qword ptr [rsp+256],0
    mov [rsp+264],r14
    mov dword ptr [rsp+272],-1
    mov dword ptr [rsp+276],0xac3
    mov dword ptr [rsp+280],0
    mov dword ptr [rsp+284],0
    mov rcx,r13
    mov edx,1
    lea r8,[rsp+256]
    mov rax,[r13]
    call qword ptr [rax+208]
close:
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
    cmp dword ptr [rsp+164],3
    je expected_removal
    test eax,eax
    jnz fail
    mov rcx,rsi
    mov rdx,[rsp+232]
    mov r8d,[rsp+164]
    mov rax,[rsi]
    call qword ptr [rax+112]
    test eax,eax
    jnz fail
    mov rcx,[rsp+232]
    mov rax,[rcx]
    call qword ptr [rax+64]
    cmp eax,[rsp+164]
    jne fail
    mov eax,[rsp+164]
    mov [rsp+168],eax
    jmp check
expected_removal:
    cmp eax,0x887a0005
    jne fail
    mov dword ptr [rsp+168],2
check:
    mov rdx,[rsp+136]
    xor edi,edi
check_word:
    mov eax,[rsp+168]
    shl eax,16
    xor eax,[rsp+160]
    xor eax,edi
    cmp [rdx+rdi*4],eax
    jne fail
    inc edi
    cmp edi,64
    jb check_word
    inc dword ptr [rsp+164]
    cmp dword ptr [rsp+164],4
    jb phase
    // The even client deliberately exits with both mappings and objects live.
    // Scheduler verification requires task-exit revocation of those pages.
    test dword ptr [rsp+160],1
    jz forced_exit
    mov rcx,r14
    xor edx,edx
    lea r8,[rip+empty_range]
    mov rax,[r14]
    call qword ptr [rax+72]
    // The last Unmap revokes the old CPU page, not just a copied token.
    mov rcx,r14
    xor edx,edx
    mov r8,[rsp+128]
    mov r9d,4
    call qword ptr [rip+__imp_SvWriteExperimentalBuffer]
    cmp eax,0x80004003
    jne fail
    // The peer's forced cleanup cannot clear this task's readback frame.
    mov rdx,[rsp+136]
    mov eax,0x20000
    xor eax,[rsp+160]
    cmp [rdx],eax
    jne fail
    // Release also revokes a persistently mapped readback resource.
    mov rcx,r15
    mov rax,[r15]
    call qword ptr [rax+16]
    test eax,eax
    jnz fail
    mov rcx,r14
    xor edx,edx
    mov r8,[rsp+136]
    mov r9d,4
    call qword ptr [rip+__imp_SvWriteExperimentalBuffer]
    cmp eax,0x80004003
    jne fail
    mov rcx,[rsp+232]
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
forced_exit:
    call qword ptr [rip+__imp_GetCurrentProcessId]
    mov ecx,eax
    call qword ptr [rip+__imp_ExitProcess]
    ud2
fail:
    mov ecx,[rsp+164]
    add ecx,0xde90
    call qword ptr [rip+__imp_ExitProcess]
    ud2
.section .rdata,"dr"
.p2align 3
properties:
    .long 1,0,0,1,1
.p2align 3
description:
    .long 1,0
    .quad 0,256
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
upload_properties:
    .long 2,0,0,1,1
readback_properties:
    .long 3,0,0,1,1
.p2align 3
empty_range:
    .quad 0,0
read_range:
    .quad 8,12
fence_iid:
    .byte 0xcf,0x3d,0x75,0x0a,0xd8,0xc4,0x91,0x4b,0xad,0xf6,0xbe,0x5a,0x60,0xd9,0x5a,0x76
"#);
