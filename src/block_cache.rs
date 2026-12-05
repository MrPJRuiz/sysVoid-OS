//! A bounded read-only device working set (16 pages / 64 KiB). All mutation and flush paths invalidate it.
//! Full-page prefetch stays inside device bounds; partial tails use sector I/O.
use crate::ext4::write::Device;
use zeroize::Zeroize;
type Result<T> = core::result::Result<T, &'static [u8]>;
const LINES: usize = 16;
struct Line {
    page: [u8; 4096],
    block: Option<u64>,
    valid: u8,
}
impl Line {
    const EMPTY: Self = Self {
        page: [0; 4096],
        block: None,
        valid: 0,
    };
}
pub struct Cached<'a, D: Device> {
    inner: &'a mut D,
    lines: [Line; LINES],
    next: usize,
}
impl<'a, D: Device> Cached<'a, D> {
    pub fn new(inner: &'a mut D) -> Self {
        Self {
            inner,
            lines: [const { Line::EMPTY }; LINES],
            next: 0,
        }
    }
    fn invalidate(&mut self) {
        for line in &mut self.lines {
            line.block = None;
            line.valid = 0;
        }
        self.next = 0;
    }
    fn slot(&mut self, block: u64) -> usize {
        if let Some(index) = self.lines.iter().position(|line| line.block == Some(block)) {
            return index;
        }
        let index = self.next;
        self.next = (self.next + 1) % LINES;
        self.lines[index].block = None;
        self.lines[index].valid = 0;
        index
    }
    fn page_in_bounds(&self, block: u64) -> bool {
        block
            .checked_add(1)
            .and_then(|n| n.checked_mul(8))
            .is_some_and(|end| end <= self.sectors())
    }
    fn fill(&mut self, slot: usize, block: u64) -> Result<()> {
        self.lines[slot].block = None;
        self.lines[slot].valid = 0;
        if let Err(e) = self.inner.read_page(block, &mut self.lines[slot].page) {
            self.invalidate();
            return Err(e);
        }
        self.lines[slot].block = Some(block);
        self.lines[slot].valid = 0xff;
        Ok(())
    }
}
impl<D: Device> Drop for Cached<'_, D> {
    fn drop(&mut self) {
        for line in &mut self.lines {
            line.page.zeroize();
        }
    }
}
impl<D: Device> Device for Cached<'_, D> {
    fn sectors(&self) -> u64 {
        self.inner.sectors()
    }
    fn read_sector(&mut self, lba: u64, out: &mut [u8; 512]) -> Result<()> {
        if lba >= self.sectors() {
            return Err(b"cached sector read exceeds device");
        }
        let block = lba / 8;
        let index = (lba % 8) as usize;
        let bit = 1u8 << index;
        let slot = self.slot(block);
        if self.lines[slot].valid & bit != 0 {
            out.copy_from_slice(&self.lines[slot].page[index * 512..(index + 1) * 512]);
            return Ok(());
        }
        if self.page_in_bounds(block) {
            self.fill(slot, block)?;
            out.copy_from_slice(&self.lines[slot].page[index * 512..(index + 1) * 512]);
        } else {
            if let Err(e) = self.inner.read_sector(lba, out) {
                self.invalidate();
                return Err(e);
            }
            self.lines[slot].page[index * 512..(index + 1) * 512].copy_from_slice(out);
            self.lines[slot].block = Some(block);
            self.lines[slot].valid |= bit;
        }
        Ok(())
    }
    fn read_page(&mut self, block: u64, out: &mut [u8; 4096]) -> Result<()> {
        if !self.page_in_bounds(block) {
            return Err(b"cached page read exceeds device");
        }
        let slot = self.slot(block);
        if self.lines[slot].valid != 0xff {
            self.fill(slot, block)?;
        }
        out.copy_from_slice(&self.lines[slot].page);
        Ok(())
    }
    fn write_page(&mut self, block: u64, data: &[u8; 4096]) -> Result<()> {
        // Invalidate before I/O, including uncertain/partially completed failures.
        self.invalidate();
        self.inner.write_page(block, data)
    }
    fn flush(&mut self) -> Result<()> {
        self.invalidate();
        self.inner.flush()
    }
    fn supports_discard(&self) -> bool {
        self.inner.supports_discard()
    }
    fn discard(&mut self, first: u64, count: u64) -> Result<()> {
        self.invalidate();
        self.inner.discard(first, count)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    struct Backing {
        pages: [[u8; 4096]; 18],
        sectors: u64,
        reads: usize,
        sector_reads: usize,
        fail_read: bool,
        fail_write: bool,
        fail_flush: bool,
        fail_discard: bool,
    }
    impl Backing {
        fn new() -> Self {
            Self {
                pages: core::array::from_fn(|i| {
                    [if i == 0 {
                        0x31
                    } else if i == 1 {
                        0x42
                    } else if i == 2 {
                        0x53
                    } else {
                        i as u8
                    }; 4096]
                }),
                sectors: 18,
                reads: 0,
                sector_reads: 0,
                fail_read: false,
                fail_write: false,
                fail_flush: false,
                fail_discard: false,
            }
        }
    }
    impl Device for Backing {
        fn sectors(&self) -> u64 {
            self.sectors
        }
        fn read_sector(&mut self, lba: u64, out: &mut [u8; 512]) -> Result<()> {
            self.sector_reads += 1;
            if self.fail_read {
                out[0] = 0xfe;
                return Err(b"read failed");
            }
            let b = (lba / 8) as usize;
            let at = (lba % 8) as usize * 512;
            out.copy_from_slice(&self.pages[b][at..at + 512]);
            Ok(())
        }
        fn read_page(&mut self, b: u64, out: &mut [u8; 4096]) -> Result<()> {
            self.reads += 1;
            if self.fail_read {
                out[0] = 0xfe;
                return Err(b"read failed");
            }
            *out = self.pages[b as usize];
            Ok(())
        }
        fn write_page(&mut self, b: u64, data: &[u8; 4096]) -> Result<()> {
            self.pages[b as usize] = *data;
            if self.fail_write {
                Err(b"write failed")
            } else {
                Ok(())
            }
        }
        fn flush(&mut self) -> Result<()> {
            if self.fail_flush {
                Err(b"flush failed")
            } else {
                Ok(())
            }
        }
        fn supports_discard(&self) -> bool {
            true
        }
        fn discard(&mut self, b: u64, n: u64) -> Result<()> {
            for i in b..b + n {
                self.pages[i as usize].fill(0);
            }
            if self.fail_discard {
                Err(b"discard failed")
            } else {
                Ok(())
            }
        }
    }
    #[test]
    fn bounded_working_set_reuses_metadata_and_evicts_without_aliases() {
        let mut d = Backing::new();
        d.sectors = 18 * 8;
        let mut c = Cached::new(&mut d);
        let mut page = [0; 4096];
        for block in 0..16 {
            c.read_page(block, &mut page).unwrap();
        }
        assert_eq!(c.inner.reads, 16);
        for block in 0..16 {
            c.read_page(block, &mut page).unwrap();
        }
        assert_eq!(c.inner.reads, 16);
        c.read_page(16, &mut page).unwrap();
        assert_eq!(page, [16; 4096]);
        c.read_page(17, &mut page).unwrap();
        assert_eq!(page, [17; 4096]);
        c.read_page(0, &mut page).unwrap();
        assert_eq!(page, [0x31; 4096]);
        assert_eq!(c.inner.reads, 19);
    }
    #[test]
    fn page_hits_share_sectors_and_partial_device_tails_stay_bounded() {
        let mut d = Backing::new();
        let mut c = Cached::new(&mut d);
        let mut p = [0; 4096];
        let mut s = [0; 512];
        c.read_page(0, &mut p).unwrap();
        assert_eq!(p, [0x31; 4096]);
        for i in 0..8 {
            c.read_sector(i, &mut s).unwrap();
            assert_eq!(s, [0x31; 512]);
        }
        c.read_page(0, &mut p).unwrap();
        assert_eq!((c.inner.reads, c.inner.sector_reads), (1, 0));
        c.read_sector(17, &mut s).unwrap();
        c.read_sector(17, &mut s).unwrap();
        assert_eq!(s, [0x53; 512]);
        assert_eq!(c.inner.sector_reads, 1);
        assert_eq!(c.inner.reads, 1);
        assert!(c.read_page(2, &mut p).is_err());
        assert!(c.read_page(u64::MAX, &mut p).is_err());
        assert!(c.read_sector(18, &mut s).is_err());
        assert!(c.read_sector(u64::MAX, &mut s).is_err());
        assert_eq!((c.inner.reads, c.inner.sector_reads), (1, 1));
    }
    #[test]
    fn sector_reads_coalesce_into_one_bounded_page_fetch() {
        let mut d = Backing::new();
        let mut c = Cached::new(&mut d);
        let mut s = [0; 512];
        let mut p = [0; 4096];
        c.read_sector(0, &mut s).unwrap();
        c.read_sector(1, &mut s).unwrap();
        c.read_sector(0, &mut s).unwrap();
        assert_eq!((c.inner.reads, c.inner.sector_reads), (1, 0));
        c.read_page(0, &mut p).unwrap();
        assert_eq!(c.inner.reads, 1);
        c.read_sector(7, &mut s).unwrap();
        assert_eq!(c.inner.sector_reads, 0);
    }
    #[test]
    fn writes_discard_and_flush_invalidate_even_after_failure() {
        for fail in [false, true] {
            let mut d = Backing::new();
            let mut c = Cached::new(&mut d);
            let mut p = [0; 4096];
            c.read_page(0, &mut p).unwrap();
            c.inner.fail_write = fail;
            assert_eq!(c.write_page(0, &[0xa7; 4096]).is_err(), fail);
            c.read_page(0, &mut p).unwrap();
            assert_eq!(p, [0xa7; 4096]);
            assert_eq!(c.inner.reads, 2);
            c.inner.fail_flush = fail;
            assert_eq!(c.flush().is_err(), fail);
            c.read_page(0, &mut p).unwrap();
            assert_eq!(c.inner.reads, 3);
            c.inner.fail_discard = fail;
            assert!(c.supports_discard());
            assert_eq!(c.discard(0, 1).is_err(), fail);
            c.read_page(0, &mut p).unwrap();
            assert_eq!(p, [0; 4096]);
            assert_eq!(c.inner.reads, 4);
        }
    }
    #[test]
    fn failed_fills_never_publish_partial_or_old_cached_bytes() {
        let mut d = Backing::new();
        let mut c = Cached::new(&mut d);
        let mut p = [0; 4096];
        let mut s = [0; 512];
        c.read_page(0, &mut p).unwrap();
        c.inner.fail_read = true;
        assert!(c.read_page(1, &mut p).is_err());
        assert!(c.lines.iter().all(|line| line.block.is_none()));
        assert!(c.lines.iter().all(|line| line.valid == 0));
        c.inner.fail_read = false;
        c.read_page(0, &mut p).unwrap();
        assert_eq!(p, [0x31; 4096]);
        c.inner.fail_read = true;
        assert!(c.read_sector(8, &mut s).is_err());
        assert!(c.lines.iter().all(|line| line.block.is_none()));
        c.inner.fail_read = false;
        c.read_sector(0, &mut s).unwrap();
        assert_eq!(s, [0x31; 512]);
    }
}
