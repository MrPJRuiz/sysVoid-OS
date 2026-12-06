.text
.globl _start
_start:
    mov [rip + file_stack_top], rsp
    // The isolation test supplies a supervisor-only alias in RSI.
    test rsi, rsi
    jz 1f
    mov al, [rsi]
    ud2
1:
    // The preemption build asks task 1 to do work without a syscall.
    test edx, edx
    jz 4f
    movq xmm5, rdi
    mov ecx, 4000000
5:
    pause
    dec ecx
    jnz 5b
    movq rax, xmm5
    cmp rax, rdi
    jne 2f
4:
    test r8, r8
    jz 6f
    push rdi
    call file_probe
    pop rdi
    test eax, eax
    jnz 2f
6:
    // Check initialized data, zero-initialized data, and the user stack.
    cmp qword ptr [rip + boot_check_seed], 1
    jne 2f
    cmp qword ptr [rip + boot_check_result], 0
    jne 2f
    push rdi
    pop rdi
    lea rbx, [rdi + 1]
    mov eax, 2
    int 0x80
    mov [rip + boot_check_result], rax
    cmp [rip + boot_check_result], rbx
    jne 2f
    // Keep task-specific state in a GPR, the stack, and XMM0 across yield.
    push rax
    movq xmm0, rax
    mov eax, 3
    int 0x80
    test rax, rax
    jne 2f
    pop rdi
    cmp rdi, rbx
    jne 2f
    movq rdx, xmm0
    cmp rdx, rdi
    jne 2f
    cmp [rip + boot_check_result], rdi
    jne 2f
    jmp 3f
2:
    mov edi, 1
3:
    mov eax, 1
    int 0x80
    ud2

.data
.p2align 3
boot_check_seed:
    .quad 1

.bss
.p2align 12
boot_check_result:
    .zero 8


.text
.macro file_call number
    mov eax, \number
    int 0x80
.endm
.macro file_ok
    test rdx, rdx
    jnz file_fail
.endm
.macro file_fault
    cmp edx, 2
    jne file_fail
.endm
file_probe:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov r15, r9 // Supervisor alias supplied only to this development test.
    mov ebp, 1000
    cmp edi, 41
    je 7f
    mov byte ptr [rip + file_path + 10], '2'
    mov byte ptr [rip + moved_path + 10], '2'
    mov byte ptr [rip + other_path + 10], '1'
    mov byte ptr [rip + create_dir + 9], '2'
    mov byte ptr [rip + create_path + 9], '2'
    mov byte ptr [rip + extra_path + 9], '2'
    mov ebp, 1001
7:
    lea rdi, [rip + file_path]
    mov esi, 15
    mov edx, 2
    file_call 10
    file_ok
    mov r12, rax
    mov r13, rax
    xor r13, 7 // A distinct slot token; never the handle just opened.
    // The other task has already opened its own descriptor when we resume.
    mov byte ptr [rip + file_output], 0xcc
    mov rdi, r13
    lea rsi, [rip + file_output]
    mov edx, 1
    file_call 11
    cmp edx, 3
    jne file_fail
    cmp byte ptr [rip + file_output], 0xcc
    jne file_fail
    lea rdi, [rip + other_path]
    mov esi, 15
    mov edx, 0
    file_call 10
    cmp edx, 3
    jne file_fail
    mov rdi, r12
    lea rsi, [rip + file_stat]
    mov edx, 32
    file_call 18
    file_ok
    cmp dword ptr [rip + file_stat], ebp
    jne file_fail
    cmp qword ptr [rip + file_stat + 16], 8
    jne file_fail
    cmp dword ptr [rip + file_stat + 12], 0
    jne file_fail
    cmp dword ptr [rip + file_stat + 28], 1
    jne file_fail
    mov rdi, r12
    lea rsi, [rip + file_output]
    mov edx, 8
    file_call 11
    file_ok
    cmp rax, 8
    jne file_fail
    mov rax, qword ptr [rip + file_seed]
    cmp qword ptr [rip + file_output], rax
    jne file_fail
    mov rdi, r12
    xor esi, esi
    xor edx, edx
    file_call 13
    file_ok
    mov rdi, r12
    lea rsi, [rip + file_payload]
    mov edx, 9
    file_call 12
    file_ok
    cmp rax, 9
    jne file_fail
    // Invalid destinations/sources must not consume offset 9 or touch storage.
    mov rdi, r12
    lea rsi, [rip + _start]
    mov edx, 1
    file_call 11
    file_fault
    mov rdi, r12
    mov rsi, r15
    mov edx, 1
    file_call 12
    file_fault
    mov rdi, r12
    mov rsi, [rip + file_stack_top]
    dec rsi
    mov edx, 2
    file_call 11
    file_fault
    mov rdi, r12
    mov rsi, -1
    mov edx, 2
    file_call 12
    file_fault
    mov rdi, r12
    lea rsi, [rip + file_output]
    mov edx, 4097
    file_call 11
    cmp edx, 1
    jne file_fail
    mov rdi, r12
    xor esi, esi
    mov edx, 1
    file_call 13
    file_ok
    cmp rax, 9
    jne file_fail
    // Invalid mode is rejected before even inspecting the bogus path pointer.
    mov rdi, -1
    mov esi, 15
    mov edx, 255
    file_call 10
    cmp edx, 1
    jne file_fail
    lea rdi, [rip + file_path]
    mov esi, 15
    mov edx, 3
    file_call 10
    file_ok
    mov r14, rax
    mov rdi, r14
    xor esi, esi
    xor edx, edx
    file_call 13
    file_ok
    mov rdi, r14
    lea rsi, [rip + file_suffix]
    mov edx, 1
    file_call 12
    file_ok
    mov rdi, r14
    file_call 14
    file_ok
    mov rdi, r14
    file_call 14
    cmp edx, 3
    jne file_fail
    lea rdi, [rip + file_path]
    mov esi, 15
    lea rdx, [rip + moved_path]
    mov r10d, 15
    file_call 17
    file_ok
    lea rdi, [rip + moved_path]
    mov esi, 15
    file_call 16
    file_ok
    cmp byte ptr [rip + file_abort_after_unlink], 1
    je file_fail
    cmp ebp, 1000
    jne 8f
    cmp byte ptr [rip + file_abort_after_unlink], 3
    je 9f
    cmp byte ptr [rip + file_abort_after_unlink], 4
    je 10f
    cmp byte ptr [rip + file_abort_after_unlink], 2
    jne 8f
    // Task 1 faults with its unlinked inode still open; task 2 must survive.
    mov al, [r15]
9:
    ud2
10:
    xor edx, edx
    mov eax, 1
    xor ecx, ecx
    div ecx
    ud2
8:
    mov rdi, r12
    lea rsi, [rip + file_stat]
    mov edx, 32
    file_call 18
    file_ok
    cmp word ptr [rip + file_stat + 10], 0
    jne file_fail
    cmp qword ptr [rip + file_stat + 16], 10
    jne file_fail
    mov rdi, r12
    mov esi, 5
    file_call 15
    file_ok
    mov rdi, r12
    mov rsi, -2
    mov edx, 2
    file_call 13
    file_ok
    cmp rax, 3
    jne file_fail
    mov rdi, r12
    lea rsi, [rip + file_output]
    mov edx, 2
    file_call 11
    file_ok
    cmp word ptr [rip + file_output], 0x7473 // "st"
    jne file_fail
    mov rdi, r12
    file_call 19
    file_ok
    // Create an owned private directory and exclusively create a new file.
    lea rdi, [rip + create_dir]
    mov esi, 10
    mov edx, 0x1c0 // 0700
    xor r10d, r10d
    file_call 21
    file_ok
    lea rdi, [rip + create_path]
    mov esi, 14
    mov edx, 0x180 // 0600
    xor r10d, r10d
    file_call 20
    file_ok
    lea rdi, [rip + create_path]
    mov esi, 14
    mov edx, 2
    file_call 10
    file_ok
    mov rbx, rax
    mov rdi, rbx
    lea rsi, [rip + file_payload]
    mov edx, 9
    file_call 12
    file_ok
    mov rdi, rbx
    file_call 14
    file_ok
    lea rdi, [rip + create_path]
    mov esi, 14
    mov edx, 0x180
    xor r10d, r10d
    file_call 20
    cmp edx, 3 // Existing files must remain untouched.
    jne file_fail
    lea rdi, [rip + create_path]
    mov esi, 14
    lea rdx, [rip + file_stat]
    mov r10d, 32
    file_call 25
    file_ok
    cmp qword ptr [rip + file_stat + 16], 9
    jne file_fail
    cmp dword ptr [rip + file_stat], ebp
    jne file_fail
    // Fetch one directory record, invalidate its cursor, then restart in full.
    mov qword ptr [rip + directory_output], 0
    mov qword ptr [rip + directory_output + 8], 0
    lea rdi, [rip + create_dir]
    mov esi, 10
    lea rdx, [rip + directory_output]
    mov r10d, 296
    file_call 22
    file_ok
    cmp dword ptr [rip + directory_output + 20], 1
    jne file_fail
    lea rdi, [rip + extra_path]
    mov esi, 15
    mov edx, 0x180
    xor r10d, r10d
    file_call 20
    file_ok
    lea rdi, [rip + create_dir]
    mov esi, 10
    lea rdx, [rip + directory_output]
    mov r10d, 296
    file_call 22
    cmp edx, 5
    jne file_fail
    mov qword ptr [rip + directory_output], 0
    mov qword ptr [rip + directory_output + 8], 0
    lea rdi, [rip + create_dir]
    mov esi, 10
    lea rdx, [rip + directory_output]
    mov r10d, 4096
    file_call 22
    file_ok
    cmp dword ptr [rip + directory_output + 20], 4
    jne file_fail
    cmp dword ptr [rip + directory_output + 24], 1
    jne file_fail
    lea rdi, [rip + create_path]
    mov esi, 14
    mov edx, 0x1a0 // 0640
    xor r10d, r10d
    file_call 23
    file_ok
    lea rdi, [rip + create_path]
    mov esi, 14
    mov edx, ebp
    mov r10d, ebp
    file_call 24
    file_ok
    lea rdi, [rip + create_path]
    mov esi, 14
    xor edx, edx
    xor r10d, r10d
    file_call 24
    cmp edx, 3 // A user cannot transfer its inode to root.
    jne file_fail
    file_call 26
    cmp edx, 3 // Maintenance requires a privileged identity.
    jne file_fail
    // The root-owned account store is present but private.
    mov qword ptr [rip + directory_output], 0
    mov qword ptr [rip + directory_output + 8], 0
    lea rdi, [rip + accounts_path]
    mov esi, 15
    lea rdx, [rip + directory_output]
    mov r10d, 4096
    file_call 22
    cmp edx, 3
    jne file_fail
    lea rdi, [rip + create_path]
    mov esi, 14
    file_call 16
    file_ok
    lea rdi, [rip + extra_path]
    mov esi, 15
    file_call 16
    file_ok
    lea rdi, [rip + create_dir]
    mov esi, 10
    file_call 16
    file_ok
    // Leave R12 open: scheduler task-exit cleanup must reclaim this orphan.
    xor eax, eax
    jmp file_done
file_fail:
    mov eax, 1
file_done:
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret

.data
file_path: .ascii "calls/user1.dat"
moved_path: .ascii "calls/move1.dat"
other_path: .ascii "calls/user2.dat"
file_abort_magic: .ascii "SYSVOID FILE ABORT AFTER UNLINK"
file_abort_after_unlink: .byte 0
file_seed: .ascii "seeddata"
file_payload: .ascii "guestfile"
file_suffix: .ascii "!"
create_dir: .ascii "calls/dir1"
create_path: .ascii "calls/dir1/new"
extra_path: .ascii "calls/dir1/more"
accounts_path: .ascii "system/accounts"
.bss
.p2align 3
file_stack_top: .zero 8
file_stat: .zero 32
file_output: .zero 64

.bss
.p2align 12
directory_output: .zero 4096
