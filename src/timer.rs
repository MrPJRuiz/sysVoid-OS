use core::arch::{asm, global_asm, x86_64::__cpuid};
use core::hint::spin_loop;
use core::ptr::without_provenance_mut;
use core::sync::atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed};

pub const VECTOR: usize = 0x40;
pub const SPURIOUS: usize = 0xff;
const APIC_BASE: u32 = 0x1b;
const APIC_ENABLE: u64 = 1 << 11;
const X2APIC_ENABLE: u64 = 1 << 10;
const APIC_MASKED: u32 = 1 << 16;
const LVT_TIMER: usize = 0x320;
const TIMER_INITIAL_COUNT: usize = 0x380;

#[unsafe(no_mangle)]
static sysvoid_timer_ticks: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
static sysvoid_apic_mmio: AtomicUsize = AtomicUsize::new(0);

global_asm!(
    ".text",
    ".globl sysvoid_timer_interrupt",
    "sysvoid_timer_interrupt:",
    "    push rax",
    "    push rcx",
    "    push rdx",
    "    lock inc dword ptr [rip + sysvoid_timer_ticks]",
    "    mov rax, [rip + sysvoid_apic_mmio]",
    "    test rax, rax",
    "    jz 2f",
    "    mov dword ptr [rax + 0xb0], 0",
    "    jmp 3f",
    "2:",
    "    mov ecx, 0x80b",
    "    xor eax, eax",
    "    xor edx, edx",
    "    wrmsr",
    "3:",
    "    pop rdx",
    "    pop rcx",
    "    pop rax",
    "    iretq",
    ".globl sysvoid_spurious_interrupt",
    "sysvoid_spurious_interrupt:",
    "    iretq",
);

unsafe extern "C" {
    pub fn sysvoid_timer_interrupt();
    pub fn sysvoid_spurious_interrupt();
}

enum LocalApic {
    XApic(usize),
    X2Apic,
}

impl LocalApic {
    fn enabled() -> Option<Self> {
        if __cpuid(1).edx & (1 << 9) == 0 {
            return None;
        }
        let base = read_msr(APIC_BASE);
        match (base & APIC_ENABLE != 0, base & X2APIC_ENABLE != 0) {
            (true, true) => Some(Self::X2Apic),
            (true, false) => Some(Self::XApic((base & 0x000f_ffff_ffff_f000) as usize)),
            _ => None,
        }
    }

    fn read(&self, offset: usize) -> u32 {
        match *self {
            Self::XApic(base) => unsafe {
                without_provenance_mut::<u32>(base + offset).read_volatile()
            },
            Self::X2Apic => read_msr(0x800 + (offset >> 4) as u32) as u32,
        }
    }

    fn write(&self, offset: usize, value: u32) {
        match *self {
            Self::XApic(base) => unsafe {
                without_provenance_mut::<u32>(base + offset).write_volatile(value)
            },
            Self::X2Apic => write_msr(0x800 + (offset >> 4) as u32, value),
        }
    }
}

pub fn verify_interrupts() -> bool {
    let Some(apic) = LocalApic::enabled() else {
        return false;
    };
    let base = match apic {
        LocalApic::XApic(base) => base,
        LocalApic::X2Apic => 0,
    };
    sysvoid_apic_mmio.store(base, Relaxed);
    sysvoid_timer_ticks.store(0, Relaxed);

    // Mask firmware LVT entries other than the timer during the bootstrap probe.
    let max_lvt = (apic.read(0x30) >> 16) & 0xff;
    for offset in [0x350, 0x360, 0x370, 0x340, 0x330, 0x2f0]
        .into_iter()
        .take(max_lvt as usize)
    {
        apic.write(offset, APIC_MASKED);
    }
    apic.write(0x80, 0);
    apic.write(0xf0, SPURIOUS as u32 | 1 << 8);
    apic.write(LVT_TIMER, APIC_MASKED | VECTOR as u32);
    apic.write(0x3e0, 0b0011); // Divide by 16.
    apic.write(LVT_TIMER, VECTOR as u32 | 1 << 17); // Periodic mode.
    apic.write(TIMER_INITIAL_COUNT, 100_000);

    // The loop is bounded even if firmware leaves the timer unavailable.
    unsafe { asm!("sti", options(nostack)) };
    for _ in 0..2_000_000 {
        if sysvoid_timer_ticks.load(Relaxed) >= 3 {
            break;
        }
        spin_loop();
    }
    unsafe { asm!("cli", options(nostack)) };
    apic.write(LVT_TIMER, APIC_MASKED | VECTOR as u32);
    apic.write(TIMER_INITIAL_COUNT, 0);
    sysvoid_timer_ticks.load(Relaxed) >= 3
}

#[cfg(not(feature = "exception-self-test"))]
pub struct SliceTimer(LocalApic);

#[cfg(not(feature = "exception-self-test"))]
impl SliceTimer {
    pub fn after_probe(verified: bool) -> Option<Self> {
        if verified {
            LocalApic::enabled().map(Self)
        } else {
            None
        }
    }

    pub fn arm(&self) {
        self.0.write(LVT_TIMER, VECTOR as u32); // One-shot.
        self.0.write(TIMER_INITIAL_COUNT, 2_000_000);
    }

    pub fn disarm(&self) {
        self.0.write(LVT_TIMER, APIC_MASKED | VECTOR as u32);
        self.0.write(TIMER_INITIAL_COUNT, 0);
    }
}

#[cfg(not(feature = "exception-self-test"))]
pub fn acknowledge_slice() {
    let base = sysvoid_apic_mmio.load(Relaxed);
    let apic = if base == 0 {
        LocalApic::X2Apic
    } else {
        LocalApic::XApic(base)
    };
    apic.write(0xb0, 0);
}

fn read_msr(index: u32) -> u64 {
    let low: u32;
    let high: u32;
    unsafe { asm!("rdmsr", in("ecx") index, out("eax") low, out("edx") high, options(nostack)) };
    u64::from(low) | (u64::from(high) << 32)
}

fn write_msr(index: u32, value: u32) {
    unsafe { asm!("wrmsr", in("ecx") index, in("eax") value, in("edx") 0_u32, options(nostack)) };
}
