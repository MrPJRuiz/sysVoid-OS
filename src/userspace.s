.text

.globl sysvoid_enter_user
sysvoid_enter_user:
    // Preserve the caller's nonvolatile state across the ring-3 run.
    push rbx
    push rbp
    push rdi
    push rsi
    push r12
    push r13
    push r14
    push r15
    sub rsp, 520
    fxsave64 [rsp]
    mov [rip + sysvoid_kernel_rsp], rsp

    fninit
    ldmxcsr [rip + sysvoid_user_mxcsr]
    .irp register, xmm0,xmm1,xmm2,xmm3,xmm4,xmm5,xmm6,xmm7,xmm8,xmm9,xmm10,xmm11,xmm12,xmm13,xmm14,xmm15
        pxor \register, \register
    .endr

    // The ring-3 program starts with interrupts masked and IOPL zero.
    push {user_data}
    push rdx
    push 2
    push {user_code}
    push rcx
    mov rsi, r8
    mov rdi, r9
    xor eax, eax
    xor ebx, ebx
    xor ecx, ecx
    xor edx, edx
    xor ebp, ebp
    xor r8d, r8d
    xor r9d, r9d
    xor r10d, r10d
    xor r11d, r11d
    xor r12d, r12d
    xor r13d, r13d
    xor r14d, r14d
    xor r15d, r15d
    iretq

.globl sysvoid_syscall_entry
sysvoid_syscall_entry:
    cld
    push rbp
    mov rbp, rsp
    push rbx
    mov rbx, rax
    mov rcx, rax
    mov rdx, rdi
    mov r8, [rbp + 16]
    sub rsp, 40
    call sysvoid_syscall
    cmp rbx, 1
    je sysvoid_leave_user
    mov rbx, [rbp - 8]
    mov rsp, rbp
    pop rbp
    iretq

sysvoid_leave_user:
    mov dx, {kernel_data}
    mov ss, dx
    mov ds, dx
    mov es, dx
    mov rsp, [rip + sysvoid_kernel_rsp]
    fxrstor64 [rsp]
    add rsp, 520
    pop r15
    pop r14
    pop r13
    pop r12
    pop rsi
    pop rdi
    pop rbp
    pop rbx
    ret

.data
.p2align 3
sysvoid_kernel_rsp:
    .quad 0

.section .rdata,"dr"
.p2align 2
sysvoid_user_mxcsr:
    .long 0x1f80
