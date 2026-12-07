#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_d3dfootprint_entry
sysvoid_d3dfootprint_entry:
    push rbx
    push rsi
    push r12
    push r13
    push r14
    push r15
    push rdi
    sub rsp,640
    mov dword ptr [rsp+624],0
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
    // Native mapped texture round-trip: three simultaneous resource slots.
    mov dword ptr [rsp+624],5
    call qword ptr [rip+__imp_GetCurrentProcessId]
    mov [rsp+136],eax
    mov dword ptr [rsp+620],0
mapped_texture_case:
    mov rcx,rbx
    lea rdx,[rip+properties]
    xor r8d,r8d
    lea r9,[rip+texture_desc]
    mov dword ptr [rsp+612],32
    mov dword ptr [rsp+616],32
    mov dword ptr [rsp+608],128
    mov dword ptr [rsp+600],6144
    mov dword ptr [rsp+596],256
    mov eax,[rsp+620]
    test eax,eax
    je mapped_texture_create
    lea r9,[rip+small_texture_desc]
    mov dword ptr [rsp+612],13
    mov dword ptr [rsp+616],7
    mov dword ptr [rsp+608],52
    cmp eax,1
    je mapped_texture_create
    lea r9,[rip+bgra_texture_desc]
    cmp eax,2
    je mapped_texture_create
    mov dword ptr [rsp+612],12
    lea r9,[rip+rg_texture_desc]
    mov dword ptr [rsp+608],24
    cmp eax,3
    je mapped_texture_create
    lea r9,[rip+r_texture_desc]
    mov dword ptr [rsp+608],12
    cmp eax,4
    je mapped_texture_create
    mov dword ptr [rsp+600],4096
    mov dword ptr [rsp+612],64
    mov dword ptr [rsp+616],64
    mov dword ptr [rsp+608],256
    lea r9,[rip+large_rgba_texture_desc]
    cmp eax,5
    je mapped_texture_create
    lea r9,[rip+large_bgra_texture_desc]
    cmp eax,6
    je mapped_texture_create
    mov dword ptr [rsp+608],128
    lea r9,[rip+large_rg_texture_desc]
    cmp eax,7
    je mapped_texture_create
    mov dword ptr [rsp+608],64
    lea r9,[rip+large_r_texture_desc]
    cmp eax,8
    je mapped_texture_create
    mov dword ptr [rsp+600],0
    mov dword ptr [rsp+612],128
    mov dword ptr [rsp+616],64
    mov dword ptr [rsp+608],512
    mov dword ptr [rsp+596],512
    lea r9,[rip+wide_rgba_texture_desc]
    cmp eax,9
    je mapped_texture_create
    mov dword ptr [rsp+612],65
    mov dword ptr [rsp+608],260
    lea r9,[rip+wide_bgra_texture_desc]
    cmp eax,10
    je mapped_texture_create
    mov dword ptr [rsp+612],128
    mov dword ptr [rsp+616],128
    mov dword ptr [rsp+608],256
    mov dword ptr [rsp+596],256
    lea r9,[rip+wide_rg_texture_desc]
    cmp eax,11
    je mapped_texture_create
    mov dword ptr [rsp+608],128
    lea r9,[rip+wide_r_texture_desc]
mapped_texture_create:
    mov eax,[r9+32]
    mov [rsp+604],eax
    mov qword ptr [rsp+32],0
    mov qword ptr [rsp+40],0
    lea rax,[rip+resource_iid]
    mov [rsp+48],rax
    lea rax,[rsp+120]
    mov [rsp+56],rax
    mov rax,[rbx]
    call qword ptr [rax+216]
    test eax,eax
    jnz fail
    mov r15,[rsp+120]
    mov dword ptr [rsp+140],0
mapped_phase:
    mov rcx,rbx
    lea rdx,[rip+mapped_upload_properties]
    mov eax,0xac3
    cmp dword ptr [rsp+140],0
    je mapped_create
    lea rdx,[rip+mapped_readback_properties]
    mov eax,0x400
mapped_create:
    xor r8d,r8d
    lea r9,[rip+large_description]
    mov [rsp+32],rax
    mov qword ptr [rsp+40],0
    lea rax,[rip+resource_iid]
    mov [rsp+48],rax
    lea rax,[rsp+112]
    mov [rsp+56],rax
    mov rax,[rbx]
    call qword ptr [rax+216]
    test eax,eax
    jnz fail
    mov r14,[rsp+112]
    mov rcx,r14
    xor edx,edx
    xor r8d,r8d
    lea r9,[rsp+128]
    mov rax,[r14]
    call qword ptr [rax+64]
    test eax,eax
    jnz fail
    // Newly mapped pages must start zero, including a reused heap slot.
    mov rdx,[rsp+128]
    xor ecx,ecx
mapped_zero:
    cmp dword ptr [rdx+rcx*4],0
    jne fail
    inc ecx
    cmp ecx,8192
    jb mapped_zero
    mov qword ptr [rsp+288],0
    mov [rsp+296],r15
    mov dword ptr [rsp+304],-1
    mov dword ptr [rsp+308],0
    mov dword ptr [rsp+312],1024
    mov dword ptr [rsp+316],0
    cmp dword ptr [rsp+140],0
    je mapped_barrier
    mov dword ptr [rsp+308],1024
    mov dword ptr [rsp+312],2048
mapped_barrier:
    mov rcx,r13
    mov edx,1
    lea r8,[rsp+288]
    mov rax,[r13]
    call qword ptr [rax+208]
    lea rdi,[rsp+160]
    xor eax,eax
    mov ecx,12
    rep stosq
    // Use destination/source locations in the same order for both phases.
    cmp dword ptr [rsp+140],0
    jne mapped_readback
    mov [rsp+160],r15
    lea rdx,[rsp+208]
    mov [rdx],r14
    mov eax,[rsp+600]
    shl eax,2
    mov qword ptr [rdx+16],rax
    xor r8d,r8d
    xor r9d,r9d
    mov qword ptr [rsp+48],0
    jmp mapped_footprint
mapped_readback:
    mov [rsp+208],r15
    lea rdx,[rsp+160]
    mov [rdx],r14
    mov eax,[rsp+600]
    shl eax,2
    mov qword ptr [rdx+16],rax
    xor r8d,r8d
    xor r9d,r9d
    mov qword ptr [rsp+48],0
mapped_footprint:
    mov dword ptr [rdx+8],1
    mov eax,[rsp+604]
    mov [rdx+24],eax
    mov eax,[rsp+612]
    mov [rdx+28],eax
    mov eax,[rsp+616]
    mov [rdx+32],eax
    mov dword ptr [rdx+36],1
    mov eax,[rsp+596]
    mov [rdx+40],eax
    mov rcx,r13
    lea rdx,[rsp+160]
    mov qword ptr [rsp+32],0
    lea rax,[rsp+208]
    mov [rsp+40],rax
    mov rax,[r13]
    call qword ptr [rax+128]
    mov rcx,r13
    mov rax,[r13]
    call qword ptr [rax+72]
    test eax,eax
    jnz fail
    cmp dword ptr [rsp+140],0
    jne mapped_execute
    // Write after recording/Close: upload contents must be sampled at execute.
    mov rdx,[rsp+128]
    xor ecx,ecx
mapped_fill:
    mov eax,0x8a000000
    xor eax,[rsp+136]
    xor eax,ecx
    mov [rdx+rcx*4],eax
    inc ecx
    cmp ecx,8192
    jb mapped_fill
mapped_execute:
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
    cmp dword ptr [rsp+140],0
    je mapped_release
    // Check all 32768 bytes through the live readback pointer, no private reads.
    mov rdx,[rsp+128]
    xor ecx,ecx
mapped_check:
    xor eax,eax
    cmp ecx,[rsp+600]
    jb mapped_check_word
    mov r8d,ecx
    sub r8d,[rsp+600]
    mov r9d,[rsp+596]
    shr r9d,2
    dec r9d
    and r8d,r9d
    shl r8d,2
    cmp r8d,[rsp+608]
    jae mapped_check_word
    mov r8d,ecx
    sub r8d,[rsp+600]
    shr r8d,6
    cmp dword ptr [rsp+596],512
    jne mapped_row_check
    shr r8d,1
mapped_row_check:
    cmp r8d,[rsp+616]
    jae mapped_check_word
    mov eax,0x8a000000
    xor eax,[rsp+136]
    xor eax,ecx
mapped_check_word:
    cmp [rdx+rcx*4],eax
    jne fail
    inc ecx
    cmp ecx,8192
    jb mapped_check
mapped_release:
    cmp dword ptr [rsp+140],0
    jne mapped_release_readback
    // Keep UPLOAD and texture live while creating the third READBACK resource.
    mov [rsp+144],r14
    mov rax,[rsp+128]
    mov [rsp+152],rax
    jmp mapped_reset
mapped_release_readback:
    mov rax,[rsp+128]
    cmp rax,[rsp+152]
    je fail
    cmp r14,[rsp+144]
    je fail
    cmp dword ptr [rsp+620],0
    jne mapped_release_readback_only
    // Both eight-page leases occupy the entire task pool. Replace the
    // completed texture with a small upload resource and require Map to
    // fail without publishing a pointer. Release the older lease, retry,
    // and verify that the newly borrowed physical page was scrubbed.
    mov rcx,r15
    mov rax,[rcx]
    call qword ptr [rax+16]
    test eax,eax
    jnz fail
    mov rcx,rbx
    lea rdx,[rip+mapped_upload_properties]
    xor r8d,r8d
    lea r9,[rip+description]
    mov qword ptr [rsp+32],0xac3
    mov qword ptr [rsp+40],0
    lea rax,[rip+resource_iid]
    mov [rsp+48],rax
    lea rax,[rsp+120]
    mov [rsp+56],rax
    mov rax,[rbx]
    call qword ptr [rax+216]
    test eax,eax
    jnz fail
    mov r15,[rsp+120]
    mov rcx,r15
    xor edx,edx
    xor r8d,r8d
    lea r9,[rsp+344]
    mov qword ptr [rsp+344],-1
    mov rax,[rcx]
    call qword ptr [rax+64]
    cmp eax,0x80004005
    jne fail
    cmp qword ptr [rsp+344],0
    jne fail
    mov rcx,[rsp+144]
    xor edx,edx
    xor r8d,r8d
    mov rax,[rcx]
    call qword ptr [rax+72]
    mov rcx,r15
    xor edx,edx
    xor r8d,r8d
    lea r9,[rsp+344]
    mov rax,[rcx]
    call qword ptr [rax+64]
    test eax,eax
    jnz fail
    mov rdx,[rsp+344]
    xor ecx,ecx
mapped_reuse_zero:
    cmp dword ptr [rdx+rcx*4],0
    jne fail
    inc ecx
    cmp ecx,1024
    jb mapped_reuse_zero
    mov rdx,[rsp+128]
    mov eax,0x8a001800
    xor eax,[rsp+136]
    cmp [rdx+24576],eax
    jne fail
    mov rcx,r15
    xor edx,edx
    xor r8d,r8d
    mov rax,[rcx]
    call qword ptr [rax+72]
mapped_release_readback_only:
    mov rcx,r14
    xor edx,edx
    xor r8d,r8d
    mov rax,[r14]
    call qword ptr [rax+72]
    mov rcx,r14
    mov rax,[r14]
    call qword ptr [rax+16]
    test eax,eax
    jnz fail
    cmp dword ptr [rsp+620],0
    je mapped_release_upload_ref
    mov rcx,[rsp+144]
    xor edx,edx
    xor r8d,r8d
    mov rax,[rcx]
    call qword ptr [rax+72]
mapped_release_upload_ref:
    mov rcx,[rsp+144]
    mov rax,[rcx]
    call qword ptr [rax+16]
    test eax,eax
    jnz fail
mapped_reset:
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
    inc dword ptr [rsp+140]
    cmp dword ptr [rsp+140],2
    jb mapped_phase
    mov rcx,r15
    mov rax,[r15]
    call qword ptr [rax+16]
    test eax,eax
    jnz fail
    inc dword ptr [rsp+620]
    cmp dword ptr [rsp+620],13
    jb mapped_texture_case
    mov dword ptr [rsp+624],0
    // Existing default-heap footprint/rollback tests follow unchanged.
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
    mov dword ptr [rsp+624],1
    xor edi,edi
fill_upload_row:
    lea rdx,[rsp+352]
    mov rax,0xa5a5a5a5a5a5a5a5
    xor ecx,ecx
fill_upload_guard:
    mov [rdx+rcx*8],rax
    inc ecx
    cmp ecx,32
    jb fill_upload_guard
    cmp edi,2
    jb fill_upload_write
    cmp edi,10
    jae fill_upload_write
    xor ecx,ecx
fill_upload_pixel:
    mov eax,ecx
    shl eax,16
    mov edx,edi
    sub edx,2
    mov r8d,edx
    shl edx,8
    or eax,edx
    add r8d,ecx
    or eax,r8d
    or eax,0x80000000
    mov [rsp+352+rcx*4],eax
    inc ecx
    cmp ecx,8
    jb fill_upload_pixel
fill_upload_write:
    mov rcx,r14
    mov edx,edi
    shl edx,8
    lea r8,[rsp+352]
    mov r9d,256
    call qword ptr [rip+__imp_SvWriteExperimentalBuffer]
    test eax,eax
    jnz fail
    inc edi
    cmp edi,16
    jb fill_upload_row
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
    mov qword ptr [rsp+224],512
    mov dword ptr [rsp+232],28
    mov dword ptr [rsp+236],8
    mov dword ptr [rsp+240],8
    mov dword ptr [rsp+244],1
    mov dword ptr [rsp+248],256
    mov rcx,r13
    lea rdx,[rsp+160]
    mov r8d,10
    mov r9d,12
    mov qword ptr [rsp+32],0
    lea rax,[rsp+208]
    mov [rsp+40],rax
    mov qword ptr [rsp+48],0
    mov rax,[r13]
    call qword ptr [rax+128]
    mov qword ptr [rsp+160],0
    mov dword ptr [rsp+248],0
    mov rcx,r15
    mov edx,1576
    lea r8,[rsp+352]
    mov r9d,4
    call qword ptr [rip+__imp_SvReadExperimentalBuffer]
    test eax,eax
    jnz fail
    cmp dword ptr [rsp+352],0
    jne fail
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
    cmp ecx,10
    jb tex_upload_check
    cmp ecx,18
    jae tex_upload_check
    cmp edi,12
    jb tex_upload_check
    cmp edi,20
    jae tex_upload_check
    lea r8d,[rcx-10]
    lea r9d,[rdi-12]
tex_upload_shade:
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
    mov dword ptr [rsp+624],2
    xor edi,edi
fill_guards_row:
    lea rdx,[rsp+352]
    mov rax,0x5a5a5a5a5a5a5a5a
    xor ecx,ecx
fill_guards_guard:
    mov [rdx+rcx*8],rax
    inc ecx
    cmp ecx,32
    jb fill_guards_guard
fill_guards_write:
    mov rcx,r14
    mov edx,edi
    shl edx,8
    lea r8,[rsp+352]
    mov r9d,256
    call qword ptr [rip+__imp_SvWriteExperimentalBuffer]
    test eax,eax
    jnz fail
    inc edi
    cmp edi,16
    jb fill_guards_row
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
    mov qword ptr [rsp+176],1024
    mov dword ptr [rsp+184],28
    mov dword ptr [rsp+188],8
    mov dword ptr [rsp+192],8
    mov dword ptr [rsp+196],1
    mov dword ptr [rsp+200],256
    mov dword ptr [rsp+256],12
    mov dword ptr [rsp+260],14
    mov dword ptr [rsp+264],0
    mov dword ptr [rsp+268],17
    mov dword ptr [rsp+272],19
    mov dword ptr [rsp+276],1
    mov rcx,r13
    lea rdx,[rsp+160]
    mov r8d,1
    mov r9d,2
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
buf_partial_row:
    mov rcx,r14
    mov edx,edi
    shl edx,8
    lea r8,[rsp+352]
    mov r9d,256
    call qword ptr [rip+__imp_SvReadExperimentalBuffer]
    test eax,eax
    jnz fail
    xor ecx,ecx
buf_partial_pixel:
    mov eax,0x5a5a5a5a
    cmp edi,6
    jb buf_partial_check
    cmp edi,11
    jae buf_partial_check
    cmp ecx,1
    jb buf_partial_check
    cmp ecx,6
    jae buf_partial_check
    lea r8d,[rcx+1]
    lea r9d,[rdi-4]
buf_partial_shade:
    mov eax,r8d
    shl eax,16
    mov edx,r9d
    shl edx,8
    or eax,edx
    add r8d,r9d
    or eax,r8d
    or eax,0x80000000
buf_partial_check:
    cmp [rsp+352+rcx*4],eax
    jne fail
    inc ecx
    cmp ecx,64
    jb buf_partial_pixel
    inc edi
    cmp edi,16
    jb buf_partial_row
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
    cmp ecx,10
    jb tex_readback_check
    cmp ecx,18
    jae tex_readback_check
    cmp edi,12
    jb tex_readback_check
    cmp edi,20
    jae tex_readback_check
    lea r8d,[rcx-10]
    lea r9d,[rdi-12]
tex_readback_shade:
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
    mov dword ptr [rsp+624],3
    xor edi,edi
fill_chain_row:
    lea rdx,[rsp+352]
    mov rax,0xa5a5a5a5a5a5a5a5
    xor ecx,ecx
fill_chain_guard:
    mov [rdx+rcx*8],rax
    inc ecx
    cmp ecx,32
    jb fill_chain_guard
    cmp edi,0
    jb fill_chain_write
    cmp edi,4
    jae fill_chain_write
    xor ecx,ecx
fill_chain_pixel:
    mov eax,ecx
    shl eax,16
    mov edx,edi
    sub edx,0
    mov r8d,edx
    shl edx,8
    or eax,edx
    add r8d,ecx
    or eax,r8d
    or eax,0x80000000
    mov [rsp+352+rcx*4],eax
    inc ecx
    cmp ecx,8
    jb fill_chain_pixel
fill_chain_write:
    mov rcx,r14
    mov edx,edi
    shl edx,8
    lea r8,[rsp+352]
    mov r9d,256
    call qword ptr [rip+__imp_SvWriteExperimentalBuffer]
    test eax,eax
    jnz fail
    inc edi
    cmp edi,16
    jb fill_chain_row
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
    mov dword ptr [rsp+308],2048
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
    mov qword ptr [rsp+224],0
    mov dword ptr [rsp+232],28
    mov dword ptr [rsp+236],8
    mov dword ptr [rsp+240],4
    mov dword ptr [rsp+244],1
    mov dword ptr [rsp+248],256
    mov rcx,r13
    lea rdx,[rsp+160]
    mov r8d,2
    mov r9d,3
    mov qword ptr [rsp+32],0
    lea rax,[rsp+208]
    mov [rsp+40],rax
    mov qword ptr [rsp+48],0
    mov rax,[r13]
    call qword ptr [rax+128]
    mov qword ptr [rsp+288],0
    mov [rsp+296],r15
    mov dword ptr [rsp+304],-1
    mov dword ptr [rsp+308],1024
    mov dword ptr [rsp+312],2048
    mov dword ptr [rsp+316],0
    mov qword ptr [rsp+320],0
    mov [rsp+328],r14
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
    mov [rsp+160],r14
    mov [rsp+208],r15
    mov dword ptr [rsp+168],1
    mov qword ptr [rsp+176],2048
    mov dword ptr [rsp+184],28
    mov dword ptr [rsp+188],8
    mov dword ptr [rsp+192],4
    mov dword ptr [rsp+196],1
    mov dword ptr [rsp+200],256
    mov dword ptr [rsp+256],2
    mov dword ptr [rsp+260],3
    mov dword ptr [rsp+264],0
    mov dword ptr [rsp+268],10
    mov dword ptr [rsp+272],7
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
buf_chain_row:
    mov rcx,r14
    mov edx,edi
    shl edx,8
    lea r8,[rsp+352]
    mov r9d,256
    call qword ptr [rip+__imp_SvReadExperimentalBuffer]
    test eax,eax
    jnz fail
    xor ecx,ecx
buf_chain_pixel:
    mov eax,0xa5a5a5a5
    cmp ecx,8
    jae buf_chain_check
    cmp edi,4
    jae buf_chain_readback
    mov r8d,ecx
    mov r9d,edi
    jmp buf_chain_shade
buf_chain_readback:
    cmp edi,8
    jb buf_chain_check
    cmp edi,12
    jae buf_chain_check
    mov r8d,ecx
    lea r9d,[rdi-8]
buf_chain_shade:
    mov eax,r8d
    shl eax,16
    mov edx,r9d
    shl edx,8
    or eax,edx
    add r8d,r9d
    or eax,r8d
    or eax,0x80000000
buf_chain_check:
    cmp [rsp+352+rcx*4],eax
    jne fail
    inc ecx
    cmp ecx,64
    jb buf_chain_pixel
    inc edi
    cmp edi,16
    jb buf_chain_row
    xor edi,edi
tex_chain_row:
    mov rcx,r15
    mov edx,edi
    shl edx,7
    lea r8,[rsp+352]
    mov r9d,128
    call qword ptr [rip+__imp_SvReadExperimentalBuffer]
    test eax,eax
    jnz fail
    xor ecx,ecx
tex_chain_pixel:
    xor eax,eax
    cmp ecx,2
    jb tex_chain_original
    cmp ecx,10
    jae tex_chain_original
    cmp edi,3
    jb tex_chain_original
    cmp edi,7
    jae tex_chain_original
    lea r8d,[rcx-2]
    lea r9d,[rdi-3]
    jmp tex_chain_shade
tex_chain_original:
    cmp ecx,10
    jb tex_chain_check
    cmp ecx,18
    jae tex_chain_check
    cmp edi,12
    jb tex_chain_check
    cmp edi,20
    jae tex_chain_check
    lea r8d,[rcx-10]
    lea r9d,[rdi-12]
tex_chain_shade:
    mov eax,r8d
    shl eax,16
    mov edx,r9d
    shl edx,8
    or eax,edx
    add r8d,r9d
    or eax,r8d
    or eax,0x80000000
tex_chain_check:
    cmp [rsp+352+rcx*4],eax
    jne fail
    inc ecx
    cmp ecx,32
    jb tex_chain_pixel
    inc edi
    cmp edi,32
    jb tex_chain_row
    mov dword ptr [rsp+624],4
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
    mov dword ptr [rsp+308],2048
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
    mov qword ptr [rsp+224],0
    mov dword ptr [rsp+232],28
    mov dword ptr [rsp+236],8
    mov dword ptr [rsp+240],4
    mov dword ptr [rsp+244],1
    mov dword ptr [rsp+248],256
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
    mov qword ptr [rsp+288],0
    mov [rsp+296],r15
    mov dword ptr [rsp+304],-1
    mov dword ptr [rsp+308],2048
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
buf_rollback_row:
    mov rcx,r14
    mov edx,edi
    shl edx,8
    lea r8,[rsp+352]
    mov r9d,256
    call qword ptr [rip+__imp_SvReadExperimentalBuffer]
    test eax,eax
    jnz fail
    xor ecx,ecx
buf_rollback_pixel:
    mov eax,0xa5a5a5a5
    cmp ecx,8
    jae buf_rollback_check
    cmp edi,4
    jae buf_rollback_readback
    mov r8d,ecx
    mov r9d,edi
    jmp buf_rollback_shade
buf_rollback_readback:
    cmp edi,8
    jb buf_rollback_check
    cmp edi,12
    jae buf_rollback_check
    mov r8d,ecx
    lea r9d,[rdi-8]
buf_rollback_shade:
    mov eax,r8d
    shl eax,16
    mov edx,r9d
    shl edx,8
    or eax,edx
    add r8d,r9d
    or eax,r8d
    or eax,0x80000000
buf_rollback_check:
    cmp [rsp+352+rcx*4],eax
    jne fail
    inc ecx
    cmp ecx,64
    jb buf_rollback_pixel
    inc edi
    cmp edi,16
    jb buf_rollback_row
    xor edi,edi
tex_rollback_row:
    mov rcx,r15
    mov edx,edi
    shl edx,7
    lea r8,[rsp+352]
    mov r9d,128
    call qword ptr [rip+__imp_SvReadExperimentalBuffer]
    test eax,eax
    jnz fail
    xor ecx,ecx
tex_rollback_pixel:
    xor eax,eax
    cmp ecx,2
    jb tex_rollback_original
    cmp ecx,10
    jae tex_rollback_original
    cmp edi,3
    jb tex_rollback_original
    cmp edi,7
    jae tex_rollback_original
    lea r8d,[rcx-2]
    lea r9d,[rdi-3]
    jmp tex_rollback_shade
tex_rollback_original:
    cmp ecx,10
    jb tex_rollback_check
    cmp ecx,18
    jae tex_rollback_check
    cmp edi,12
    jb tex_rollback_check
    cmp edi,20
    jae tex_rollback_check
    lea r8d,[rcx-10]
    lea r9d,[rdi-12]
tex_rollback_shade:
    mov eax,r8d
    shl eax,16
    mov edx,r9d
    shl edx,8
    or eax,edx
    add r8d,r9d
    or eax,r8d
    or eax,0x80000000
tex_rollback_check:
    cmp [rsp+352+rcx*4],eax
    jne fail
    inc ecx
    cmp ecx,32
    jb tex_rollback_pixel
    inc edi
    cmp edi,32
    jb tex_rollback_row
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
    mov ecx,[rsp+624]
    add ecx,0xde70
    call qword ptr [rip+__imp_ExitProcess]
    ud2
.section .rdata,"dr"
.p2align 3
mapped_upload_properties:
    .long 2,0,0,1,1
mapped_readback_properties:
    .long 3,0,0,1,1
properties:
    .long 1,0,0,1,1
.p2align 3
large_description:
    .long 1,0
    .quad 0,32768
    .long 1
    .short 1,1
    .long 0,1,0,1,0,0
description:
    .long 1,0
    .quad 0,4096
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
wide_rgba_texture_desc:
    .long 3,0
    .quad 0,128
    .long 64
    .short 1,1
    .long 28,1,0,0,0,0
wide_bgra_texture_desc:
    .long 3,0
    .quad 0,65
    .long 64
    .short 1,1
    .long 87,1,0,0,0,0
wide_rg_texture_desc:
    .long 3,0
    .quad 0,128
    .long 128
    .short 1,1
    .long 49,1,0,0,0,0
wide_r_texture_desc:
    .long 3,0
    .quad 0,128
    .long 128
    .short 1,1
    .long 61,1,0,0,0,0
large_rgba_texture_desc:
    .long 3,0
    .quad 0,64
    .long 64
    .short 1,1
    .long 28,1,0,0,0,0
large_bgra_texture_desc:
    .long 3,0
    .quad 0,64
    .long 64
    .short 1,1
    .long 87,1,0,0,0,0
large_rg_texture_desc:
    .long 3,0
    .quad 0,64
    .long 64
    .short 1,1
    .long 49,1,0,0,0,0
large_r_texture_desc:
    .long 3,0
    .quad 0,64
    .long 64
    .short 1,1
    .long 61,1,0,0,0,0
bgra_texture_desc:
    .long 3,0
    .quad 0,13
    .long 7
    .short 1,1
    .long 87,1,0,0,0,0
rg_texture_desc:
    .long 3,0
    .quad 0,12
    .long 7
    .short 1,1
    .long 49,1,0,0,0,0
r_texture_desc:
    .long 3,0
    .quad 0,12
    .long 7
    .short 1,1
    .long 61,1,0,0,0,0
small_texture_desc:
    .long 3,0
    .quad 0,13
    .long 7
    .short 1,1
    .long 28,1,0,0,0,0
texture_desc:
    .long 3,0
    .quad 0,32
    .long 32
    .short 1,1
    .long 28,1,0,0,1,0
"#);
