.text

.globl sysvoid_enter_user
sysvoid_enter_user:
    // Preserve the kernel ABI's nonvolatile state while the task is active.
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
    mov [rip + sysvoid_running_context], rcx
    .if {env_enabled}
        mov ax, gs
        mov [rip + sysvoid_saved_kernel_gs_selector], ax
        mov ecx, 0xc0000101
        rdmsr
        mov [rip + sysvoid_saved_kernel_gs], eax
        mov [rip + sysvoid_saved_kernel_gs + 4], edx
    .endif

sysvoid_resume_user:
    mov rsi, [rip + sysvoid_running_context]
    .if {env_enabled}
        xor eax, eax
        mov gs, ax
        mov rax, [rsi + {gs_offset}]
        mov rdx, rax
        shr rdx, 32
        mov ecx, 0xc0000101
        wrmsr
    .endif
    fxrstor64 [rsi]
    add rsi, {register_offset}
    sub rsp, {frame_bytes}
    mov rdi, rsp
    mov ecx, {frame_qwords}
    cld
    rep movsq
    pop r15
    pop r14
    pop r13
    pop r12
    pop r11
    pop r10
    pop r9
    pop r8
    pop rdi
    pop rsi
    pop rbp
    pop rbx
    pop rdx
    pop rcx
    pop rax
    iretq

.macro restore_kernel_gs
    .if {env_enabled}
        mov ax, [rip + sysvoid_saved_kernel_gs_selector]
        mov gs, ax
        mov eax, [rip + sysvoid_saved_kernel_gs]
        mov edx, [rip + sysvoid_saved_kernel_gs + 4]
        mov ecx, 0xc0000101
        wrmsr
    .endif
.endm

.macro user_event source
    // The CPU pushed RIP, CS, RFLAGS, RSP and SS on the ring-0 stack.
    push rax
    push rcx
    push rdx
    push rbx
    push rbp
    push rsi
    push rdi
    push r8
    push r9
    push r10
    push r11
    push r12
    push r13
    push r14
    push r15
    mov rsi, rsp
    mov rdi, [rip + sysvoid_running_context]
    fxsave64 [rdi]
    add rdi, {register_offset}
    mov ecx, {frame_qwords}
    cld
    rep movsq
    restore_kernel_gs
    mov rcx, [rip + sysvoid_running_context]
    sub rsp, 32
    mov edx, \source
    call sysvoid_user_event
    jmp sysvoid_finish_event
.endm

.globl sysvoid_syscall_entry
sysvoid_syscall_entry:
    user_event 0

.globl sysvoid_preempt_entry
sysvoid_preempt_entry:
    user_event 1

sysvoid_finish_event:
    add rsp, 32 + {frame_bytes}
    test eax, eax
    jz sysvoid_resume_user

sysvoid_return_kernel:
    // Preserve the scheduler action while restoring kernel segment state.
    mov r11d, eax
    restore_kernel_gs
    mov eax, r11d
    // Yield and exit both return to the suspended kernel invocation.
    mov dx, {kernel_data}
    mov ss, dx
    mov ds, dx
    mov es, dx
    mov qword ptr [rip + sysvoid_running_context], 0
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
sysvoid_running_context:
    .quad 0
    .if {env_enabled}
    .p2align 3
sysvoid_saved_kernel_gs:
    .quad 0
sysvoid_saved_kernel_gs_selector:
    .word 0
    .endif

.text
.globl sysvoid_user_fault_entry
sysvoid_user_fault_entry:
    mov rax, [rip + sysvoid_running_context]
    test rax, rax
    jz 1f
    mov [rax + {fault_offset}], rcx
    mov [rax + {fault_offset} + 8], rdx
    mov [rax + {fault_offset} + 16], r8
    mov [rax + {fault_offset} + 24], r9
    mov eax, 5
    jmp sysvoid_return_kernel
1:
    and rsp, -16
    sub rsp, 32
    call sysvoid_exception
    ud2
