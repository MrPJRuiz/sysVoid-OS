// Position-independent userspace bootstrap program.
.section .rdata,"dr"
.globl sysvoid_boot_check_start
.globl sysvoid_boot_check_end
sysvoid_boot_check_start:
    push rdi
    pop rdi
    lea rbx, [rdi + 1]
    mov eax, 2
    int 0x80
    cmp rax, rbx
    jne 1f
    mov rdi, rax
    jmp 2f
1:
    mov edi, 1
2:
    mov eax, 1
    int 0x80
    ud2
sysvoid_boot_check_end:
