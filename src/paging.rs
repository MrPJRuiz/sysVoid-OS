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
#[cfg(feature = "win32-memory-self-test")]
const HEAP_SLOTS: usize = 4;
#[cfg(feature = "win32-memory-self-test")]
const HEAP_PAGES: usize = 4;
#[cfg(feature = "win32-memory-self-test")]
const HEAP_STRIDE: u64 = 65536;

#[cfg(feature="win32-d3d12-object-self-test")]
const GRAPHICS_PAGES:usize=crate::win32_d3d12_objects::GRAPHICS_MAPPING_PAGES;
#[cfg(feature="win32-d3d12-object-self-test")]
const GRAPHICS_POOL_PAGES:usize=crate::win32_d3d12_objects::GRAPHICS_POOL_PAGES;

pub struct UserPages {
    root: u64,
    #[cfg(feature = "win32-memory-self-test")]
    leaf_table: u64,
    #[cfg(feature = "win32-memory-self-test")]
    heap_frames: [[u64; HEAP_PAGES]; HEAP_SLOTS],
    #[cfg(feature = "win32-memory-self-test")]
    heap_protect: [[u32; HEAP_PAGES]; HEAP_SLOTS],
    #[cfg(feature = "win32-memory-self-test")]
    heap_count: [usize; HEAP_SLOTS],
    #[cfg(feature = "win32-dynamic-self-test")]
    dynamic_entries:[u64;crate::win32_dynamic::PAGES],
    #[cfg(feature = "win32-dynamic-self-test")]
    dynamic_mapped:bool,
    #[cfg(feature="win32-d3d12-object-self-test")]
    graphics_frames:[u64;GRAPHICS_POOL_PAGES],
    #[cfg(feature="win32-d3d12-object-self-test")]
    graphics_pool:crate::win32_d3d12_objects::GraphicsPagePool,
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
                put_page(frames,&mut directory,first_page+index,frame.address()|permissions)?;
                let page_address = segment.address + offset;
                if (page_address..page_address + PAGE_SIZE).contains(&program.entry()) {
                    supervisor_alias = Some(frame.address());
                }
            }
        }

        // The penultimate page is an unmapped guard below the stack.
        put_page(frames,&mut directory,APERTURE_PAGES-1,stack.address()|PRESENT|WRITABLE|USER|NX)?;
        Some(Self {
            root: root.address(),
            #[cfg(feature = "win32-memory-self-test")]
            leaf_table: table.address(),
            #[cfg(feature = "win32-memory-self-test")]
            heap_frames: [[0; HEAP_PAGES]; HEAP_SLOTS],
            #[cfg(feature = "win32-memory-self-test")]
            heap_protect: [[0; HEAP_PAGES]; HEAP_SLOTS],
            #[cfg(feature = "win32-memory-self-test")]
            heap_count: [0; HEAP_SLOTS],
            #[cfg(feature = "win32-dynamic-self-test")]
            dynamic_entries:[0;crate::win32_dynamic::PAGES],
            #[cfg(feature = "win32-dynamic-self-test")]
            dynamic_mapped:false,
            #[cfg(feature="win32-d3d12-object-self-test")]
            graphics_frames:[0;GRAPHICS_POOL_PAGES],
            #[cfg(feature="win32-d3d12-object-self-test")]
            graphics_pool:crate::win32_d3d12_objects::GraphicsPagePool::new(),
            previous_root: old_root,
            entry: program.entry() as u64,
            stack_top: (BASE + APERTURE_PAGES * PAGE_SIZE) as u64,
            supervisor_alias: supervisor_alias?,
        })
    }

    // Four disjoint 64KiB-aligned slots with four private frames each.
    // All changes occur with boot CR3 active; next dispatch flushes translations.
    #[cfg(feature = "win32-memory-self-test")]
    pub fn prepare_win32_heap(&mut self, frames: &mut FrameAllocator) -> Option<()> {
        if self.heap_frames.iter().flatten().any(|&f| f != 0) {
            return None;
        }
        for slot in 0..HEAP_SLOTS {
            for page in 0..HEAP_PAGES {
                if unsafe { self.heap_entry(slot, page).read_volatile() } != 0 {
                    return None;
                }
            }
        }
        for slot in 0..HEAP_SLOTS {
            for page in 0..HEAP_PAGES {
                let mut frame = frames.allocate()?;
                frame.clear();
                self.heap_frames[slot][page] = frame.address();
            }
        }
        Some(())
    }

    #[cfg(feature = "win32-memory-self-test")]
    fn heap_address(slot: usize, page: usize) -> u64 {
        WIN32_HEAP + slot as u64 * HEAP_STRIDE + page as u64 * PAGE_SIZE as u64
    }

    #[cfg(feature = "win32-memory-self-test")]
    fn heap_entry(&self, slot: usize, page: usize) -> *mut u64 {
        core::ptr::without_provenance_mut::<u64>(self.leaf_table as usize)
            .wrapping_add(((Self::heap_address(slot, page) - BASE as u64) / PAGE_SIZE as u64) as usize)
    }

    #[cfg(feature = "win32-memory-self-test")]
    fn clear_heap_frame(&self, slot: usize, page: usize) {
        unsafe {
            core::ptr::write_bytes(core::ptr::without_provenance_mut::<u8>(self.heap_frames[slot][page] as usize), 0, PAGE_SIZE);
        }
    }

    #[cfg(feature = "win32-memory-self-test")]
    fn set_heap_protection(&mut self, slot: usize, page: usize, protection: u32) {
        let entry = if protection == 0 { 0 } else {
            self.heap_frames[slot][page] | PRESENT | USER | NX
                | if protection == 4 { WRITABLE } else { 0 }
        };
        unsafe { self.heap_entry(slot, page).write_volatile(entry); }
        self.heap_protect[slot][page] = protection;
    }

    #[cfg(feature = "win32-memory-self-test")]
    pub fn win32_heap_empty(&self) -> bool {
        self.heap_count.iter().all(|&n| n == 0) && self.verify_win32_heap_mapping()
    }

    #[cfg(feature = "win32-memory-self-test")]
    pub fn verify_win32_heap_mapping(&self) -> bool {
        for slot in 0..HEAP_SLOTS {
            for page in 0..HEAP_PAGES {
                let address = Self::heap_address(slot, page);
                let entry = unsafe { self.heap_entry(slot, page).read_volatile() };
                let protect = self.heap_protect[slot][page];
                if page >= self.heap_count[slot] {
                    if entry != 0 || protect != 0 || self.buffer_plan(address, 1, false).is_some() {
                        return false;
                    }
                } else {
                    let expected = self.heap_frames[slot][page] | PRESENT | USER | NX
                        | if protect == 4 { WRITABLE } else { 0 };
                    if !matches!(protect, 2 | 4) || (entry & !((1 << 5) | (1 << 6))) != expected
                        || self.buffer_plan(address, 1, false).is_none()
                        || self.buffer_plan(address, 1, true).is_some() != (protect == 4) {
                        return false;
                    }
                }
            }
        }
        true
    }

    #[cfg(feature = "win32-memory-self-test")]
    pub fn win32_allocate(&mut self, address: u64, size: u64, flags: u64, protect: u64) -> Result<u64, u32> {
        if address != 0 || size == 0 || flags != 0x3000 || !matches!(protect, 2 | 4) {
            return Err(87); // ERROR_INVALID_PARAMETER
        }
        if size > (HEAP_PAGES * PAGE_SIZE) as u64 {
            return Err(8); // ERROR_NOT_ENOUGH_MEMORY
        }
        let count = (size as usize).div_ceil(PAGE_SIZE);
        let slot = (0..HEAP_SLOTS).find(|&s| self.heap_count[s] == 0
            && self.heap_frames[s].iter().all(|&f| f != 0)).ok_or(8u32)?;
        for page in 0..count {
            self.clear_heap_frame(slot, page);
            self.set_heap_protection(slot, page, protect as u32);
        }
        self.heap_count[slot] = count;
        Ok(Self::heap_address(slot, 0))
    }

    #[cfg(feature = "win32-memory-self-test")]
    pub fn win32_release(&mut self, address: u64, size: u64, flags: u64) -> Result<u64, u32> {
        if size != 0 || flags != 0x8000 {
            return Err(87);
        }
        let slot = (0..HEAP_SLOTS).find(|&s| address == Self::heap_address(s, 0)
            && self.heap_count[s] != 0).ok_or(487u32)?; // ERROR_INVALID_ADDRESS
        for page in 0..self.heap_count[slot] {
            self.set_heap_protection(slot, page, 0);
            self.clear_heap_frame(slot, page);
        }
        self.heap_count[slot] = 0;
        Ok(1)
    }

    #[cfg(feature = "win32-memory-self-test")]
    pub fn win32_protect(&mut self, address: u64, size: u64, protect: u64, old: u64) -> Result<u64, u32> {
        if size == 0 || !matches!(protect, 2 | 4) {
            return Err(87);
        }
        let end = address.checked_add(size).ok_or(487u32)?;
        let slot = (0..HEAP_SLOTS).find(|&s| {
            let base = Self::heap_address(s, 0);
            self.heap_count[s] != 0 && address >= base
                && end <= base + (self.heap_count[s] * PAGE_SIZE) as u64
        }).ok_or(487u32)?;
        let base = Self::heap_address(slot, 0);
        let first = ((address - base) / PAGE_SIZE as u64) as usize;
        let last = ((end - 1 - base) / PAGE_SIZE as u64) as usize;
        // Return the first page's old protection. Validate the entire output
        // pointer before modifying any PTE, including cross-page outputs.
        let prior = self.heap_protect[slot][first].to_le_bytes();
        if !self.copy_to_user(old, &prior) {
            return Err(998); // ERROR_NOACCESS
        }
        for page in first..=last {
            self.set_heap_protection(slot, page, protect as u32);
        }
        Ok(1)
    }

    #[cfg(feature = "win32-dynamic-self-test")]
    fn dynamic_entry(&self,index:usize)->*mut u64{
        core::ptr::without_provenance_mut::<u64>(self.leaf_table as usize)
            .wrapping_add((crate::win32_dynamic::BASE as usize-BASE)/PAGE_SIZE+index)
    }
    #[cfg(feature = "win32-dynamic-self-test")]
    pub fn prepare_dynamic(&mut self,frames:&mut FrameAllocator)->Option<()>{
        if self.dynamic_entries.iter().any(|&e|e!=0){return None;}
        for i in 0..self.dynamic_entries.len(){
            if unsafe{self.dynamic_entry(i).read_volatile()}!=0{return None;}
        }
        let image=crate::win32_dynamic::image().ok()?;
        for segment in crate::pe_pair_process::mappings(&image,crate::win32_dynamic::BASE as usize,None){
            let start=segment.address.checked_sub(crate::win32_dynamic::BASE as usize)?/PAGE_SIZE;
            if segment.writable() || start.checked_add(segment.page_count())?>self.dynamic_entries.len(){return None;}
            for i in 0..segment.page_count(){
                if self.dynamic_entries[start+i]!=0{return None;}
                let mut frame=frames.allocate()?;frame.clear();
                let offset=i*PAGE_SIZE;
                if offset<segment.file.len(){frame.copy_bytes(&segment.file[offset..(offset+PAGE_SIZE).min(segment.file.len())]);}
                self.dynamic_entries[start+i]=frame.address()|PRESENT|USER|if segment.executable(){0}else{NX};
            }
        }
        Some(())
    }
    #[cfg(feature = "win32-dynamic-self-test")]
    pub fn dynamic_map(&mut self,mapped:bool)->bool{
        if !self.dynamic_verify() || self.dynamic_entries.iter().all(|&e|e==0){return false;}
        if mapped==self.dynamic_mapped{return true;}
        for i in 0..self.dynamic_entries.len(){
            unsafe{self.dynamic_entry(i).write_volatile(if mapped{self.dynamic_entries[i]}else{0});}
        }
        self.dynamic_mapped=mapped;
        self.dynamic_verify()
    }
    #[cfg(feature = "win32-dynamic-self-test")]
    pub fn dynamic_verify(&self)->bool{
        for i in 0..self.dynamic_entries.len(){
            let expected=if self.dynamic_mapped{self.dynamic_entries[i]}else{0};
            let entry=unsafe{self.dynamic_entry(i).read_volatile()};
            if entry & !((1<<5)|(1<<6)) != expected{return false;}
            let addr=crate::win32_dynamic::BASE+i as u64*PAGE_SIZE as u64;
            if self.buffer_plan(addr,1,false).is_some()!=(expected!=0)
                || self.buffer_plan(addr,1,true).is_some(){return false;}
        }
        true
    }
    #[cfg(feature="win32-d3d12-object-self-test")]
    pub fn prepare_graphics_buffers(&mut self,frames:&mut FrameAllocator)->Option<()>{
        if self.graphics_frames!=[0;GRAPHICS_POOL_PAGES]||!self.graphics_buffers_empty(){return None;}
        for address in &mut self.graphics_frames{let mut frame=frames.allocate()?;frame.clear();*address=frame.address();}
        Some(())
    }
    #[cfg(feature="win32-d3d12-object-self-test")]
    fn graphics_address(slot:usize)->u64{BASE as u64+0x180000+slot as u64*65536}
    #[cfg(feature="win32-d3d12-object-self-test")]
    fn graphics_entry(&self,slot:usize,page:usize)->*mut u64{
        core::ptr::without_provenance_mut::<u64>(self.leaf_table as usize)
            .wrapping_add(((Self::graphics_address(slot)-BASE as u64)/PAGE_SIZE as u64)as usize+page)
    }
    #[cfg(feature="win32-d3d12-object-self-test")]
    pub fn graphics_buffers_empty(&self)->bool{
        self.graphics_pool.empty()&&(0..crate::win32_d3d12_objects::RESOURCE_SLOTS).all(|slot|(0..GRAPHICS_PAGES).all(|page|unsafe{self.graphics_entry(slot,page).read_volatile()}==0
            &&self.buffer_plan(Self::graphics_address(slot)+(page*PAGE_SIZE)as u64,1,false).is_none()))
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

// Sparse 4 KiB leaf tables within one 1 GiB directory. The existing
// first leaf remains available for the legacy Win32 fixture heap.
fn put_page(frames:&mut FrameAllocator,directory:&mut crate::memory::Frame,page:usize,value:u64)->Option<()>{
    if page>=APERTURE_PAGES||page/ENTRIES>=ENTRIES{return None}
    let index=page/ENTRIES;
    let slot=without_provenance::<u64>(directory.address()as usize);
    let mut branch=unsafe{slot.add(index).read_volatile()};
    if branch==0{
        let mut leaf=frames.allocate()?;leaf.clear();
        branch=leaf.address()|PRESENT|WRITABLE|USER;
        directory.write_word(index,branch);
    }
    if branch&!ADDRESS!=PRESENT|WRITABLE|USER{return None}
    let p=core::ptr::without_provenance_mut::<u64>((branch&ADDRESS)as usize);
    let entry=unsafe{p.add(page%ENTRIES)};
    if unsafe{entry.read_volatile()}!=0{return None}
    unsafe{entry.write_volatile(value)};
    Some(())
}

#[cfg(feature="wide-user-self-test")]
pub fn verify_wide(frames:&mut FrameAllocator)->Option<()>{
    use crate::load_layout::Mapping;
    let checkpoint=frames.checkpoint();
    let result=(||{
        let boundary=BASE+2*1024*1024;
        let far=BASE+400*1024*1024;
        let layout=Layout::checked(BASE,[
            Mapping{address:BASE,memory_size:PAGE_SIZE,file:b"\xc3",writable:false,executable:true},
            Mapping{address:boundary-PAGE_SIZE,memory_size:2*PAGE_SIZE,file:&[],writable:true,executable:false},
            Mapping{address:far,memory_size:PAGE_SIZE,file:b"FAR",writable:false,executable:false},
        ])?;
        let mut pages=UserPages::build(frames,&layout)?;
        let mut actual=[0;3];
        if !pages.copy_to_user((boundary-1)as u64,b"ABC")||
           !pages.copy_from_user((boundary-1)as u64,&mut actual)||actual!=*b"ABC"||
           !pages.copy_from_user(far as u64,&mut actual)||actual!=*b"FAR"||
           pages.copy_to_user(far as u64,b"X")||
           pages.copy_from_user((far-PAGE_SIZE)as u64,&mut actual)||
           pages.copy_to_user(pages.stack_top-4097,b"X")||
           pages.copy_to_user(pages.entry,b"X"){return None}
        // No CR3 activation in this synthetic probe. The normal two-task
        // boot oracle subsequently executes with stacks in the last leaf.
        Some(())
    })();
    unsafe{frames.rewind(checkpoint)};
    result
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

#[cfg(feature="win32-d3d12-object-self-test")]
impl crate::win32_d3d12_objects::ResourceMemory for UserPages{
    fn map_resource(&mut self,slot:usize,initial:&[u8])->Option<u64>{
        if slot>=crate::win32_d3d12_objects::RESOURCE_SLOTS||initial.is_empty()
            ||initial.len()>GRAPHICS_PAGES*PAGE_SIZE||self.graphics_pool.lease(slot).is_some(){return None;}
        let pages=initial.len().div_ceil(PAGE_SIZE);
        // Check the entire slot before obtaining a lease. Reserved frames
        // are never exposed until the allocation can be completed.
        if self.graphics_frames.iter().any(|&p|p==0)||(0..GRAPHICS_PAGES).any(|p|unsafe{self.graphics_entry(slot,p).read_volatile()}!=0){return None;}
        let lease=self.graphics_pool.reserve(slot,pages)?;
        for (page,chunk) in initial.chunks(PAGE_SIZE).enumerate(){
            let address=self.graphics_frames[lease.indices[page]];
            let frame=core::ptr::without_provenance_mut::<u8>(address as usize);
            unsafe{core::ptr::write_bytes(frame,0,PAGE_SIZE);core::ptr::copy_nonoverlapping(chunk.as_ptr(),frame,chunk.len());
                self.graphics_entry(slot,page).write_volatile(address|PRESENT|USER|WRITABLE|NX);}
        }
        Some(Self::graphics_address(slot))
    }
    fn unmap_resource(&mut self,address:u64)->bool{
        let Some(slot)=(0..crate::win32_d3d12_objects::RESOURCE_SLOTS).find(|&s|Self::graphics_address(s)==address&&self.graphics_pool.lease(s).is_some())else{return false;};
        let Some(lease)=self.graphics_pool.lease(slot)else{return false;};
        if lease.pages>GRAPHICS_PAGES{return false;}
        // Verify every entry before revoking any mapping. Only the leased
        // frames belong to this slot; never touch another resource's pages.
        for page in 0..GRAPHICS_PAGES{
            let entry=unsafe{self.graphics_entry(slot,page).read_volatile()};
            let expected=if page<lease.pages{self.graphics_frames[lease.indices[page]]|PRESENT|USER|WRITABLE|NX}else{0};
            if (entry & !((1<<5)|(1<<6)))!=expected{return false;}
        }
        for page in 0..lease.pages{
            unsafe{self.graphics_entry(slot,page).write_volatile(0);
                core::ptr::write_bytes(core::ptr::without_provenance_mut::<u8>(self.graphics_frames[lease.indices[page]]as usize),0,PAGE_SIZE);}
        }
        self.graphics_pool.release(slot)
    }
}
