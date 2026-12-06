#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_win32_registry_entry
sysvoid_win32_registry_entry:
    push rbx
    push rsi
    push r12
    sub rsp, 224
    call qword ptr [rip+__imp_GetCurrentProcessId]
    mov esi,eax
    // Create HKCU\\Software\\SysVoid with QUERY|SET|CREATE.
    mov rcx,0xffffffff80000001
    lea rdx,[rip+key_name]
    xor r8d,r8d
    xor r9d,r9d
    mov qword ptr [rsp+32],0
    mov qword ptr [rsp+40],15
    mov qword ptr [rsp+48],0
    lea rax,[rsp+80]
    mov [rsp+56],rax
    lea rax,[rsp+88]
    mov [rsp+64],rax
    call qword ptr [rip+__imp_RegCreateKeyExW]
    test eax,eax
    jnz 9f
    cmp dword ptr [rsp+88],1
    jne 9f
    mov rbx,[rsp+80]
    mov [rsp+96],esi
    // Invalid source must not create a value.
    mov rcx,rbx
    lea rdx,[rip+value_name]
    xor r8d,r8d
    mov r9d,4
    mov qword ptr [rsp+32],1
    mov qword ptr [rsp+40],4
    call qword ptr [rip+__imp_RegSetValueExW]
    cmp eax,998
    jne 9f
    mov rcx,rbx
    lea rdx,[rip+value_name]
    xor r8d,r8d
    lea r9,[rsp+104]
    mov qword ptr [rsp+32],0
    lea rax,[rsp+108]
    mov [rsp+40],rax
    call qword ptr [rip+__imp_RegQueryValueExW]
    cmp eax,2
    jne 9f
    mov rcx,rbx
    lea rdx,[rip+value_name]
    xor r8d,r8d
    mov r9d,4
    lea rax,[rsp+96]
    mov [rsp+32],rax
    mov qword ptr [rsp+40],4
    call qword ptr [rip+__imp_RegSetValueExW]
    test eax,eax
    jnz 9f
    // Open case-insensitive key with query-only access.
    mov rcx,0x80000001
    lea rdx,[rip+key_lower]
    xor r8d,r8d
    mov r9d,1
    lea rax,[rsp+112]
    mov [rsp+32],rax
    call qword ptr [rip+__imp_RegOpenKeyExW]
    test eax,eax
    jnz 9f
    mov r12,[rsp+112]
    mov rcx,r12
    lea rdx,[rip+value_name]
    xor r8d,r8d
    mov r9d,4
    lea rax,[rsp+96]
    mov [rsp+32],rax
    mov qword ptr [rsp+40],4
    call qword ptr [rip+__imp_RegSetValueExW]
    cmp eax,5
    jne 9f
    // Size-only query.
    mov rcx,r12
    lea rdx,[rip+value_lower]
    xor r8d,r8d
    lea r9,[rsp+104]
    mov qword ptr [rsp+32],0
    lea rax,[rsp+108]
    mov [rsp+40],rax
    call qword ptr [rip+__imp_RegQueryValueExW]
    test eax,eax
    jnz 9f
    cmp dword ptr [rsp+104],4
    jne 9f
    cmp dword ptr [rsp+108],4
    jne 9f
    // Insufficient buffer must leave data unchanged and report required size.
    mov dword ptr [rsp+120],0xa5a5a5a5
    mov dword ptr [rsp+108],2
    mov rcx,r12
    lea rdx,[rip+value_lower]
    xor r8d,r8d
    lea r9,[rsp+104]
    lea rax,[rsp+120]
    mov [rsp+32],rax
    lea rax,[rsp+108]
    mov [rsp+40],rax
    call qword ptr [rip+__imp_RegQueryValueExW]
    cmp eax,234
    jne 9f
    cmp dword ptr [rsp+120],0xa5a5a5a5
    jne 9f
    cmp dword ptr [rsp+108],4
    jne 9f
    mov rcx,r12
    lea rdx,[rip+value_lower]
    xor r8d,r8d
    lea r9,[rsp+104]
    lea rax,[rsp+120]
    mov [rsp+32],rax
    lea rax,[rsp+108]
    mov [rsp+40],rax
    call qword ptr [rip+__imp_RegQueryValueExW]
    test eax,eax
    jnz 9f
    cmp [rsp+120],esi
    jne 9f
    // Add a temporary value to exercise enumeration and deletion.
    mov rcx,rbx
    lea rdx,[rip+temp_name]
    xor r8d,r8d
    mov r9d,4
    lea rax,[rsp+96]
    mov [rsp+32],rax
    mov qword ptr [rsp+40],4
    call qword ptr [rip+__imp_RegSetValueExW]
    test eax,eax
    jnz 9f
    mov rcx,r12
    lea rdx,[rip+temp_name]
    call qword ptr [rip+__imp_RegDeleteValueW]
    cmp eax,5
    jne 9f
    // Enumerate second value with insufficient name capacity.
    mov dword ptr [rsp+128],1
    mov dword ptr [rsp+132],4
    mov dword ptr [rsp+136],0xa5a5a5a5
    mov dword ptr [rsp+160],0xa5a5a5a5
    mov rcx,r12
    mov edx,1
    lea r8,[rsp+136]
    lea r9,[rsp+128]
    mov qword ptr [rsp+32],0
    lea rax,[rsp+104]
    mov [rsp+40],rax
    lea rax,[rsp+160]
    mov [rsp+48],rax
    lea rax,[rsp+132]
    mov [rsp+56],rax
    call qword ptr [rip+__imp_RegEnumValueW]
    cmp eax,234
    jne 9f
    cmp dword ptr [rsp+128],4
    jne 9f
    cmp dword ptr [rsp+136],0xa5a5a5a5
    jne 9f
    cmp dword ptr [rsp+160],0xa5a5a5a5
    jne 9f
    mov dword ptr [rsp+128],8
    mov rcx,r12
    mov edx,1
    lea r8,[rsp+136]
    lea r9,[rsp+128]
    call qword ptr [rip+__imp_RegEnumValueW]
    test eax,eax
    jnz 9f
    cmp dword ptr [rsp+136],0x00650074
    jne 9f
    cmp dword ptr [rsp+140],0x0070006d
    jne 9f
    cmp word ptr [rsp+144],0
    jne 9f
    cmp dword ptr [rsp+104],4
    jne 9f
    cmp dword ptr [rsp+132],4
    jne 9f
    cmp [rsp+160],esi
    jne 9f
    mov rcx,rbx
    lea rdx,[rip+temp_name]
    call qword ptr [rip+__imp_RegDeleteValueW]
    test eax,eax
    jnz 9f
    mov rcx,rbx
    lea rdx,[rip+temp_name]
    call qword ptr [rip+__imp_RegDeleteValueW]
    cmp eax,2
    jne 9f
    mov rcx,r12
    mov edx,1
    lea r8,[rsp+136]
    lea r9,[rsp+128]
    call qword ptr [rip+__imp_RegEnumValueW]
    cmp eax,259
    jne 9f
    mov rcx,rbx
    call qword ptr [rip+__imp_RegCloseKey]
    test eax,eax
    jnz 9f
    mov rcx,rbx
    call qword ptr [rip+__imp_RegCloseKey]
    cmp eax,6
    jne 9f
    // Browse the immediate children of HKCU using the root pseudo-handle.
    mov dword ptr [rsp+176],1
    mov dword ptr [rsp+184],0xa5a5a5a5
    mov rcx,0xffffffff80000001
    xor edx,edx
    lea r8,[rsp+184]
    lea r9,[rsp+176]
    mov qword ptr [rsp+32],0
    mov qword ptr [rsp+40],0
    mov qword ptr [rsp+48],0
    mov qword ptr [rsp+56],0
    call qword ptr [rip+__imp_RegEnumKeyExW]
    cmp eax,234
    jne 9f
    cmp dword ptr [rsp+184],0xa5a5a5a5
    jne 9f
    mov dword ptr [rsp+176],12
    mov rcx,0xffffffff80000001
    xor edx,edx
    lea r8,[rsp+184]
    lea r9,[rsp+176]
    call qword ptr [rip+__imp_RegEnumKeyExW]
    test eax,eax
    jnz 9f
    cmp dword ptr [rsp+176],8
    jne 9f
    cmp dword ptr [rsp+184],0x006f0073
    jne 9f
    cmp word ptr [rsp+200],0
    jne 9f
    // Reopen SysVoid for create/delete and enumerate.
    mov rcx,0xffffffff80000001
    lea rdx,[rip+key_name]
    xor r8d,r8d
    mov r9d,15
    lea rax,[rsp+80]
    mov [rsp+32],rax
    call qword ptr [rip+__imp_RegOpenKeyExW]
    test eax,eax
    jnz 9f
    mov rbx,[rsp+80]
    mov rcx,rbx
    lea rdx,[rip+child_name]
    xor r8d,r8d
    xor r9d,r9d
    mov qword ptr [rsp+32],0
    mov qword ptr [rsp+40],15
    mov qword ptr [rsp+48],0
    lea rax,[rsp+168]
    mov [rsp+56],rax
    mov qword ptr [rsp+64],0
    call qword ptr [rip+__imp_RegCreateKeyExW]
    test eax,eax
    jnz 9f
    mov rcx,rbx
    lea rdx,[rip+child_name]
    call qword ptr [rip+__imp_RegDeleteKeyW]
    cmp eax,170
    jne 9f
    mov rcx,[rsp+168]
    call qword ptr [rip+__imp_RegCloseKey]
    test eax,eax
    jnz 9f
    mov rcx,r12
    lea rdx,[rip+child_name]
    call qword ptr [rip+__imp_RegDeleteKeyW]
    cmp eax,5
    jne 9f
    mov rcx,rbx
    mov edx,0
    lea r8,[rsp+184]
    lea r9,[rsp+176]
    mov dword ptr [rsp+176],12
    mov qword ptr [rsp+32],0
    mov qword ptr [rsp+40],0
    mov qword ptr [rsp+48],0
    mov qword ptr [rsp+56],0
    call qword ptr [rip+__imp_RegEnumKeyExW]
    test eax,eax
    jnz 9f
    cmp dword ptr [rsp+176],5
    jne 9f
    cmp dword ptr [rsp+184],0x00680063
    jne 9f
    mov rcx,rbx
    lea rdx,[rip+child_name]
    call qword ptr [rip+__imp_RegDeleteKeyW]
    test eax,eax
    jnz 9f
    mov rcx,rbx
    lea rdx,[rip+child_name]
    call qword ptr [rip+__imp_RegDeleteKeyW]
    cmp eax,2
    jne 9f
    mov rcx,rbx
    xor edx,edx
    lea r8,[rsp+184]
    lea r9,[rsp+176]
    call qword ptr [rip+__imp_RegEnumKeyExW]
    cmp eax,259
    jne 9f
    mov rcx,rbx
    call qword ptr [rip+__imp_RegCloseKey]
    test eax,eax
    jnz 9f
    // The query handle is left open for task teardown.
    mov ecx,esi
    call qword ptr [rip+__imp_ExitProcess]
    ud2
9:
    mov ecx,0xdead
    call qword ptr [rip+__imp_ExitProcess]
    ud2
.section .rdata,"dr"
.p2align 1
key_name:
    .short 83,111,102,116,119,97,114,101,92,83,121,115,86,111,105,100,0
key_lower:
    .short 115,111,102,116,119,97,114,101,92,115,121,115,118,111,105,100,0
value_name:
    .short 80,105,100,0
value_lower:
    .short 112,105,100,0
temp_name:
    .short 84,101,109,112,0
child_name:
    .short 67,104,105,108,100,0
"#);
