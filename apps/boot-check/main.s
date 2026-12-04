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
    cmp byte ptr [rip + file_abort_after_unlink], 0
    jne file_fail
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
.bss
.p2align 3
file_stack_top: .zero 8
file_stat: .zero 32
file_output: .zero 64
