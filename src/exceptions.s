.text

// Normalize the hardware frame to [vector, error, RIP, ...].
.macro exception vector
sysvoid_exception_stub_\vector:
    .if \vector != 8 && \vector != 10 && \vector != 11 && \vector != 12 && \vector != 13 && \vector != 14 && \vector != 17 && \vector != 21 && \vector != 29 && \vector != 30
        push 0
    .endif
    push \vector
    jmp sysvoid_exception_entry
.endm

.irp vector, 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31
    exception \vector
.endr

sysvoid_exception_entry:
    cld
    mov rcx, [rsp]
    mov rdx, [rsp + 8]
    mov r8, [rsp + 16]
    .if {recovery_enabled}
        // Only synchronous application faults may return to the scheduler.
        cmp qword ptr [rsp + 24], 0x1b
        jne 2f
        // This first recovery gate covers page faults only.
        cmp rcx, 14
        jne 2f
    1:
        mov r9, cr2
        jmp sysvoid_user_fault_entry
    2:
    .endif
    // The fatal Rust handler uses the x64 EFI ABI.
    and rsp, -16
    sub rsp, 32
    call sysvoid_exception
    ud2

.section .rdata,"dr"
.p2align 3
.globl sysvoid_exception_stubs
sysvoid_exception_stubs:
.irp vector, 0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31
    .quad sysvoid_exception_stub_\vector
.endr
