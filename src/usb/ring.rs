//! Single-producer, single-outstanding-TD xHCI ring over an owned 4 KiB page.
use core::{
    ptr::without_provenance_mut,
    sync::atomic::{Ordering, fence},
};
pub struct Ring {
    pub base: usize,
    index: usize,
    cycle: bool,
}
impl Ring {
    /// The aligned, zeroed page must remain exclusively reserved for this ring
    /// until its controller is halted. It must be coherent DMA memory on x86-64.
    pub unsafe fn new_at(base: usize) -> Self {
        assert!(base.is_multiple_of(4096));
        Self {
            base,
            index: 0,
            cycle: true,
        }
    }
    pub fn push(&mut self, parameter: u64, status: u32, control: u32) -> u64 {
        fn write(at: usize, v: u32) {
            unsafe {
                without_provenance_mut::<u32>(at).write_volatile(v);
            }
        }
        fn wide(at: usize, v: u64) {
            write(at, v as u32);
            write(at + 4, (v >> 32) as u32);
        }
        if self.index == 255 {
            let p = self.base + 255 * 16;
            wide(p, self.base as u64);
            write(p + 8, 0);
            fence(Ordering::Release);
            write(p + 12, (6 << 10) | 2 | u32::from(self.cycle));
            self.index = 0;
            self.cycle = !self.cycle;
        }
        let p = self.base + self.index * 16;
        wide(p, parameter);
        write(p + 8, status);
        fence(Ordering::Release);
        write(p + 12, control | u32::from(self.cycle));
        self.index += 1;
        p as u64
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[repr(align(4096))]
    struct Page([u32; 1024]);
    #[test]
    fn publication_links_and_cycles_wrap_without_overrun() {
        let mut page = Box::new(Page([0; 1024]));
        let base = page.0.as_mut_ptr() as usize;
        let mut ring = unsafe { Ring::new_at(base) };
        for i in 0..800 {
            let index = i % 255;
            let cycle = i / 255 % 2 == 0;
            let address = ring.push(i as u64, 0x1234, 1 << 10);
            assert_eq!(address as usize, base + index * 16);
            assert_eq!(page.0[index * 4], i as u32);
            assert_eq!(page.0[index * 4 + 2], 0x1234);
            assert_eq!(page.0[index * 4 + 3], (1 << 10) | u32::from(cycle));
            if i >= 255 {
                assert_eq!(page.0[1020], base as u32);
                assert_eq!(page.0[1021], (base >> 32) as u32);
                assert_eq!(page.0[1023], (6 << 10) | 2 | u32::from(!cycle));
            }
        }
    }
}
