// Ring-3 session diagnostics. No hard-coded account IDs or filesystem root rights.
.text
.globl _start
_start:
    mov r15,rdi
    mov eax,27
    lea rdi,[rip+identity]
    mov esi,16
    xor edx,edx
    xor r10d,r10d
    int 0x80
    test rdx,rdx
    jnz failed
    cmp eax,16
    jne failed
    cmp dword ptr [rip+identity+12],1
    jne failed
    mov r14d,[rip+identity]
    cmp r14d,1000
    jb failed
    cmp r14d,[rip+identity+4]
    jne failed
    cmp word ptr [rip+identity+8],0x3f
    jne failed
    // Convert the authenticated UID to a bounded numeric home path.
    mov eax,r14d
    xor ecx,ecx
    mov r8d,10
    lea rbx,[rip+digits]
1:
    xor edx,edx
    div r8d
    add dl,48
    mov [rbx+rcx],dl
    inc ecx
    test eax,eax
    jnz 1b
    lea rdi,[rip+path+5]
2:
    dec ecx
    mov al,[rbx+rcx]
    stosb
    test ecx,ecx
    jnz 2b
    lea rsi,[rip+suffix]
    mov ecx,9
    rep movsb
    mov al,49
    cmp r15d,41
    je 3f
    inc al
3:
    stosb
    mov dword ptr [rdi],0x706d742e
    add rdi,4
    lea rbx,[rip+path]
    sub rdi,rbx
    mov r12,rdi
    mov eax,20
    lea rdi,[rip+path]
    mov rsi,r12
    mov edx,0x180
    xor r10d,r10d
    int 0x80
    test rdx,rdx
    jnz failed
    mov eax,10
    lea rdi,[rip+path]
    mov rsi,r12
    mov edx,2
    int 0x80
    test rdx,rdx
    jnz failed
    mov r13,rax
    // Verify ownership and permissions from the opened inode.
    mov eax,18
    mov rdi,r13
    lea rsi,[rip+metadata]
    mov edx,32
    int 0x80
    test rdx,rdx
    jnz failed
    cmp r14d,[rip+metadata]
    jne failed
    cmp word ptr [rip+metadata+8],0x180
    jne failed
    mov [rip+payload],r14d
    mov [rip+payload+4],r15d
    mov eax,12
    mov rdi,r13
    lea rsi,[rip+payload]
    mov edx,24
    int 0x80
    test rdx,rdx
    jnz failed
    cmp eax,24
    jne failed
    mov eax,13
    mov rdi,r13
    xor esi,esi
    xor edx,edx
    int 0x80
    test rdx,rdx
    jnz failed
    mov eax,11
    mov rdi,r13
    lea rsi,[rip+readback]
    mov edx,24
    int 0x80
    test rdx,rdx
    jnz failed
    cmp eax,24
    jne failed
    lea rsi,[rip+payload]
    lea rdi,[rip+readback]
    mov ecx,24
    repe cmpsb
    jne failed
    // The account database must be inaccessible even to an administrator's app.
    mov eax,10
    lea rdi,[rip+protected]
    mov esi,24
    xor edx,edx
    int 0x80
    cmp edx,3
    jne failed
    mov eax,16
    lea rdi,[rip+path]
    mov rsi,r12
    int 0x80
    test rdx,rdx
    jnz failed
    cmp byte ptr [rip+abort_flag],1
    je failed
    cmp byte ptr [rip+abort_flag],2
    jne 4f
    cmp r15d,41
    jne 4f
    // Original crash fixture: write to the RX entry page with an unlinked file open.
    mov byte ptr [rip+_start],0x90
    ud2
4:
    mov eax,14
    mov rdi,r13
    int 0x80
    test rdx,rdx
    jnz failed
    mov eax,3
    int 0x80
    test rax,rax
    jnz failed
    lea rdi,[r15+1]
    mov eax,1
    int 0x80
    ud2
failed:
    mov edi,1
    mov eax,1
    int 0x80
    ud2
.section .rodata
suffix: .ascii "/session-"
protected: .ascii "system/accounts/users.db"
abort_marker: .ascii "SYSVOID DESKTOP ABORT V1"
abort_flag: .byte 0
.data
path: .ascii "home/"
      .zero 59
payload: .zero 8
         .ascii "sysVoid session!\n"
.bss
identity: .zero 16
metadata: .zero 32
readback: .zero 24
digits: .zero 10
