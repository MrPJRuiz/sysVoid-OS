//! Owned password work frames. Bump allocations remain reserved until the caller
//! explicitly rewinds a checkpoint after all other owners and task mappings end.
use crate::{
    accounts::WORK_BLOCKS,
    memory::{FrameAllocator, PAGE_SIZE},
};
use zeroize::Zeroize;
pub struct Workspace {
    pointer: *mut argon2::Block,
}
impl Workspace {
    pub fn allocate(frames: &mut FrameAllocator) -> Result<Self, &'static [u8]> {
        let checkpoint = frames.checkpoint();
        let mut first = 0;
        let mut count = 0;
        while count < WORK_BLOCKS * size_of::<argon2::Block>() / PAGE_SIZE {
            let Some(frame) = frames.allocate() else {
                unsafe {
                    frames.rewind(checkpoint);
                }
                return Err(b"password workspace unavailable");
            };
            let address = frame.address() as usize;
            if count == 0 || address != first + count * PAGE_SIZE {
                first = address;
                count = 0;
            }
            count += 1;
        }
        let pointer = core::ptr::without_provenance_mut::<argon2::Block>(first);
        // Exclusively allocated conventional frames are identity mapped by the kernel.
        unsafe {
            core::ptr::write_bytes(pointer, 0, WORK_BLOCKS);
        }
        Ok(Self { pointer })
    }
    pub fn blocks(&mut self) -> &mut [argon2::Block] {
        unsafe { core::slice::from_raw_parts_mut(self.pointer, WORK_BLOCKS) }
    }
}
impl Drop for Workspace {
    fn drop(&mut self) {
        for block in self.blocks() {
            block.zeroize();
        }
    }
}
