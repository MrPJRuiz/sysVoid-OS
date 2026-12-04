//! Standard ext4 orphan tracking for bounded, restartable truncate/unlink.
use super::*;
const HEAD: usize = 1024 + 0xe8;
const MAX_ORPHANS: usize = 64;

impl<D: Device> Filesystem<'_, D> {
    pub(super) fn enlist_orphan(
        &mut self,
        slot: usize,
        offset: usize,
        number: u32,
        length: u64,
        now: u32,
    ) -> Result<()> {
        let sb = self.edit(0)?;
        let previous = dword(&self.pages[sb], HEAD);
        if previous == number || dword(&self.pages[slot], offset + 0x14) != 0 {
            return Err(b"inode is already orphaned");
        }
        put32(&mut self.pages[slot], offset + 0x14, previous);
        put32(&mut self.pages[slot], offset + 0xc, now);
        put32(&mut self.pages[slot], offset + 0x10, now);
        self.set_size(slot, offset, length)?;
        put32(&mut self.pages[sb], HEAD, number);
        super_checksum(&mut self.pages[sb]);
        self.inode_checksum(slot, offset, number);
        Ok(())
    }
    fn checked_orphan(&mut self, number: u32) -> Result<(usize, usize, Inode)> {
        if number < self.first_inode || !self.inode_allocated(number)? {
            return Err(b"orphan inode is reserved or unallocated");
        }
        let (slot, offset) = self.inode_location(number)?;
        let mut raw: [u8; 256] = self.pages[slot][offset..offset + 256].try_into().unwrap();
        let inode = self.volume.decode_inode(number, &mut raw, true)?;
        self.validate_orphan_data(slot, offset, number, inode.size)?;
        Ok((slot, offset, inode))
    }
    pub(super) fn cleanup_orphans(&mut self) -> Result<()> {
        let result = self.cleanup_orphans_inner();
        if result.is_err() {
            self.poisoned = true;
        }
        result
    }
    fn cleanup_orphans_inner(&mut self) -> Result<()> {
        self.begin()?;
        let sb = self.edit(0)?;
        let head = dword(&self.pages[sb], HEAD);
        if head == 0 {
            self.used = 0;
            return Ok(());
        }
        // Validate the complete chain before reclaiming any referenced inode.
        let mut seen = [0; MAX_ORPHANS];
        let mut count = 0;
        let mut current = head;
        while current != 0 {
            if count == MAX_ORPHANS || seen[..count].contains(&current) {
                return Err(b"orphan chain exceeds bounds or contains a cycle");
            }
            self.begin()?;
            let (slot, offset, _) = self.checked_orphan(current)?;
            seen[count] = current;
            count += 1;
            current = dword(&self.pages[slot], offset + 0x14);
        }
        current = head;
        let mut previous: Option<u32> = None;
        while current != 0 {
            self.begin()?;
            let (slot, offset) = self.inode_location(current)?;
            let linked = word(&self.pages[slot], offset + 0x1a) != 0;
            if !linked && self.is_pinned(current) {
                previous = Some(current);
                current = dword(&self.pages[slot], offset + 0x14);
                continue;
            }
            let size = if linked {
                u64::from(dword(&self.pages[slot], offset + 4))
                    | u64::from(dword(&self.pages[slot], offset + 0x6c)) << 32
            } else {
                0
            };
            let keep = u32::try_from(size.div_ceil(PAGE as u64))
                .map_err(|_| b"orphan size exceeds extent range" as &[u8])?;
            if self.trim_orphan_batch(slot, offset, current, keep)? {
                self.inode_checksum(slot, offset, current);
                self.commit()?;
                continue;
            }
            let next = dword(&self.pages[slot], offset + 0x14);
            if linked {
                self.zero_tail(slot, offset, current, size)?;
                put32(&mut self.pages[slot], offset + 0x14, 0);
                self.validate_data(slot, offset, current, size)?;
            } else {
                self.map_change(true, current as usize - 1, false)?;
                if word(&self.pages[slot], offset) & FILE_TYPE == DIRECTORY {
                    self.change_directories(current, -1)?;
                }
                let deleted = dword(&self.pages[slot], offset + 0xc).max(1);
                put32(&mut self.pages[slot], offset + 0x14, deleted);
            }
            if let Some(prior) = previous {
                let (prior_slot, prior_offset) = self.inode_location(prior)?;
                if dword(&self.pages[prior_slot], prior_offset + 0x14) != current {
                    return Err(b"orphan predecessor changed");
                }
                put32(&mut self.pages[prior_slot], prior_offset + 0x14, next);
                self.inode_checksum(prior_slot, prior_offset, prior);
            } else {
                let sb = self.edit(0)?;
                put32(&mut self.pages[sb], HEAD, next);
                super_checksum(&mut self.pages[sb]);
            }
            self.inode_checksum(slot, offset, current);
            self.commit()?;
            current = next;
        }
        Ok(())
    }
}
