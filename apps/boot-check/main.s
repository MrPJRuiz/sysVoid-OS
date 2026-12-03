.text
.globl _start
_start:
    // The isolation test supplies a supervisor-only alias in RSI.
    test rsi, rsi
    jz 1f
    mov al, [rsi]
    ud2
1:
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
    mov rdi, rax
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
