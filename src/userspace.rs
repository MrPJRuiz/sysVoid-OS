use core::arch::{asm, global_asm};
use core::ptr::{addr_of, addr_of_mut};

use crate::{memory::FrameAllocator, paging::UserPages, serial};

const KERNEL_CODE: u16 = 0x08;
const KERNEL_DATA: u16 = 0x10;
const USER_CODE: u16 = 0x1b;
const USER_DATA: u16 = 0x23;
const TSS_SELECTOR: u16 = 0x28;
pub const SYSCALL_VECTOR: usize = 0x80;

#[repr(C, packed)]
struct Tss {
    reserved0: u32,
    rsp: [u64; 3],
    reserved1: u64,
    ist: [u64; 7],
    reserved2: u64,
    reserved3: u16,
    io_map_offset: u16,
}

#[repr(C, packed)]
struct GdtPointer {
    limit: u16,
    base: *const u64,
}

#[repr(C, align(16))]
struct KernelStack([u8; 16 * 1024]);

static mut RING0_STACK: KernelStack = KernelStack([0; 16 * 1024]);
static mut TSS: Tss = Tss {
    reserved0: 0,
    rsp: [0; 3],
    reserved1: 0,
    ist: [0; 7],
    reserved2: 0,
    reserved3: 0,
    io_map_offset: size_of::<Tss>() as u16,
};

static mut GDT: [u64; 7] = [
    0,
    0x00af_9a00_0000_ffff, // Kernel code, 64-bit.
    0x00cf_9200_0000_ffff, // Kernel data.
    0x00af_fa00_0000_ffff, // User code, 64-bit.
    0x00cf_f200_0000_ffff, // User data.
    0,
    0,
];

global_asm!(include_str!("../apps/boot-check/main.s"));

global_asm!(
    include_str!("userspace.s"),
    user_data = const USER_DATA,
    user_code = const USER_CODE,
    kernel_data = const KERNEL_DATA,
);

unsafe extern "efiapi" {
    fn sysvoid_enter_user(rip: u64, rsp: u64, initial_rsi: u64, initial_rdi: u64) -> u64;
    pub fn sysvoid_syscall_entry();
    static sysvoid_boot_check_start: u8;
    static sysvoid_boot_check_end: u8;
}

// mov al, [rsi]; ud2. RSI points to a supervisor-only alias of the code page.
const ISOLATION_PROBE: &[u8] = &[0x8a, 0x06, 0x0f, 0x0b];

pub fn run(frames: &mut FrameAllocator) -> ! {
    let probe = cfg!(feature = "user-isolation-self-test");
    let program = if probe {
        ISOLATION_PROBE
    } else {
        // The assembly labels delimit one contiguous, position-independent blob.
        let start = addr_of!(sysvoid_boot_check_start);
        let end = addr_of!(sysvoid_boot_check_end);
        unsafe { core::slice::from_raw_parts(start, end.addr() - start.addr()) }
    };
    install_segments();
    crate::exceptions::install();

    let mut first_code_frame = None;
    for (input, expected_status) in [(41, 42), (6, 7)] {
        let checkpoint = frames.checkpoint();
        let Some(pages) = UserPages::build(frames, program) else {
            serial::write(b"sysVoid: could not construct a four-level userspace address space\r\n");
            crate::halt();
        };
        let code_frame = pages.supervisor_alias;
        if let Some(first) = first_code_frame {
            if first != code_frame {
                serial::write(b"sysVoid: sequential launch did not reuse the reclaimed frame\r\n");
                crate::halt();
            }
        } else {
            first_code_frame = Some(code_frame);
        }
        pages.activate();
        serial::write(b"sysVoid: switched to kernel-owned page-table root\r\n");
        let alias = if probe { pages.supervisor_alias } else { 0 };
        let status = unsafe { sysvoid_enter_user(pages.code, pages.stack_top, alias, input) };
        pages.restore_boot_root();
        // The task has exited and its page table is no longer active. All
        // frames allocated since the checkpoint belonged to that task.
        unsafe { frames.rewind(checkpoint) };
        if status != expected_status {
            serial::write(b"sysVoid: unexpected ring-3 exit status\r\n");
            crate::halt();
        }
    }
    serial::write(b"sysVoid: completed two sequential ring-3 launches with reclaimed frames\r\n");
    crate::halt()
}

fn install_segments() {
    let stack_top = addr_of!(RING0_STACK).addr() + size_of::<KernelStack>();
    let tss_base = addr_of!(TSS).addr() as u64;
    let tss_limit = (size_of::<Tss>() - 1) as u64;
    let low = tss_limit
        | ((tss_base & 0x00ff_ffff) << 16)
        | (0x89 << 40)
        | (((tss_base >> 24) & 0xff) << 56);
    unsafe {
        addr_of_mut!(TSS.rsp)
            .cast::<u64>()
            .write_unaligned(stack_top as u64);
        let table = addr_of_mut!(GDT).cast::<u64>();
        table.add(5).write(low);
        table.add(6).write(tss_base >> 32);
    }
    let descriptor = GdtPointer {
        limit: (size_of::<[u64; 7]>() - 1) as u16,
        base: addr_of!(GDT).cast(),
    };
    unsafe {
        asm!(
            "lgdt [{descriptor}]",
            "push {code}",
            "lea rax, [rip + 2f]",
            "push rax",
            "retfq",
            "2:",
            "mov ax, {data}",
            "mov ss, ax",
            "mov ds, ax",
            "mov es, ax",
            "mov ax, {tss}",
            "ltr ax",
            descriptor = in(reg) addr_of!(descriptor),
            code = const KERNEL_CODE,
            data = const KERNEL_DATA,
            tss = const TSS_SELECTOR,
            out("rax") _,
        );
    }
}

#[unsafe(no_mangle)]
extern "efiapi" fn sysvoid_syscall(number: u64, argument: u64, caller_cs: u64) -> u64 {
    if caller_cs != u64::from(USER_CODE) {
        serial::write(b"sysVoid: unexpected userspace call origin\r\n");
        crate::halt();
    }
    match number {
        1 => {
            serial::write(b"sysVoid: ring-3 program exited with status=");
            serial::write_hex(argument);
            serial::write(b"\r\n");
            argument
        }
        2 => argument.wrapping_add(1),
        _ => u64::MAX,
    }
}
