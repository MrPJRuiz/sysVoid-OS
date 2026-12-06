use core::arch::{asm, x86_64::__cpuid};
use core::ptr::without_provenance;

use crate::load_layout::{APERTURE_PAGES, BASE, Layout, USER_SLOT};
use crate::memory::{FrameAllocator, PAGE_SIZE};

const PRESENT: u64 = 1;
const WRITABLE: u64 = 1 << 1;
const USER: u64 = 1 << 2;
const NX: u64 = 1 << 63;
const ADDRESS: u64 = 0x000f_ffff_ffff_f000;
const ENTRIES: usize = PAGE_SIZE / size_of::<u64>();
const LA57: u64 = 1 << 12;
const PGE: u64 = 1 << 7;

#[cfg(feature = "win32-memory-self-test")]
pub const WIN32_HEAP: u64 = BASE as u64 + 0x100000;

pub struct UserPages {
    root: u64,
    #[cfg(feature = "win32-memory-self-test")]
    leaf_table: u64,
    #[cfg(feature = "win32-memory-self-test")]
    heap_frame: u64,
    #[cfg(feature = "win32-memory-self-test")]
    heap_protect: u32,
    previous_root: u64,
    pub entry: u64,
    pub stack_top: u64,
    pub supervisor_alias: u64,
}

impl UserPages {
    fn buffer_plan(
        &self,
        address: u64,
        length: usize,
        write: bool,
    ) -> Option<crate::user_buffer::Plan> {
        crate::user_buffer::resolve(
            self.root,
            BASE as u64..(BASE + APERTURE_PAGES * PAGE_SIZE) as u64,
            address,
            length,
            write,
            |table, index| {
                // Only this task's pinned, kernel-created tables are followed.
                // The allocator keeps their identity mappings until task teardown.
                let entry = without_provenance::<u64>(table as usize);
                Some(unsafe { entry.add(index).read_volatile() })
            },
        )
    }
    /// Reject the complete range before changing the destination on a bad pointer.
    pub fn copy_from_user(&self, address: u64, out: &mut [u8]) -> bool {
        let Some(plan) = self.buffer_plan(address, out.len(), false) else {
            return false;
        };
        for span in plan.spans() {
            unsafe {
                core::ptr::copy(
                    without_provenance::<u8>(span.physical as usize),
                    out.as_mut_ptr().add(span.offset),
                    span.length,
                );
            }
        }
        true
    }
    /// Requires writable user permissions at every level of the full range.
    pub fn copy_to_user(&mut self, address: u64, bytes: &[u8]) -> bool {
        let Some(plan) = self.buffer_plan(address, bytes.len(), true) else {
            return false;
        };
        for span in plan.spans() {
            unsafe {
                core::ptr::copy(
                    bytes.as_ptr().add(span.offset),
                    core::ptr::without_provenance_mut::<u8>(span.physical as usize),
                    span.length,
                );
            }
        }
        true
    }
    pub fn build(frames: &mut FrameAllocator, program: &Layout<'_>) -> Option<Self> {
        let (old_root, cr4): (u64, u64);
        unsafe {
            asm!(
                "mov {root}, cr3", "mov {control}, cr4",
                root = out(reg) old_root, control = out(reg) cr4,
                options(nomem, nostack, preserves_flags),
            );
        }
        if cr4 & LA57 != 0
            || __cpuid(0x8000_0000).eax < 0x8000_0001
            || __cpuid(0x8000_0001).edx & (1 << 20) == 0
        {
            return None;
        }

        let mut root = frames.allocate()?;
        let mut pdpt = frames.allocate()?;
        let mut directory = frames.allocate()?;
        let mut table = frames.allocate()?;
        let mut stack = frames.allocate()?;

        let inherited = without_provenance::<u64>((old_root & ADDRESS) as usize);
        if unsafe { inherited.wrapping_add(USER_SLOT).read_volatile() } & PRESENT != 0 {
            return None;
        }
        for index in 0..ENTRIES {
            let entry = unsafe { inherited.wrapping_add(index).read_volatile() };
            root.write_word(index, entry & !USER);
        }

        pdpt.clear();
        directory.clear();
        table.clear();
        stack.clear();
        let branch_flags = PRESENT | WRITABLE | USER;
        root.write_word(USER_SLOT, pdpt.address() | branch_flags);
        pdpt.write_word(0, directory.address() | branch_flags);
        directory.write_word(0, table.address() | branch_flags);

        let mut supervisor_alias = None;
        for segment in program.segments() {
            let first_page = (segment.address - BASE) / PAGE_SIZE;
            let permissions = PRESENT
                | USER
                | if segment.writable() { WRITABLE } else { 0 }
                | if segment.executable() { 0 } else { NX };
            for index in 0..segment.page_count() {
                let mut frame = frames.allocate()?;
                frame.clear();
                let offset = index * PAGE_SIZE;
                if offset < segment.file.len() {
                    frame.copy_bytes(
                        &segment.file[offset..(offset + PAGE_SIZE).min(segment.file.len())],
                    );
                }
                table.write_word(first_page + index, frame.address() | permissions);
                let page_address = segment.address + offset;
                if (page_address..page_address + PAGE_SIZE).contains(&program.entry()) {
                    supervisor_alias = Some(frame.address());
                }
            }
        }

        // The penultimate page is an unmapped guard below the stack.
        table.write_word(
            APERTURE_PAGES - 1,
            stack.address() | PRESENT | WRITABLE | USER | NX,
        );
        Some(Self {
            root: root.address(),
            #[cfg(feature = "win32-memory-self-test")]
            leaf_table: table.address(),
            #[cfg(feature = "win32-memory-self-test")]
            heap_frame: 0,
            #[cfg(feature = "win32-memory-self-test")]
            heap_protect: 0,
            previous_root: old_root,
            entry: program.entry() as u64,
            stack_top: (BASE + APERTURE_PAGES * PAGE_SIZE) as u64,
            supervisor_alias: supervisor_alias?,
        })
    }

    // A dedicated, initially unmapped 64KiB-aligned slot backed by one private
    // frame. All updates occur on the scheduler stack with the boot CR3 active.
    // The next activate() flushes the task translations. No global heap exists.
    #[cfg(feature = "win32-memory-self-test")]
    pub fn prepare_win32_heap(&mut self, frames: &mut FrameAllocator) -> Option<()> {
        if self.heap_frame != 0 || unsafe { self.heap_entry().read_volatile() } != 0 {
            return None;
        }
        let mut frame = frames.allocate()?;
        frame.clear();
        self.heap_frame = frame.address();
        Some(())
    }

    #[cfg(feature = "win32-memory-self-test")]
    fn heap_entry(&self) -> *mut u64 {
        core::ptr::without_provenance_mut::<u64>(self.leaf_table as usize)
            .wrapping_add(((WIN32_HEAP - BASE as u64) / PAGE_SIZE as u64) as usize)
    }

    #[cfg(feature = "win32-memory-self-test")]
    fn clear_heap_frame(&self) {
        // Only the private preallocated frame is addressed, never a guest pointer.
        unsafe {
            core::ptr::write_bytes(core::ptr::without_provenance_mut::<u8>(self.heap_frame as usize), 0, PAGE_SIZE);
        }
    }

    #[cfg(feature = "win32-memory-self-test")]
    fn set_heap_protection(&mut self, protection: u32) {
        let entry = self.heap_frame | PRESENT | USER | NX
            | if protection == 4 { WRITABLE } else { 0 };
        unsafe { self.heap_entry().write_volatile(entry); }
        self.heap_protect = protection;
    }

    #[cfg(feature = "win32-memory-self-test")]
    pub fn verify_win32_heap_mapping(&self) -> bool {
        let entry = unsafe { self.heap_entry().read_volatile() };
        if self.heap_protect == 0 {
            return entry == 0;
        }
        // Hardware may set accessed and dirty bits after guest use.
        let expected = self.heap_frame | PRESENT | USER | NX
            | if self.heap_protect == 4 { WRITABLE } else { 0 };
        (entry & !((1 << 5) | (1 << 6))) == expected
            && self.buffer_plan(WIN32_HEAP, 1, false).is_some()
            && self.buffer_plan(WIN32_HEAP, 1, true).is_some() == (self.heap_protect == 4)
    }

    #[cfg(feature = "win32-memory-self-test")]
    pub fn win32_allocate(&mut self, address: u64, size: u64, flags: u64, protect: u64) -> u64 {
        if self.heap_frame == 0 || self.heap_protect != 0 || address != 0
            || !(1..=PAGE_SIZE as u64).contains(&size) || flags != 0x3000
            || !matches!(protect, 2 | 4) {
            return 0;
        }
        self.clear_heap_frame();
        self.set_heap_protection(protect as u32);
        WIN32_HEAP
    }

    #[cfg(feature = "win32-memory-self-test")]
    pub fn win32_release(&mut self, address: u64, size: u64, flags: u64) -> u64 {
        if self.heap_frame == 0 || self.heap_protect == 0 || address != WIN32_HEAP
            || size != 0 || flags != 0x8000 {
            return 0;
        }
        unsafe { self.heap_entry().write_volatile(0); }
        self.heap_protect = 0;
        self.clear_heap_frame();
        1
    }

    #[cfg(feature = "win32-memory-self-test")]
    pub fn win32_protect(&mut self, address: u64, size: u64, protect: u64, old: u64) -> u64 {
        if self.heap_frame == 0 || self.heap_protect == 0 || address != WIN32_HEAP
            || !(1..=PAGE_SIZE as u64).contains(&size) || !matches!(protect, 2 | 4) {
            return 0;
        }
        // Preflight and write the old protection using checked guest translation.
        // On pointer failure, neither the page protection nor the output changes.
        if !self.copy_to_user(old, &self.heap_protect.to_le_bytes()) {
            return 0;
        }
        self.set_heap_protection(protect as u32);
        1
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

    pub fn root_address(&self) -> u64 {
        self.root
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

impl crate::file_calls::UserMemory for UserPages {
    fn validate(&self, address: u64, length: usize, write: bool) -> bool {
        self.buffer_plan(address, length, write).is_some()
    }
    fn copy_in(&self, address: u64, out: &mut [u8]) -> bool {
        self.copy_from_user(address, out)
    }
    fn copy_out(&mut self, address: u64, bytes: &[u8]) -> bool {
        self.copy_to_user(address, bytes)
    }
}
