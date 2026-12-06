#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_win32_write_entry
sysvoid_win32_write_entry:
    push rbx
    push rsi
    push r12
    push r13
    push r14
    sub rsp, 96
    call qword ptr [rip + __imp_GetCurrentProcessId]
    mov esi, eax
    lea r12, [rip+dir1]
    lea r13, [rip+file1]
    lea r14, [rip+foreign2]
    cmp esi, 0x4701
    je 1f
    lea r12, [rip+dir2]
    lea r13, [rip+file2]
    lea r14, [rip+foreign1]
1:
    lea rcx, [rip+system]
    xor edx, edx
    call qword ptr [rip+__imp_CreateDirectoryW]
    test eax,eax
    jnz 9f
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,5
    jne 9f
    mov rcx,r14
    xor edx,edx
    call qword ptr [rip+__imp_CreateDirectoryW]
    test eax,eax
    jnz 9f
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,5
    jne 9f
    mov rcx,r12
    xor edx,edx
    call qword ptr [rip+__imp_CreateDirectoryW]
    test eax,eax
    jz 9f
    mov rcx,r13
    mov edx,0xc0000000
    xor r8d,r8d
    xor r9d,r9d
    mov qword ptr [rsp+32],1
    mov qword ptr [rsp+40],128
    mov qword ptr [rsp+48],0
    call qword ptr [rip+__imp_CreateFileW]
    cmp rax,-1
    je 9f
    mov rbx,rax
    // Invalid pointer must not advance cursor or modify the file.
    mov rcx,rbx
    xor edx,edx
    mov r8d,4
    lea r9,[rsp+64]
    mov qword ptr [rsp+32],0
    call qword ptr [rip+__imp_WriteFile]
    test eax,eax
    jnz 9f
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,998
    jne 9f
    mov [rsp+80],esi
    mov rcx,rbx
    lea rdx,[rsp+80]
    mov r8d,4
    lea r9,[rsp+64]
    call qword ptr [rip+__imp_WriteFile]
    test eax,eax
    jz 9f
    cmp dword ptr [rsp+64],4
    jne 9f
    // Flush only a write-capable handle.
    mov rcx,rbx
    call qword ptr [rip+__imp_FlushFileBuffers]
    test eax,eax
    jz 9f
    mov rcx,rbx
    call qword ptr [rip+__imp_CloseHandle]
    test eax,eax
    jz 9f
    // CREATE_NEW must refuse existing content rather than truncating.
    mov rcx,r13
    mov edx,0xc0000000
    xor r8d,r8d
    xor r9d,r9d
    mov qword ptr [rsp+32],1
    mov qword ptr [rsp+40],128
    mov qword ptr [rsp+48],0
    call qword ptr [rip+__imp_CreateFileW]
    cmp rax,-1
    jne 9f
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,80
    jne 9f
    mov rcx,r13
    mov edx,0x80000000
    mov r8d,1
    xor r9d,r9d
    mov qword ptr [rsp+32],3
    call qword ptr [rip+__imp_CreateFileW]
    cmp rax,-1
    je 9f
    mov rbx,rax
    // Read-only handles must not write even in a write-enabled task.
    mov rcx,rbx
    lea rdx,[rsp+80]
    mov r8d,4
    lea r9,[rsp+64]
    mov qword ptr [rsp+32],0
    call qword ptr [rip+__imp_WriteFile]
    test eax,eax
    jnz 9f
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,5
    jne 9f
    mov rcx,rbx
    call qword ptr [rip+__imp_FlushFileBuffers]
    test eax,eax
    jnz 9f
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,5
    jne 9f
    // Seek to EOF then attempt invalid output pointer with FILE_BEGIN.
    mov rcx,rbx
    xor edx,edx
    lea r8,[rsp+72]
    mov r9d,2
    call qword ptr [rip+__imp_SetFilePointerEx]
    test eax,eax
    jz 9f
    cmp qword ptr [rsp+72],4
    jne 9f
    mov rcx,rbx
    xor edx,edx
    mov r8,1
    xor r9d,r9d
    call qword ptr [rip+__imp_SetFilePointerEx]
    test eax,eax
    jnz 9f
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,998
    jne 9f
    // Query current offset and confirm failed seek did not move it.
    mov rcx,rbx
    xor edx,edx
    lea r8,[rsp+72]
    mov r9d,1
    call qword ptr [rip+__imp_SetFilePointerEx]
    test eax,eax
    jz 9f
    cmp qword ptr [rsp+72],4
    jne 9f
    // Seek backwards relative to EOF; output pointer is optional.
    mov rcx,rbx
    mov rdx,-4
    xor r8d,r8d
    mov r9d,2
    call qword ptr [rip+__imp_SetFilePointerEx]
    test eax,eax
    jz 9f
    mov rcx,rbx
    lea rdx,[rsp+68]
    mov r8d,4
    lea r9,[rsp+64]
    call qword ptr [rip+__imp_ReadFile]
    test eax,eax
    jz 9f
    cmp dword ptr [rsp+64],4
    jne 9f
    cmp dword ptr [rsp+68],esi
    jne 9f
    mov rcx,rbx
    lea rdx,[rsp+68]
    mov r8d,4
    lea r9,[rsp+64]
    call qword ptr [rip+__imp_ReadFile]
    test eax,eax
    jz 9f
    cmp dword ptr [rsp+64],0
    jne 9f
    // Reject delete/rename of the still-open data file.
    lea r12,[rip+temp1]
    lea r14,[rip+moved1]
    cmp esi,0x4701
    je 3f
    lea r12,[rip+temp2]
    lea r14,[rip+moved2]
3:
    mov rcx,r13
    call qword ptr [rip+__imp_DeleteFileW]
    test eax,eax
    jnz 9f
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,32
    jne 9f
    mov rcx,r13
    mov rdx,r14
    call qword ptr [rip+__imp_MoveFileW]
    test eax,eax
    jnz 9f
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,32
    jne 9f
    // Create a second empty file and close it before mutation.
    mov rcx,r12
    mov edx,0xc0000000
    xor r8d,r8d
    xor r9d,r9d
    mov qword ptr [rsp+32],1
    mov qword ptr [rsp+40],128
    mov qword ptr [rsp+48],0
    call qword ptr [rip+__imp_CreateFileW]
    cmp rax,-1
    je 9f
    mov rcx,rax
    call qword ptr [rip+__imp_CloseHandle]
    test eax,eax
    jz 9f
    // MoveFileW must never overwrite an existing file.
    mov rcx,r12
    mov rdx,r13
    call qword ptr [rip+__imp_MoveFileW]
    test eax,eax
    jnz 9f
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,183
    jne 9f
    mov rcx,r12
    mov rdx,r14
    call qword ptr [rip+__imp_MoveFileW]
    test eax,eax
    jz 9f
    mov rcx,r12
    call qword ptr [rip+__imp_DeleteFileW]
    test eax,eax
    jnz 9f
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,2
    jne 9f
    // Open the renamed file to prove the new name actually exists.
    mov rcx,r14
    mov edx,0x80000000
    mov r8d,1
    xor r9d,r9d
    mov qword ptr [rsp+32],3
    call qword ptr [rip+__imp_CreateFileW]
    cmp rax,-1
    je 9f
    mov rcx,rax
    call qword ptr [rip+__imp_CloseHandle]
    test eax,eax
    jz 9f
    mov rcx,r14
    call qword ptr [rip+__imp_DeleteFileW]
    test eax,eax
    jz 9f
    mov rcx,r14
    call qword ptr [rip+__imp_DeleteFileW]
    test eax,eax
    jnz 9f
    call qword ptr [rip+__imp_GetLastError]
    cmp eax,2
    jne 9f
    // Keep read handle open; task teardown must reclaim it.
    mov ecx,esi
    call qword ptr [rip+__imp_ExitProcess]
    ud2
9:
    mov ecx,0xdead
    call qword ptr [rip+__imp_ExitProcess]
    ud2
.section .rdata,"dr"
.p2align 1
dir1:
    .short 67,58,92,85,115,101,114,115,92,85,115,101,114,49,92,65,112,112,0
dir2:
    .short 67,58,92,85,115,101,114,115,92,85,115,101,114,50,92,65,112,112,0
file1:
    .short 67,58,92,85,115,101,114,115,92,85,115,101,114,49,92,65,112,112,92,68,97,116,97,46,98,105,110,0
file2:
    .short 67,58,92,85,115,101,114,115,92,85,115,101,114,50,92,65,112,112,92,68,97,116,97,46,98,105,110,0
foreign1:
    .short 67,58,92,85,115,101,114,115,92,85,115,101,114,49,92,68,101,110,105,101,100,0
foreign2:
    .short 67,58,92,85,115,101,114,115,92,85,115,101,114,50,92,68,101,110,105,101,100,0
system:
    .short 67,58,92,87,105,110,100,111,119,115,92,68,101,110,105,101,100,0
temp1:
    .short 67,58,92,85,115,101,114,115,92,85,115,101,114,49,92,65,112,112,92,84,101,109,112,46,98,105,110,0
temp2:
    .short 67,58,92,85,115,101,114,115,92,85,115,101,114,50,92,65,112,112,92,84,101,109,112,46,98,105,110,0
moved1:
    .short 67,58,92,85,115,101,114,115,92,85,115,101,114,49,92,65,112,112,92,77,111,118,101,100,46,98,105,110,0
moved2:
    .short 67,58,92,85,115,101,114,115,92,85,115,101,114,50,92,65,112,112,92,77,111,118,101,100,46,98,105,110,0
"#);
