//! Original sysVoid implementation of a small documented Win64 API subset.
//! This is not Microsoft's DLL and does not implement Windows kernel syscalls.
#![no_std]
use core::arch::global_asm;
global_asm!(r#"
.text
.globl sysvoid_get_current_process_id
sysvoid_get_current_process_id:
    mov eax, 4
    int 0x80
    ret

.globl sysvoid_get_current_process
sysvoid_get_current_process:
    mov rax, -1
    ret

.globl sysvoid_exit_process
sysvoid_exit_process:
    mov edi, ecx
    mov eax, 1
    int 0x80
    ud2

// Win64 argument registers are passed unchanged to the native dispatcher.
// All three calls return in RAX; nonvolatile registers are preserved.
.globl sysvoid_virtual_alloc
sysvoid_virtual_alloc:
    mov eax, 5
    int 0x80
    ret
.globl sysvoid_virtual_free
sysvoid_virtual_free:
    mov eax, 6
    int 0x80
    ret
.globl sysvoid_virtual_protect
sysvoid_virtual_protect:
    mov eax, 7
    int 0x80
    ret

.globl sysvoid_get_last_error
sysvoid_get_last_error:
    mov eax, 8
    int 0x80
    ret
.globl sysvoid_set_last_error
sysvoid_set_last_error:
    mov eax, 9
    int 0x80
    ret

// Preserve Win64 argument registers. The native service checks stack arguments.
.globl sysvoid_create_file_w
sysvoid_create_file_w:
    lea r10, [rsp + 40]
    mov eax, 28
    int 0x80
    ret
.globl sysvoid_read_file
sysvoid_read_file:
    mov r10, [rsp + 40]
    mov eax, 29
    int 0x80
    ret
.globl sysvoid_close_handle
sysvoid_close_handle:
    mov eax, 30
    int 0x80
    ret

.globl sysvoid_write_file
sysvoid_write_file:
    mov r10, [rsp + 40]
    mov eax, 31
    int 0x80
    ret
.globl sysvoid_create_directory_w
sysvoid_create_directory_w:
    mov eax, 32
    int 0x80
    ret

.globl sysvoid_set_file_pointer_ex
sysvoid_set_file_pointer_ex:
    mov eax, 33
    int 0x80
    ret
.globl sysvoid_flush_file_buffers
sysvoid_flush_file_buffers:
    mov eax, 34
    int 0x80
    ret

.globl sysvoid_delete_file_w
sysvoid_delete_file_w:
    mov eax, 35
    int 0x80
    ret
.globl sysvoid_move_file_w
sysvoid_move_file_w:
    mov eax, 36
    int 0x80
    ret

.globl sysvoid_get_command_line_w
sysvoid_get_command_line_w:
    mov eax, 46
    int 0x80
    ret
.globl sysvoid_get_environment_variable_w
sysvoid_get_environment_variable_w:
    mov eax, 47
    int 0x80
    ret
.globl sysvoid_set_environment_variable_w
sysvoid_set_environment_variable_w:
    mov eax, 48
    int 0x80
    ret

.globl sysvoid_get_module_file_name_w
sysvoid_get_module_file_name_w:
    mov eax, 49
    int 0x80
    ret
.globl sysvoid_get_current_directory_w
sysvoid_get_current_directory_w:
    mov eax, 50
    int 0x80
    ret
.globl sysvoid_set_current_directory_w
sysvoid_set_current_directory_w:
    mov eax, 51
    int 0x80
    ret
.globl sysvoid_get_full_path_name_w
sysvoid_get_full_path_name_w:
    mov eax, 52
    int 0x80
    ret

.globl sysvoid_create_process_w
sysvoid_create_process_w:
    lea r10,[rsp+40]
    mov eax,53
    int 0x80
    ret
.globl sysvoid_get_exit_code_process
sysvoid_get_exit_code_process:
    mov eax,54
    int 0x80
    ret
.globl sysvoid_wait_for_single_object
sysvoid_wait_for_single_object:
    mov eax,55
    int 0x80
    ret
.globl sysvoid_get_exit_code_thread
sysvoid_get_exit_code_thread:
    mov eax,56
    int 0x80
    ret

.globl sysvoid_load_library_w
sysvoid_load_library_w:
    mov eax,57
    int 0x80
    ret
.globl sysvoid_free_library
sysvoid_free_library:
    mov eax,58
    int 0x80
    ret
.globl sysvoid_get_module_handle_w
sysvoid_get_module_handle_w:
    mov eax,59
    int 0x80
    ret
.globl sysvoid_get_proc_address
sysvoid_get_proc_address:
    mov eax,60
    int 0x80
    ret
"#);
