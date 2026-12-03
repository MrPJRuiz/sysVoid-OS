use core::arch::{asm, x86_64::__cpuid};
use core::ptr::without_provenance;

use crate::memory::{FrameAllocator, PAGE_SIZE};

const PRESENT: u64 = 1;
const WRITABLE: u64 = 1 << 1;
const USER: u64 = 1 << 2;
const NX: u64 = 1 << 63;
const ADDRESS: u64 = 0x000f_ffff_ffff_f000;
const ENTRIES: usize = PAGE_SIZE / size_of::<u64>();
const LA57: u64 = 1 << 12;
const PGE: u64 = 1 << 7;

pub struct UserPages {
    root: u64,
    previous_root: u64,
    pub code: u64,
    pub stack_top: u64,
    pub supervisor_alias: u64,
}

impl UserPages {
    pub fn build(frames: &mut FrameAllocator, program: &[u8]) -> Option<Self> {
        let (old_root, cr4): (u64, u64);
        unsafe {
            asm!(
                "mov {root}, cr3", "mov {control}, cr4",
                root = out(reg) old_root, control = out(reg) cr4,
                options(nomem, nostack, preserves_flags),
            );
        }
        if cr4 & LA57 != 0
            || program.len() > PAGE_SIZE
            || __cpuid(0x8000_0000).eax < 0x8000_0001
            || __cpuid(0x8000_0001).edx & (1 << 20) == 0
        {
            return None;
        }

        let mut root = frames.allocate()?;
        let mut pdpt = frames.allocate()?;
        let mut directory = frames.allocate()?;
        let mut table = frames.allocate()?;
        let mut code = frames.allocate()?;
        let mut stack = frames.allocate()?;

        let inherited = without_provenance::<u64>((old_root & ADDRESS) as usize);
        let slot = (1..256).rev().find(|&slot| {
            let entry = unsafe { inherited.wrapping_add(slot).read_volatile() };
            entry & PRESENT == 0
        })?;
        for index in 0..ENTRIES {
            let entry = unsafe { inherited.wrapping_add(index).read_volatile() };
            root.write_word(index, entry & !USER);
        }

        pdpt.clear();
        directory.clear();
        table.clear();
        code.clear();
        stack.clear();
        code.copy_bytes(program);
        let branch_flags = PRESENT | WRITABLE | USER;
        root.write_word(slot, pdpt.address() | branch_flags);
        pdpt.write_word(0, directory.address() | branch_flags);
        directory.write_word(0, table.address() | branch_flags);

        // Leave page 1 unmapped as a guard below the user stack.
        table.write_word(0, code.address() | PRESENT | USER);
        table.write_word(2, stack.address() | PRESENT | WRITABLE | USER | NX);
        let virtual_base = (slot as u64) << 39;
        Some(Self {
            root: root.address(),
            previous_root: old_root,
            code: virtual_base,
            stack_top: virtual_base + 3 * PAGE_SIZE as u64,
            supervisor_alias: code.address(),
        })
    }

    pub fn activate(&self) {
        // Enable NX before loading any entries that use the NX bit.
        let low: u32;
        let high: u32;
        unsafe {
            asm!("rdmsr", in("ecx") 0xc000_0080_u32, out("eax") low, out("edx") high, options(nostack));
            asm!("wrmsr", in("ecx") 0xc000_0080_u32, in("eax") low | (1 << 11), in("edx") high, options(nostack));
        }
        switch_root(self.root);
    }

    pub fn restore_boot_root(&self) {
        switch_root(self.previous_root);
    }
}

fn switch_root(root: u64) {
    let cr4: u64;
    unsafe {
        asm!("mov {}, cr4", out(reg) cr4, options(nostack));
        // Drop global TLB entries before changing top-level permissions.
        asm!(
            "mov cr4, {without_global}",
            "mov cr3, {root}",
            "mov cr4, {original}",
            without_global = in(reg) cr4 & !PGE,
            root = in(reg) root,
            original = in(reg) cr4,
            options(nostack),
        );
    }
}
