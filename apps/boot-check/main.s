.text
.globl _start
_start:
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
