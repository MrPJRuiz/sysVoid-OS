//! Volatile inode leases. The ext4 orphan list remains the crash-time authority.
use super::*;
#[derive(Clone, Copy)]
pub(super) struct Lease {
    inode: u32,
    inode_generation: u32,
    generation: u64,
    live: bool,
}
impl Lease {
    pub(super) const EMPTY: Self = Self {
        inode: 0,
        inode_generation: 0,
        generation: 0,
        live: false,
    };
}
/// Only the trusted mount can create or consume this non-copyable lease token.
pub(crate) struct Pin {
    slot: usize,
    generation: u64,
}
impl<D: Device> Filesystem<'_, D> {
    pub(super) fn is_pinned(&self, inode: u32) -> bool {
        self.pins.iter().any(|p| p.live && p.inode == inode)
    }
    /// For the restricted Windows namespace, refuse rename/delete while any
    /// live descriptor pins the inode, including through another hard link.
    #[cfg(feature = "win32-write-self-test")]
    pub(crate) fn path_is_pinned(&mut self, path: &[u8]) -> Result<bool> {
        self.begin()?;
        let (number, _) = self.resolve(path)?;
        let pinned = self.is_pinned(number);
        self.used = 0;
        Ok(pinned)
    }
    pub(crate) fn pin_file(&mut self, path: &[u8]) -> Result<Pin> {
        self.begin()?;
        let (number, inode) = self.resolve(path)?;
        if number < self.first_inode || inode.mode != REGULAR {
            return Err(b"only regular files can be opened");
        }
        let index = self
            .pins
            .iter()
            .position(|p| !p.live && p.generation != u64::MAX)
            .ok_or(b"open inode lease limit reached" as &[u8])?;
        let (slot, offset) = self.inode_location(number)?;
        self.validate_data(slot, offset, number, inode.size)?;
        let generation = self.pins[index].generation + 1;
        self.pins[index] = Lease {
            inode: number,
            inode_generation: dword(&self.pages[slot], offset + 0x64),
            generation,
            live: true,
        };
        self.used = 0;
        Ok(Pin {
            slot: index,
            generation,
        })
    }
    fn pinned_inode(&mut self, pin: &Pin) -> Result<(u32, Inode)> {
        self.begin()?;
        let lease = self
            .pins
            .get(pin.slot)
            .filter(|p| p.live && p.generation == pin.generation)
            .copied()
            .ok_or(b"stale open inode lease" as &[u8])?;
        if !self.inode_allocated(lease.inode)? {
            return Err(b"open inode became unallocated");
        }
        let (slot, offset) = self.inode_location(lease.inode)?;
        let mut raw: [u8; 256] = self.pages[slot][offset..offset + 256].try_into().unwrap();
        if dword(&raw, 0x64) != lease.inode_generation {
            return Err(b"open inode generation changed");
        }
        let inode = self.volume.decode_inode(lease.inode, &mut raw, true)?;
        if inode.mode != REGULAR {
            return Err(b"open inode is no longer a regular file");
        }
        // Do not leave validation scratch in the transaction's home-block list.
        self.used = 0;
        Ok((lease.inode, inode))
    }
    pub(crate) fn len_pin(&mut self, pin: &Pin) -> Result<u64> {
        Ok(self.pinned_inode(pin)?.1.size)
    }
    pub(crate) fn metadata_pin(&mut self, pin: &Pin) -> Result<Metadata> {
        let (number, inode) = self.pinned_inode(pin)?;
        self.metadata_inode(number, &inode)
    }
    pub(crate) fn read_pin(&mut self, pin: &Pin, offset: u64, out: &mut [u8]) -> Result<usize> {
        let (_, inode) = self.pinned_inode(pin)?;
        self.read_inode(&inode, offset, out)
    }
    pub(crate) fn write_pin(
        &mut self,
        pin: &Pin,
        offset: u64,
        bytes: &[u8],
        now: u32,
    ) -> Result<usize> {
        let (number, inode) = self.pinned_inode(pin)?;
        self.write_inode(number, &inode, offset, bytes, now)
    }
    pub(crate) fn truncate_pin(&mut self, pin: &Pin, length: u64, now: u32) -> Result<()> {
        let (number, inode) = self.pinned_inode(pin)?;
        self.truncate_inode(number, &inode, length, now)
    }
    pub(crate) fn unpin_file(&mut self, pin: Pin) -> Result<()> {
        let lease = self
            .pins
            .get_mut(pin.slot)
            .filter(|p| p.live && p.generation == pin.generation)
            .ok_or(b"stale open inode lease" as &[u8])?;
        lease.live = false;
        self.cleanup_orphans()
    }
    pub(super) fn trim_pinned_inode(&mut self, number: u32, length: u64) -> Result<()> {
        let result = (|| {
            loop {
                self.begin()?;
                let (slot, offset) = self.inode_location(number)?;
                if !self.trim_orphan_batch(
                    slot,
                    offset,
                    number,
                    length.div_ceil(PAGE as u64) as u32,
                )? {
                    self.used = 0;
                    return Ok(());
                }
                self.inode_checksum(slot, offset, number);
                self.commit()?;
            }
        })();
        if result.is_err() {
            self.poisoned = true;
        }
        result
    }
}
