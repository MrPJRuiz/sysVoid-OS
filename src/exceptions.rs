use core::arch::{asm, global_asm};
use core::ptr::{addr_of, addr_of_mut};

const EXCEPTION_COUNT: usize = 32;

global_asm!(include_str!("exceptions.s"), recovery_enabled = const cfg!(all(feature = "pe-fault-recovery-self-test", not(feature = "exception-self-test"))) as u8);

unsafe extern "C" {
    static sysvoid_exception_stubs: [unsafe extern "efiapi" fn(); EXCEPTION_COUNT];
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Gate {
    offset_low: u16,
    selector: u16,
    ist: u8,
    flags: u8,
    offset_middle: u16,
    offset_high: u32,
    reserved: u32,
}

impl Gate {
    const MISSING: Self = Self {
        offset_low: 0,
        selector: 0,
        ist: 0,
        flags: 0,
        offset_middle: 0,
        offset_high: 0,
        reserved: 0,
    };

    fn interrupt(handler: usize, selector: u16) -> Self {
        Self {
            offset_low: handler as u16,
            selector,
            ist: 0,
            flags: 0x8e, // Present, ring 0, 64-bit interrupt gate.
            offset_middle: (handler >> 16) as u16,
            offset_high: (handler >> 32) as u32,
            reserved: 0,
        }
    }
}

#[repr(C, packed)]
struct IdtPointer {
    limit: u16,
    base: *const Gate,
}

#[repr(C, align(16))]
struct Idt([Gate; 256]);

static mut IDT: Idt = Idt([Gate::MISSING; 256]);

pub fn install() {
    install_with_timer(crate::timer::sysvoid_timer_interrupt);
}

pub fn install_with_timer(timer_handler: unsafe extern "C" fn()) {
    let selector: u16;
    // The bootstrap uses the current UEFI code segment and stack.
    unsafe {
        asm!("mov {selector:x}, cs", selector = out(reg) selector, options(nomem, nostack, preserves_flags))
    };
    let base = addr_of_mut!(IDT).cast::<Gate>();
    for (index, handler) in unsafe { sysvoid_exception_stubs }.into_iter().enumerate() {
        unsafe {
            base.add(index)
                .write(Gate::interrupt(handler as usize, selector))
        };
    }
    unsafe {
        base.add(crate::timer::VECTOR).write(Gate::interrupt(
            timer_handler as *const () as usize,
            selector,
        ));
        base.add(crate::timer::SPURIOUS).write(Gate::interrupt(
            crate::timer::sysvoid_spurious_interrupt as *const () as usize,
            selector,
        ));
    }
    #[cfg(not(feature = "exception-self-test"))]
    unsafe {
        let mut syscall = Gate::interrupt(
            crate::userspace::sysvoid_syscall_entry as *const () as usize,
            selector,
        );
        syscall.flags |= 3 << 5;
        base.add(crate::userspace::SYSCALL_VECTOR).write(syscall);
    }
    let descriptor = IdtPointer {
        limit: (size_of::<Idt>() - 1) as u16,
        base,
    };
    unsafe {
        asm!("lidt [{pointer}]", pointer = in(reg) addr_of!(descriptor), options(nostack, preserves_flags))
    };
}

#[unsafe(no_mangle)]
extern "efiapi" fn sysvoid_exception(vector: u64, error: u64, instruction: u64) -> ! {
    use crate::serial::{write, write_hex};

    write(b"sysVoid: CPU exception vector=");
    write_hex(vector);
    write(b" error=");
    write_hex(error);
    write(b" rip=");
    write_hex(instruction);
    if vector == 14 {
        let fault_address: u64;
        unsafe {
            asm!("mov {}, cr2", out(reg) fault_address, options(nomem, nostack, preserves_flags))
        };
        write(b" cr2=");
        write_hex(fault_address);
    }
    write(b"\r\n");
    crate::halt()
}
