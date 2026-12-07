use core::ops::Range;
use core::ptr::without_provenance_mut;

pub const PAGE_SIZE: usize = 4096;
const FIRST_USABLE_ADDRESS: usize = 0x10_0000;
const CONVENTIONAL_MEMORY: u32 = 7;
// EFI_MEMORY_RUNTIME, EFI_MEMORY_RO, EFI_MEMORY_RP, and EFI_MEMORY_WP.
const PROTECTED_ATTRIBUTES: u64 = (1 << 63) | 0x2_0000 | 0x2000 | 0x1000;

pub struct FrameAllocator {
    descriptors: core::slice::ChunksExact<'static, u8>,
    remaining: Range<usize>,
    framebuffer: Option<Range<usize>>,
}

#[cfg(not(feature = "exception-self-test"))]
pub struct FrameCheckpoint {
    descriptors: core::slice::ChunksExact<'static, u8>,
    remaining: Range<usize>,
}

impl FrameAllocator {
    pub fn new(map: crate::uefi::MemoryMap, framebuffer: Option<Range<usize>>) -> Self {
        Self {
            descriptors: map.into_descriptors(),
            remaining: 0..0,
            framebuffer,
        }
    }

    #[cfg(not(feature = "exception-self-test"))]
    pub fn checkpoint(&self) -> FrameCheckpoint {
        FrameCheckpoint {
            descriptors: self.descriptors.clone(),
            remaining: self.remaining.clone(),
        }
    }

    /// The checkpoint must belong to this allocator. No mapping or owner may
    /// continue using frames allocated since the checkpoint.
    #[cfg(not(feature = "exception-self-test"))]
    pub unsafe fn rewind(&mut self, checkpoint: FrameCheckpoint) {
        self.descriptors = checkpoint.descriptors;
        self.remaining = checkpoint.remaining;
    }

    /// Allocate a typed supervisor object in contiguous conventional frames.
    /// Search using a private cursor, so exhaustion does not consume frames.
    #[cfg(feature="win32-d3d12-object-self-test")]
    pub fn allocate_owned<T>(&mut self,value:T)->Option<crate::frame_span::FrameOwned<T>>{
        let bytes=core::mem::size_of::<T>().max(1).checked_add(PAGE_SIZE-1)?&!(PAGE_SIZE-1);
        if core::mem::align_of::<T>()>PAGE_SIZE{return None;}
        let mut descriptors=self.descriptors.clone();
        let mut remaining=self.remaining.clone();
        loop{
            if let Some(span)=crate::frame_span::select(remaining.clone(),self.framebuffer.clone(),bytes){
                // All frames came from the writable conventional memory map.
                let owner=unsafe{crate::frame_span::FrameOwned::initialize(span.start,bytes,value)}?;
                self.descriptors=descriptors;self.remaining=span.end..remaining.end;
                return Some(owner);
            }
            remaining=descriptors.find_map(conventional_range)?;
        }
    }

    pub fn allocate(&mut self) -> Option<Frame> {
        loop {
            if self.remaining.is_empty() {
                self.remaining = self.descriptors.find_map(conventional_range)?;
            }
            let base = self.remaining.start;
            let end = base + PAGE_SIZE;
            self.remaining.start = end;
            if self
                .framebuffer
                .as_ref()
                .is_some_and(|range| base < range.end && range.start < end)
            {
                continue;
            }
            return Some(Frame { base });
        }
    }
}

fn conventional_range(descriptor: &[u8]) -> Option<Range<usize>> {
    // EFI_MEMORY_DESCRIPTOR v1 fields. The firmware supplies the stride.
    let kind = u32::from_le_bytes(descriptor[0..4].try_into().ok()?);
    let attributes = u64::from_le_bytes(descriptor[32..40].try_into().ok()?);
    if kind != CONVENTIONAL_MEMORY || attributes & PROTECTED_ATTRIBUTES != 0 {
        return None;
    }
    let base = usize::from_le_bytes(descriptor[8..16].try_into().ok()?);
    if !base.is_multiple_of(PAGE_SIZE) {
        return None;
    }
    let pages = usize::from_le_bytes(descriptor[24..32].try_into().ok()?);
    let end = base.checked_add(pages.checked_mul(PAGE_SIZE)?)?;
    let start = base.max(FIRST_USABLE_ADDRESS);
    (start < end).then_some(start..end)
}

pub struct Frame {
    base: usize,
}

impl Frame {
    #[cfg(any(not(feature = "exception-self-test"), feature = "nvme-self-test"))]
    pub fn address(&self) -> u64 {
        self.base as u64
    }

    #[cfg(any(not(feature = "exception-self-test"), feature = "nvme-self-test"))]
    pub fn clear(&mut self) {
        for index in 0..PAGE_SIZE / size_of::<u64>() {
            self.write_word(index, 0);
        }
    }

    #[cfg(any(not(feature = "exception-self-test"), feature = "nvme-self-test"))]
    pub fn write_word(&mut self, index: usize, value: u64) {
        assert!(index < PAGE_SIZE / size_of::<u64>());
        let word = without_provenance_mut::<u64>(self.base + index * size_of::<u64>());
        unsafe { word.write_volatile(value) };
    }

    #[cfg(any(
        not(feature = "exception-self-test"),
        all(
            feature = "nvme-write-self-test",
            any(
                not(feature = "ext4-journal-self-test"),
                feature = "ext4-journal-write-self-test"
            )
        )
    ))]
    pub fn copy_bytes(&mut self, bytes: &[u8]) {
        assert!(bytes.len() <= PAGE_SIZE);
        for (index, &byte) in bytes.iter().enumerate() {
            unsafe { without_provenance_mut::<u8>(self.base + index).write_volatile(byte) };
        }
    }

    pub fn write_and_verify(&mut self) -> bool {
        let words = PAGE_SIZE / size_of::<u64>();
        let pattern = 0x5359_5356_4f49_4400_u64;
        // The loader retains the firmware's x86-64 identity mappings.
        // Each frame is selected once from writable conventional memory.
        for index in 0..words {
            let word = without_provenance_mut::<u64>(self.base + index * size_of::<u64>());
            unsafe { word.write_volatile(pattern ^ index as u64) };
        }
        (0..words).all(|index| {
            let word = without_provenance_mut::<u64>(self.base + index * size_of::<u64>());
            unsafe { word.read_volatile() == pattern ^ index as u64 }
        })
    }
}
