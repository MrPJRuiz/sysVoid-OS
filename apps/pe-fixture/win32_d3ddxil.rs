#![no_std]
use core::arch::global_asm;
global_asm!(concat!(r#"
.set cbv_mode, "#, env!("SYSVOID_DXIL_CBV_MODE"), r#"
.text
.globl sysvoid_d3ddxil_entry
sysvoid_d3ddxil_entry:
    push rbx
    push rsi
    push r12
    push r13
    push r14
    push r15
    push rdi
    sub rsp,1536
    // Public device ABI is enabled ONLY for this dedicated qualification pair.
    xor ecx,ecx
    mov edx,0xc000
    lea r8,[rip+device_iid]
    lea r9,[rsp+64]
    mov qword ptr [rsp+64],123
    call qword ptr [rip+__imp_D3D12CreateDevice]
    cmp eax,0x887a0004
    jne fail
    cmp qword ptr [rsp+64],0
    jne fail
    xor ecx,ecx
    mov edx,0xb000
    lea r8,[rip+device_iid]
    xor r9d,r9d
    call qword ptr [rip+__imp_D3D12CreateDevice]
    cmp eax,1
    jne fail
    xor ecx,ecx
    mov edx,0xb000
    lea r8,[rip+device_iid]
    lea r9,[rsp+64]
    call qword ptr [rip+__imp_D3D12CreateDevice]
    test eax,eax
    jnz fail
    mov rbx,[rsp+64]
    xor ecx,ecx
    mov edx,0xb000
    lea r8,[rip+device_iid]
    lea r9,[rsp+360]
    call qword ptr [rip+__imp_D3D12CreateDevice]
    test eax,eax
    jnz fail
    cmp [rsp+360],rbx
    jne fail
    mov rcx,rbx
    mov rax,[rbx]
    call qword ptr [rax+16]
    cmp eax,1
    jne fail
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
    lea r9,[rip+target_desc]
    mov qword ptr [rsp+32],0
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
    // Exercise the actual public CreateRootSignature Win64 vtable thunk.
    // Each isolated process uses a different DXC root signature version.
    call qword ptr [rip+__imp_GetCurrentProcessId]
    test eax,1
    jz root11
    lea r8,[rip+root10_bytes]
    lea r9,[rip+root10_end]
    jmp root_create
root11:
    lea r8,[rip+root11_bytes]
    lea r9,[rip+root11_end]
root_create:
    sub r9,r8
    mov rcx,rbx
    xor edx,edx
    lea rax,[rip+root_iid]
    mov [rsp+32],rax
    lea rax,[rsp+184]
    mov [rsp+40],rax
    mov rax,[rbx]
    call qword ptr [rax+128]
    test eax,eax
    jnz fail
    // Construct the public Win64 graphics PSO descriptor in writable memory.
    lea rdi,[rsp+512]
    xor eax,eax
    mov ecx,82
    rep stosq
    mov rax,[rsp+184]
    mov [rsp+512],rax
    lea rax,[rip+vertex_bytes]
    mov [rsp+520],rax
    lea rdx,[rip+vertex_end]
    sub rdx,rax
    mov [rsp+528],rdx
    lea rax,[rip+pixel_bytes]
    mov [rsp+536],rax
    lea rdx,[rip+pixel_end]
    sub rdx,rax
    mov [rsp+544],rdx
    mov byte ptr [rsp+676],15
    mov dword ptr [rsp+960],-1
    mov dword ptr [rsp+964],3
    mov dword ptr [rsp+968],1
    mov dword ptr [rsp+988],1
    lea rax,[rsp+1184]
    mov [rsp+1064],rax
    mov dword ptr [rsp+1072],1
    mov dword ptr [rsp+1084],3
    mov dword ptr [rsp+1088],1
    mov dword ptr [rsp+1092],28
    mov dword ptr [rsp+1128],1
    lea rdi,[rsp+1184]
    xor eax,eax
    mov ecx,4
    rep stosq
    lea rax,[rip+position_name]
    mov [rsp+1184],rax
    mov dword ptr [rsp+1196],2
    mov rcx,rbx
    lea rdx,[rsp+512]
    lea r8,[rip+pso_iid]
    lea r9,[rsp+120]
    mov rax,[rbx]
    call qword ptr [rax+80]
    test eax,eax
    jnz fail
    mov r15,[rsp+120]
    // No guest descriptor or input-element pointer may survive creation.
    lea rdi,[rsp+512]
    mov ecx,88
    mov rax,-1
    rep stosq
    // Create an upload buffer and public RTV descriptor heap.
    mov rcx,rbx
    lea rdx,[rip+upload_properties]
    xor r8d,r8d
    lea r9,[rip+description]
    mov qword ptr [rsp+32],0xac3
    mov qword ptr [rsp+40],0
    lea rax,[rip+resource_iid]
    mov [rsp+48],rax
    lea rax,[rsp+368]
    mov [rsp+56],rax
    mov rax,[rbx]
    call qword ptr [rax+216]
    test eax,eax
    jnz fail
    mov rcx,rbx
    lea rdx,[rip+rtv_heap_desc]
    lea r8,[rip+heap_iid]
    lea r9,[rsp+376]
    mov rax,[rbx]
    call qword ptr [rax+112]
    test eax,eax
    jnz fail
    mov rcx,[rsp+376]
    lea rdx,[rsp+384]
    mov rax,[rcx]
    call qword ptr [rax+72]
    lea rdx,[rsp+384]
    cmp rax,rdx
    jne fail
    mov r9,[rsp+384]
    test r9,r9
    jz fail
    mov rcx,rbx
    mov rdx,r14
    xor r8d,r8d
    mov rax,[rbx]
    call qword ptr [rax+160]
.if cbv_mode >= 2
    // Allocate the third resource slot as a 2x3 single-mip shader texture.
    mov rcx,rbx
    lea rdx,[rip+properties]
    xor r8d,r8d
    lea r9,[rip+srv_texture_desc]
    mov qword ptr [rsp+32],0
    mov qword ptr [rsp+40],0
    lea rax,[rip+resource_iid]
    mov [rsp+48],rax
    lea rax,[rsp+448]
    mov [rsp+56],rax
    mov rax,[rbx]
    call qword ptr [rax+216]
    test eax,eax
    jnz fail
    mov rcx,rbx
    lea rdx,[rip+srv_heap_desc]
    lea r8,[rip+heap_iid]
    lea r9,[rsp+456]
    mov rax,[rbx]
    call qword ptr [rax+112]
    test eax,eax
    jnz fail
    mov rcx,[rsp+456]
    lea rdx,[rsp+464]
    mov rax,[rcx]
    call qword ptr [rax+72]
    lea rdx,[rsp+464]
    cmp rax,rdx
    jne fail
    mov rcx,[rsp+456]
    lea rdx,[rsp+472]
    mov rax,[rcx]
    call qword ptr [rax+80]
    lea rdx,[rsp+472]
    cmp rax,rdx
    jne fail
    mov rax,[rsp+464]
    cmp rax,[rsp+472]
    je fail
    cmp rax,[rsp+384]
    je fail
    mov rcx,rbx
    mov rdx,[rsp+448]
    xor r8d,r8d
    mov r9,[rsp+464]
    mov rax,[rbx]
    call qword ptr [rax+144]
.endif
    // Transition COMMON -> RENDER_TARGET.
    mov qword ptr [rsp+320],0
    mov [rsp+328],r14
    mov dword ptr [rsp+336],-1
    mov dword ptr [rsp+340],0
    mov dword ptr [rsp+344],4
    mov dword ptr [rsp+348],0
    mov rcx,r13
    mov edx,1
    lea r8,[rsp+320]
    mov rax,[r13]
    call qword ptr [rax+208]
    // Give each isolated task a different constant clip-space depth.
    call qword ptr [rip+__imp_GetCurrentProcessId]
    and eax,1
    mov [rsp+180],eax
    lea rsi,[rip+registers]
    lea rdi,[rsp+240]
    mov ecx,48
    rep movsb
    cmp dword ptr [rsp+180],0
    je record
    mov dword ptr [rsp+248],0x3f000000
    mov dword ptr [rsp+264],0x3f000000
    mov dword ptr [rsp+280],0x3f000000
record:
    // Public Map/Unmap and vertex-buffer view. No private draw syscall.
    mov rcx,[rsp+368]
    xor edx,edx
    xor r8d,r8d
    lea r9,[rsp+392]
    mov rax,[rcx]
    call qword ptr [rax+64]
    test eax,eax
    jnz fail
    mov rdi,[rsp+392]
    lea rsi,[rsp+240]
    mov ecx,48
    rep movsb
.if cbv_mode >= 2
    // Last texel of row 2 in a placed 256-byte-pitch footprint.
    mov rax,[rsp+392]
    mov dword ptr [rax+1028],0x00808040
.if cbv_mode >= 3
    // Match the last texel in the middle row: the first column is zero.
    mov dword ptr [rax+772],0x00808040
.endif
.if cbv_mode == 5
    mov dword ptr [rax+1536],0x00ff0000
.endif
.endif
    mov rcx,[rsp+368]
    xor edx,edx
    xor r8d,r8d
    mov rax,[rcx]
    call qword ptr [rax+72]
    mov rcx,[rsp+368]
    mov rax,[rcx]
    call qword ptr [rax+88]
    mov [rsp+400],rax
    mov dword ptr [rsp+408],48
    mov dword ptr [rsp+412],16
    mov rcx,r13
    xor edx,edx
    mov r8d,1
    lea r9,[rsp+400]
    mov rax,[r13]
    call qword ptr [rax+352]
    mov rcx,r13
    mov rdx,[rsp+184]
    mov rax,[r13]
    call qword ptr [rax+240]
.if cbv_mode >= 2
    // Preserve target barrier at rsp+320; use a separate texture barrier.
    mov qword ptr [rsp+480],0
    mov rax,[rsp+448]
    mov [rsp+488],rax
    mov dword ptr [rsp+496],-1
    mov dword ptr [rsp+500],0
    mov dword ptr [rsp+504],1024
    mov dword ptr [rsp+508],0
    mov rcx,r13
    mov edx,1
    lea r8,[rsp+480]
    mov rax,[r13]
    call qword ptr [rax+208]
    // Two 48-byte D3D12_TEXTURE_COPY_LOCATION snapshots.
    lea rdi,[rsp+640]
    xor eax,eax
    mov ecx,12
    rep stosq
    mov rax,[rsp+448]
    mov [rsp+640],rax
    mov rax,[rsp+368]
    mov [rsp+688],rax
    mov dword ptr [rsp+696],1
    mov qword ptr [rsp+704],512
    mov dword ptr [rsp+712],28
    mov dword ptr [rsp+716],2
    mov dword ptr [rsp+720],3
    mov dword ptr [rsp+724],1
    mov dword ptr [rsp+728],256
    mov rcx,r13
    lea rdx,[rsp+640]
    xor r8d,r8d
    xor r9d,r9d
    mov qword ptr [rsp+32],0
    lea rax,[rsp+688]
    mov [rsp+40],rax
    mov qword ptr [rsp+48],0
    mov rax,[r13]
    call qword ptr [rax+128]
.if cbv_mode == 5
    // Separate placed footprint for mip level 1, with disjoint upload bytes.
    mov dword ptr [rsp+656],1
    mov qword ptr [rsp+704],1536
    mov dword ptr [rsp+716],1
    mov dword ptr [rsp+720],1
    mov rcx,r13
    lea rdx,[rsp+640]
    xor r8d,r8d
    xor r9d,r9d
    mov qword ptr [rsp+32],0
    lea rax,[rsp+688]
    mov [rsp+40],rax
    mov qword ptr [rsp+48],0
    mov rax,[r13]
    call qword ptr [rax+128]
.endif
    mov dword ptr [rsp+500],1024
    mov dword ptr [rsp+504],128
    mov rcx,r13
    mov edx,1
    lea r8,[rsp+480]
    mov rax,[r13]
    call qword ptr [rax+208]
.if cbv_mode >= 4
    // Separate shader-visible sampler heap, using its second descriptor.
    mov rcx,rbx
    lea rdx,[rip+sampler_heap_desc]
    lea r8,[rip+heap_iid]
    lea r9,[rsp+736]
    mov rax,[rbx]
    call qword ptr [rax+112]
    test eax,eax
    jnz fail
    mov rcx,rbx
    mov edx,1
    mov rax,[rbx]
    call qword ptr [rax+120]
    cmp eax,32
    jne fail
    mov rcx,[rsp+736]
    lea rdx,[rsp+744]
    mov rax,[rcx]
    call qword ptr [rax+72]
    lea rdx,[rsp+744]
    cmp rax,rdx
    jne fail
    mov rcx,[rsp+736]
    lea rdx,[rsp+752]
    mov rax,[rcx]
    call qword ptr [rax+80]
    lea rdx,[rsp+752]
    cmp rax,rdx
    jne fail
    mov rcx,rbx
    lea rdx,[rip+linear_sampler_desc]
    cmp dword ptr [rsp+180],0
    je dynamic_desc_ready
    lea rdx,[rip+point_sampler_desc]
dynamic_desc_ready:
    mov r8,[rsp+744]
    add r8,32
    mov rax,[rbx]
    call qword ptr [rax+176]
    mov rax,[rsp+456]
    mov [rsp+760],rax
    mov rax,[rsp+736]
    mov [rsp+768],rax
    mov rcx,r13
    mov edx,2
    lea r8,[rsp+760]
    mov rax,[r13]
    call qword ptr [rax+224]
    mov rcx,r13
    mov edx,1
    mov r8,[rsp+752]
    add r8,32
    mov rax,[r13]
    call qword ptr [rax+256]
    mov qword ptr [rsp+760],0
    mov qword ptr [rsp+768],0
.else
    mov rcx,r13
    mov edx,1
    lea r8,[rsp+456]
    mov rax,[r13]
    call qword ptr [rax+224]
.endif
    mov rcx,r13
    xor edx,edx
    mov r8,[rsp+472]
    mov rax,[r13]
    call qword ptr [rax+256]
    // Destroy the caller's copy-location and barrier descriptors.
    mov qword ptr [rsp+640],0
    mov qword ptr [rsp+688],0
    mov qword ptr [rsp+488],0
.endif
.if cbv_mode == 1
    // Bind the second 256-byte window of the same upload allocation.
    mov rcx,r13
    xor edx,edx
    mov r8,[rsp+400]
    add r8,256
    mov rax,[r13]
    call qword ptr [rax+304]
.endif
    mov rcx,r13
    mov rdx,r15
    mov rax,[r13]
    call qword ptr [rax+200]
    mov rcx,r13
    mov edx,4
    mov rax,[r13]
    call qword ptr [rax+160]
    mov rcx,r13
    mov edx,1
    lea r8,[rsp+384]
    xor r9d,r9d
    mov qword ptr [rsp+32],0
    mov rax,[r13]
    call qword ptr [rax+368]
    mov rcx,r13
    mov edx,1
    lea r8,[rip+full_viewport]
    mov rax,[r13]
    call qword ptr [rax+168]
    mov rcx,r13
    mov edx,1
    lea r8,[rip+full_scissor]
    mov rax,[r13]
    call qword ptr [rax+176]
    mov rcx,r13
    mov edx,3
    mov r8d,1
    xor r9d,r9d
    mov qword ptr [rsp+32],0
    mov rax,[r13]
    call qword ptr [rax+96]
.if cbv_mode == 1
    // Rebind after DrawInstanced. The recorded draw must retain offset 256,
    // not the new offset zero (which contains vertex data).
    mov rcx,r13
    xor edx,edx
    mov r8,[rsp+400]
    mov rax,[r13]
    call qword ptr [rax+304]
    // Change CBV contents after recording, then keep the mapping live until
    // submission so the queue must consume the latest actual user bytes.
    mov rcx,[rsp+368]
    xor edx,edx
    xor r8d,r8d
    lea r9,[rsp+392]
    mov rax,[rcx]
    call qword ptr [rax+64]
    test eax,eax
    jnz fail
    mov rax,[rsp+392]
    mov dword ptr [rax+256],0x3e800000
    mov dword ptr [rax+260],0x3f000000
    mov dword ptr [rax+264],0x40000000
    mov dword ptr [rax+268],0x3f000000
    cmp dword ptr [rsp+180],0
    je cbv_updated
    mov dword ptr [rax+268],0x3e800000
cbv_updated:
.endif
    // The vertex-buffer descriptor must be captured by value.
    mov qword ptr [rsp+400],-1
    mov qword ptr [rsp+408],-1
.if cbv_mode >= 2
    // All three resource slots are occupied. Submit the draw, reset the
    // synchronous list, and release the SRV before allocating readback.
    mov rcx,r13
    mov rax,[r13]
    call qword ptr [rax+72]
    test eax,eax
    jnz fail
    mov rsi,[rsp+72]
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
    mov rcx,[rsp+448]
    mov rax,[rcx]
    call qword ptr [rax+16]
    test eax,eax
    jnz fail
    mov rcx,[rsp+456]
    mov rax,[rcx]
    call qword ptr [rax+16]
    test eax,eax
    jnz fail
.if cbv_mode >= 4
    mov rcx,[rsp+736]
    mov rax,[rcx]
    call qword ptr [rax+16]
    test eax,eax
    jnz fail
.endif
.endif
    // Query the actual row pitch and placed footprint at base offset zero.
    mov rcx,rbx
    lea rdx,[rip+target_desc]
    xor r8d,r8d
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
    cmp qword ptr [rsp+512],0
    jne fail
    cmp dword ptr [rsp+520],28
    jne fail
    cmp dword ptr [rsp+524],32
    jne fail
    cmp dword ptr [rsp+528],32
    jne fail
    cmp dword ptr [rsp+532],1
    jne fail
    cmp dword ptr [rsp+536],256
    jne fail
    cmp dword ptr [rsp+544],32
    jne fail
    cmp qword ptr [rsp+552],128
    jne fail
    cmp qword ptr [rsp+560],8064
    jne fail
    // Allocate the entire padded footprint in a readback heap.
    mov rcx,rbx
    lea rdx,[rip+readback_properties]
    xor r8d,r8d
    lea r9,[rip+readback_desc]
    mov qword ptr [rsp+32],1024
    mov qword ptr [rsp+40],0
    lea rax,[rip+resource_iid]
    mov [rsp+48],rax
    lea rax,[rsp+424]
    mov [rsp+56],rax
    mov rax,[rbx]
    call qword ptr [rax+216]
    test eax,eax
    jnz fail
    // Transition rendered texture to COPY_SOURCE, then record the copy.
    mov dword ptr [rsp+340],4
    mov dword ptr [rsp+344],2048
    mov rcx,r13
    mov edx,1
    lea r8,[rsp+320]
    mov rax,[r13]
    call qword ptr [rax+208]
    lea rdi,[rsp+640]
    xor eax,eax
    mov ecx,12
    rep stosq
    mov rax,[rsp+424]
    mov [rsp+640],rax
    mov dword ptr [rsp+648],1
    lea rsi,[rsp+512]
    lea rdi,[rsp+656]
    mov ecx,4
    rep movsq
    mov [rsp+688],r14
    mov rcx,r13
    lea rdx,[rsp+640]
    xor r8d,r8d
    xor r9d,r9d
    mov qword ptr [rsp+32],0
    lea rax,[rsp+688]
    mov [rsp+40],rax
    mov qword ptr [rsp+48],0
    mov rax,[r13]
    call qword ptr [rax+128]
    // Copy locations are snapshots as well.
    mov qword ptr [rsp+640],0
    mov qword ptr [rsp+688],0
    // Map before submission; the destination must still be all zero.
    mov rcx,[rsp+424]
    xor edx,edx
    xor r8d,r8d
    lea r9,[rsp+432]
    mov rax,[rcx]
    call qword ptr [rax+64]
    test eax,eax
    jnz fail
    mov rdi,[rsp+432]
    mov ecx,1024
    xor eax,eax
    repe scasq
    jne fail
    // Queue submission publishes the bytes into the existing mapping.
    mov rcx,r13
    mov rax,[r13]
    call qword ptr [rax+72]
    test eax,eax
    jnz fail
    mov rsi,[rsp+72]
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
row:
    mov rdx,[rsp+432]
    mov eax,edi
    shl eax,8
    add rdx,rax
    mov [rsp+440],rdx
    xor ecx,ecx
pixel:
    xor eax,eax
    lea edx,[rdi+rcx]
    cmp edx,15
    jae check
.if cbv_mode == 1
    // Independent integer oracle: p * (.25,.5,2,.5 or .25).
    // Round pixel centers to RGBA8 without using shader arithmetic.
    lea eax,[rcx*2+1]
    imul eax,eax,255
    add eax,4
    shr eax,3
    mov r8d,255
    cmp eax,r8d
    cmova eax,r8d
    lea edx,[rdi*2+1]
    imul edx,edx,255
    add edx,2
    shr edx,2
    cmp edx,r8d
    cmova edx,r8d
    shl edx,8
    or eax,edx
    cmp dword ptr [rsp+180],0
    jne cbv_odd
    or eax,0x80800000
    jmp check
cbv_odd:
    or eax,0x40ff0000
    jmp check
.elseif cbv_mode == 5
    // Odd PID uses MaxLOD zero, even PID reads the uploaded blue mip.
    cmp dword ptr [rsp+180],0
    jne mip_base_pixel
    mov eax,0xffffffff
    test ecx,ecx
    jne mip_green
    mov al,128
mip_green:
    test edi,edi
    jne check
    mov ah,128
    jmp check
mip_base_pixel:
    mov eax,0xffffffff
    test ecx,ecx
    jne check
    mov al,192
    jmp check
.elseif cbv_mode >= 3
    // Odd PID: point sampler (root 1.0), z=.5.
    // Even PID: linear sampler (root 1.1), z=.25.
    // At x=.5 bilinear sampling averages the zero and colored columns.
    cmp dword ptr [rsp+180],0
    je linear_pixel
    mov eax,0xffffffff
    test ecx,ecx
    jne check
    mov al,192
    jmp check
linear_pixel:
    mov eax,0xffc0ffff
    test ecx,ecx
    jne check
    mov eax,0xff80ffa0
    test edi,edi
    jne check
    mov eax,0xff80c0a0
    jmp check
.elseif cbv_mode == 2
    // Independent RGBA8 oracle: T.Load(1,2,0) + SV_Position.
    mov eax,0xffc0ffff
    test ecx,ecx
    jne srv_blue
    mov al,192
srv_blue:
    cmp dword ptr [rsp+180],0
    je check
    or eax,0x00ff0000
.else
    mov eax,0xff40ffff
    test edi,edi
    jne green
    mov al,128
green:
    test ecx,ecx
    jne blue
    and eax,0xffff00ff
    or eax,0x8000
blue:
    cmp dword ptr [rsp+180],0
    je check
    xor eax,0x00c00000
.endif
check:
    mov rdx,[rsp+440]
    cmp [rdx+rcx*4],eax
    jne fail
    inc ecx
    cmp ecx,32
    jb pixel
    // Verify the entire unused 128-byte row padding remained zero.
    mov rdx,[rsp+440]
    mov ecx,16
padding:
    cmp qword ptr [rdx+128],0
    jne fail
    add rdx,8
    dec ecx
    jnz padding
    inc edi
    cmp edi,32
    jb row
    mov rcx,[rsp+424]
    xor edx,edx
    lea r8,[rip+empty_range]
    mov rax,[rcx]
    call qword ptr [rax+72]
.if cbv_mode == 1
    mov rcx,[rsp+368]
    xor edx,edx
    xor r8d,r8d
    mov rax,[rcx]
    call qword ptr [rax+72]
.endif
    mov rcx,r15
    mov rax,[r15]
    call qword ptr [rax+16]
    test eax,eax
    jnz fail
.if cbv_mode >= 2
    // The closed copy list must reject a released render target.
    mov rcx,r14
    mov rax,[r14]
    call qword ptr [rax+16]
    test eax,eax
    jnz fail
.endif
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
    // Task-exit cleanup also reclaims the remaining resource and objects.
    call qword ptr [rip+__imp_GetCurrentProcessId]
    mov ecx,eax
    call qword ptr [rip+__imp_ExitProcess]
    ud2
fail:
    mov ecx,0xde6a
    call qword ptr [rip+__imp_ExitProcess]
    ud2
.section .rdata,"dr"
.p2align 3
properties:
    .long 1,0,0,1,1
upload_properties:
    .long 2,0,0,1,1
readback_properties:
    .long 3,0,0,1,1
.p2align 3
empty_range:
    .quad 0,0
readback_desc:
    .long 1,0
    .quad 0,8192
    .long 1
    .short 1,1
    .long 0,1,0,1,0,0
.p2align 3
description:
    .long 1,0
.if cbv_mode == 5
    .quad 0,2048
.elseif cbv_mode >= 2
    .quad 0,1536
.else
    .quad 0,512
.endif
    .long 1
    .short 1,1
    .long 0,1,0,1,0,0
heap_desc:
    .long 0,4,0,0
rtv_heap_desc:
    .long 2,1,0,0
.if cbv_mode >= 2
srv_heap_desc:
    .long 0,1,1,0
.if cbv_mode >= 4
sampler_heap_desc:
    .long 1,2,1,0
point_sampler_desc:
    .long 0,3,3,3,0,1,8,0,0,0,0,0,0
linear_sampler_desc:
.if cbv_mode == 5
    .long 0x15,3,3,3,0,1,8,0,0,0,0,0,0x3f800000
.else
    .long 0x15,3,3,3,0,1,8,0,0,0,0,0,0
.endif
.endif
.p2align 3
srv_texture_desc:
    .long 3,0
    .quad 0,2
    .long 3
.if cbv_mode == 5
    .short 1,2
.else
    .short 1,1
.endif
    .long 28,1,0,0,0,0
.endif
heap_iid:
    .byte 0x1d,0x47,0xfb,0x8e,0x6c,0x61,0x49,0x4f,0x90,0xf7,0x12,0x7b,0xb7,0x63,0xfa,0x51
position_name:
    .asciz "POSITION"
.p2align 3
full_viewport:
    .float 0.0,0.0,32.0,32.0,0.0,1.0
full_scissor:
    .long 0,0,32,32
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
root_iid:
    .byte 0x66,0x6b,0x4a,0xc5,0xdf,0x72,0xe8,0x4e,0x8b,0xe5,0xa9,0x46,0xa1,0x42,0x92,0x14
pso_iid:
    .byte 0xf3,0x30,0x5a,0x76,0x24,0xf6,0x6f,0x4c,0xa8,0x28,0xac,0xe9,0x48,0x62,0x24,0x45
.p2align 3
target_desc:
    .long 3,0
    .quad 0,32
    .long 32
    .short 1,1
    .long 28,1,0,0,1,0
registers:
    .float -1.0,1.0,0.25,1.0
    .float 0.0,1.0,0.25,1.0
    .float -1.0,0.0,0.25,1.0
.p2align 3
vertex_bytes:
"#, ".incbin \"", env!("SYSVOID_DXIL_VERTEX_FIXTURE"), "\"\n", r#"
vertex_end:
.p2align 3
pixel_bytes:
"#, ".incbin \"", env!("SYSVOID_DXIL_PIXEL_FIXTURE"), "\"\n", r#"
pixel_end:
.p2align 3
root10_bytes:
"#, ".incbin \"", env!("SYSVOID_DXIL_ROOT10_FIXTURE"), "\"\n", r#"
root10_end:
.p2align 3
root11_bytes:
"#, ".incbin \"", env!("SYSVOID_DXIL_ROOT11_FIXTURE"), "\"\n", r#"
root11_end:
"#));
