//! Group-local allocation, lazy bitmap initialization, and global accounting.
use super::*;

struct Layout {
    start: u64,
    end: u64,
    blockmap: u64,
    inodemap: u64,
    table: u64,
    table_end: u64,
    backup_end: u64,
}
pub(super) struct Map {
    pub slot: usize,
    descriptor: usize,
    offset: usize,
    group: u32,
    inode: bool,
}
fn pair(b: &[u8], lo: usize, hi: usize) -> u32 {
    u32::from(word(b, lo)) | u32::from(word(b, hi)) << 16
}
fn address(b: &[u8], lo: usize, hi: usize) -> u64 {
    u64::from(dword(b, lo)) | u64::from(dword(b, hi)) << 32
}
fn power(mut n: u32, base: u32) -> bool {
    if n == 0 {
        return false;
    }
    while n % base == 0 {
        n /= base;
    }
    n == 1
}

impl<D: Device> Filesystem<'_, D> {
    pub(super) fn groups(&self) -> u32 {
        self.volume
            .blocks
            .div_ceil(u64::from(self.volume.blocks_per_group)) as u32
    }
    fn backup(&self, group: u32) -> bool {
        !self.sparse_super
            || group == 0
            || group == 1
            || power(group, 3)
            || power(group, 5)
            || power(group, 7)
    }
    fn descriptor(&mut self, group: u32) -> Result<[u8; 64]> {
        if group >= self.groups() {
            return Err(b"block group out of bounds");
        }
        let address = 1 + u64::from(group) / 64;
        let offset = (group as usize % 64) * 64;
        let mut page = [0; PAGE];
        if let Some(slot) = self.addresses[..self.used]
            .iter()
            .position(|&b| b == address)
        {
            page.copy_from_slice(&self.pages[slot]);
        } else {
            self.dev.read_page(address, &mut page)?;
        }
        let mut desc: [u8; 64] = page[offset..offset + 64].try_into().unwrap();
        let expected = word(&desc, 0x1e);
        put16(&mut desc, 0x1e, 0);
        let crc = crc32c(
            crc32c(self.volume.checksum_seed, &group.to_le_bytes()),
            &desc,
        );
        if crc as u16 != expected {
            return Err(b"ext4 group descriptor checksum mismatch");
        }
        put16(&mut desc, 0x1e, expected);
        Ok(desc)
    }
    fn layout(&mut self, group: u32) -> Result<Layout> {
        let desc = self.descriptor(group)?;
        let start = u64::from(group) * u64::from(self.volume.blocks_per_group);
        let end = (start + u64::from(self.volume.blocks_per_group)).min(self.volume.blocks);
        let blockmap = address(&desc, 0, 0x20);
        let inodemap = address(&desc, 4, 0x24);
        let table = address(&desc, 8, 0x28);
        let table_end = table
            .checked_add(u64::from(self.volume.inodes_per_group) * 256 / PAGE as u64)
            .ok_or(b"inode table overflow" as &[u8])?;
        let backup_end = if self.backup(group) {
            start + 1 + u64::from(self.groups()).div_ceil(64)
        } else {
            start
        };
        if backup_end > end
            || table < backup_end
            || table_end > end
            || table == 0
            || !(backup_end..end).contains(&blockmap)
            || !(backup_end..end).contains(&inodemap)
            || blockmap == inodemap
            || (table..table_end).contains(&blockmap)
            || (table..table_end).contains(&inodemap)
            || dword(&desc, 0x14) != 0
            || dword(&desc, 0x34) != 0
        {
            return Err(b"invalid block group metadata geometry");
        }
        Ok(Layout {
            start,
            end,
            blockmap,
            inodemap,
            table,
            table_end,
            backup_end,
        })
    }
    fn structural_overlap(l: &Layout, start: u64, end: u64) -> bool {
        let overlap = |a: u64, b: u64| start < b && a < end;
        overlap(l.start, l.backup_end)
            || overlap(l.blockmap, l.blockmap + 1)
            || overlap(l.inodemap, l.inodemap + 1)
            || overlap(l.table, l.table_end)
    }
    fn reserved_overlap(&self, l: &Layout, start: u64, end: u64) -> bool {
        Self::structural_overlap(l, start, end)
            || self.journal.extents[12..12 + usize::from(word(&self.journal.extents, 2)) * 12]
                .chunks_exact(12)
                .any(|e| {
                    let first = u64::from(dword(e, 8)) | u64::from(word(e, 6)) << 32;
                    start < first + u64::from(word(e, 4)) && first < end
                })
    }
    pub(super) fn validate_journal_layout(&mut self) -> Result<()> {
        let extents = self.journal.extents;
        let count = usize::from(word(&extents, 2));
        let mut next = 0_u32;
        for index in 0..count {
            let extent = &extents[12 + index * 12..24 + index * 12];
            let mut first = u64::from(dword(extent, 8)) | u64::from(word(extent, 6)) << 32;
            let length = u32::from(word(extent, 4));
            if dword(extent, 0) != next {
                return Err(b"journal extent coverage is not dense");
            }
            next = next
                .checked_add(length)
                .ok_or(b"journal extent overflow" as &[u8])?;
            let end = first + u64::from(length);
            for previous in 0..index {
                let prior = &extents[12 + previous * 12..24 + previous * 12];
                let start = u64::from(dword(prior, 8)) | u64::from(word(prior, 6)) << 32;
                if first < start + u64::from(word(prior, 4)) && start < end {
                    return Err(b"journal extents overlap");
                }
            }
            while first < end {
                let group = (first / u64::from(self.volume.blocks_per_group)) as u32;
                let layout = self.layout(group)?;
                let stop = end.min(layout.end);
                if Self::structural_overlap(&layout, first, stop) {
                    return Err(b"journal overlaps filesystem structural metadata");
                }
                first = stop;
            }
        }
        if u64::from(next) * PAGE as u64 != self.journal.size {
            return Err(b"journal extent size mismatch");
        }
        Ok(())
    }
    pub(super) fn metadata_block(&mut self, block: u64) -> Result<bool> {
        if block >= self.volume.blocks {
            return Err(b"block outside filesystem");
        }
        let group = (block / u64::from(self.volume.blocks_per_group)) as u32;
        let layout = self.layout(group)?;
        Ok(self.reserved_overlap(&layout, block, block + 1))
    }
    fn snapshot(&mut self, group: u32, inode: bool) -> Result<[u8; PAGE]> {
        let desc = self.descriptor(group)?;
        let layout = self.layout(group)?;
        let address = if inode {
            layout.inodemap
        } else {
            layout.blockmap
        };
        let mut bitmap = [0; PAGE];
        let valid = if inode {
            self.volume.inodes_per_group as usize
        } else {
            (layout.end - layout.start) as usize
        };
        let length = if inode {
            self.volume.inodes_per_group as usize / 8
        } else {
            self.volume.blocks_per_group as usize / 8
        };
        let uninit = word(&desc, 0x12) & if inode { 1 } else { 2 } != 0;
        if uninit {
            for bit in valid..PAGE * 8 {
                bitmap[bit / 8] |= 1 << (bit % 8);
            }
            if inode {
                if group == 0 {
                    for bit in 0..self.first_inode as usize - 1 {
                        bitmap[bit / 8] |= 1 << (bit % 8);
                    }
                }
            } else {
                for block in layout.start..layout.end {
                    if self.reserved_overlap(&layout, block, block + 1) {
                        let bit = (block - layout.start) as usize;
                        bitmap[bit / 8] |= 1 << (bit % 8);
                    }
                }
            }
        } else {
            if let Some(slot) = self.addresses[..self.used]
                .iter()
                .position(|&b| b == address)
            {
                bitmap.copy_from_slice(&self.pages[slot]);
            } else {
                self.dev.read_page(address, &mut bitmap)?;
            }
            let expected = if inode {
                pair(&desc, 0x1a, 0x3a)
            } else {
                pair(&desc, 0x18, 0x38)
            };
            if crc32c(self.volume.checksum_seed, &bitmap[..length]) != expected {
                return Err(b"allocation bitmap checksum mismatch");
            }
        }
        let free = (0..valid)
            .filter(|&bit| bitmap[bit / 8] & (1 << (bit % 8)) == 0)
            .count() as u32;
        if free
            != if inode {
                pair(&desc, 0xe, 0x2e)
            } else {
                pair(&desc, 0xc, 0x2c)
            }
        {
            return Err(b"allocation counters disagree with bitmaps");
        }
        if inode {
            if group == 0 {
                for bit in 0..self.first_inode as usize - 1 {
                    if bitmap[bit / 8] & (1 << (bit % 8)) == 0 {
                        return Err(b"reserved inode is marked free");
                    }
                }
            }
        } else {
            for block in layout.start..layout.end {
                let bit = (block - layout.start) as usize;
                if bitmap[bit / 8] & (1 << (bit % 8)) == 0
                    && self.reserved_overlap(&layout, block, block + 1)
                {
                    return Err(b"reserved metadata block is marked free");
                }
            }
        }
        for bit in valid..length * 8 {
            if bitmap[bit / 8] & (1 << (bit % 8)) == 0 {
                return Err(b"allocation bitmap has free bits outside the group");
            }
        }
        Ok(bitmap)
    }
    pub(super) fn validate_groups(&mut self) -> Result<()> {
        let mut blocks = 0_u64;
        let mut inodes = 0_u64;
        for group in 0..self.groups() {
            let desc = self.descriptor(group)?;
            if word(&desc, 0x12) & !7 != 0
                || pair(&desc, 0x1c, 0x32) > self.volume.inodes_per_group
                || pair(&desc, 0x10, 0x30)
                    > self
                        .volume
                        .inodes_per_group
                        .saturating_sub(pair(&desc, 0xe, 0x2e))
            {
                return Err(b"invalid group flags or inode accounting");
            }
            blocks += u64::from(pair(&desc, 0xc, 0x2c));
            inodes += u64::from(pair(&desc, 0xe, 0x2e));
            self.snapshot(group, false)?;
            self.snapshot(group, true)?;
        }
        let mut sb = [0; PAGE];
        self.dev.read_page(0, &mut sb)?;
        let free = u64::from(dword(&sb, 1024 + 0xc)) | u64::from(dword(&sb, 1024 + 0x158)) << 32;
        if blocks != free || inodes != u64::from(dword(&sb, 1024 + 0x10)) {
            return Err(b"global allocation counters disagree with groups");
        }
        Ok(())
    }
    fn map(&mut self, group: u32, inode: bool) -> Result<Map> {
        let bitmap = self.snapshot(group, inode)?;
        let layout = self.layout(group)?;
        let descriptor = self.edit(1 + u64::from(group) / 64)?;
        let offset = (group as usize % 64) * 64;
        let slot = self.edit(if inode {
            layout.inodemap
        } else {
            layout.blockmap
        })?;
        self.pages[slot].copy_from_slice(&bitmap);
        let flags = word(&self.pages[descriptor], offset + 0x12);
        put16(
            &mut self.pages[descriptor],
            offset + 0x12,
            flags & !if inode { 1 } else { 2 },
        );
        let view = Map {
            slot,
            descriptor,
            offset,
            group,
            inode,
        };
        self.finish_map(&view, 0)?;
        Ok(view)
    }
    fn checksum_group(&mut self, slot: usize, offset: usize, group: u32) {
        put16(&mut self.pages[slot], offset + 0x1e, 0);
        let checksum = crc32c(
            crc32c(self.volume.checksum_seed, &group.to_le_bytes()),
            &self.pages[slot][offset..offset + 64],
        );
        put16(&mut self.pages[slot], offset + 0x1e, checksum as u16);
    }
    fn finish_map(&mut self, view: &Map, delta: i64) -> Result<()> {
        let Map {
            slot,
            descriptor,
            offset,
            group,
            inode,
        } = *view;
        let (lo, hi, sb, clo, chi, len) = if inode {
            (
                0xe,
                0x2e,
                0x10,
                0x1a,
                0x3a,
                self.volume.inodes_per_group as usize / 8,
            )
        } else {
            (
                0xc,
                0x2c,
                0xc,
                0x18,
                0x38,
                self.volume.blocks_per_group as usize / 8,
            )
        };
        let old = pair(&self.pages[descriptor][offset..offset + 64], lo, hi);
        let count = i64::from(old)
            .checked_add(delta)
            .and_then(|v| u32::try_from(v).ok())
            .ok_or(b"group free counter overflow" as &[u8])?;
        put16(&mut self.pages[descriptor], offset + lo, count as u16);
        put16(
            &mut self.pages[descriptor],
            offset + hi,
            (count >> 16) as u16,
        );
        if delta != 0 {
            let superblock = self.edit(0)?;
            let old = if inode {
                u64::from(dword(&self.pages[superblock], 1024 + sb))
            } else {
                u64::from(dword(&self.pages[superblock], 1024 + sb))
                    | u64::from(dword(&self.pages[superblock], 1024 + 0x158)) << 32
            };
            let count = i128::from(old) + i128::from(delta);
            let count =
                u64::try_from(count).map_err(|_| b"global free counter overflow" as &[u8])?;
            if inode && count > u64::from(u32::MAX) {
                return Err(b"inode counter overflow");
            }
            put32(&mut self.pages[superblock], 1024 + sb, count as u32);
            if !inode {
                put32(
                    &mut self.pages[superblock],
                    1024 + 0x158,
                    (count >> 32) as u32,
                );
            }
            super_checksum(&mut self.pages[superblock]);
        }
        let checksum = crc32c(self.volume.checksum_seed, &self.pages[slot][..len]);
        put16(&mut self.pages[descriptor], offset + clo, checksum as u16);
        put16(
            &mut self.pages[descriptor],
            offset + chi,
            (checksum >> 16) as u16,
        );
        self.checksum_group(descriptor, offset, group);
        Ok(())
    }
    pub(super) fn map_change(&mut self, inode: bool, global: usize, allocate: bool) -> Result<()> {
        if global as u64
            >= if inode {
                u64::from(self.volume.inodes)
            } else {
                self.volume.blocks
            }
        {
            return Err(b"allocation target exceeds filesystem");
        }
        let per = if inode {
            self.volume.inodes_per_group as usize
        } else {
            self.volume.blocks_per_group as usize
        };
        let group = (global / per) as u32;
        let bit = global % per;
        let map = self.map(group, inode)?;
        if (self.pages[map.slot][bit / 8] & (1 << (bit % 8)) != 0) == allocate {
            return Err(b"invalid allocation transition");
        }
        self.pages[map.slot][bit / 8] ^= 1 << (bit % 8);
        if inode && allocate {
            let unused = pair(
                &self.pages[map.descriptor][map.offset..map.offset + 64],
                0x1c,
                0x32,
            )
            .min(self.volume.inodes_per_group - bit as u32 - 1);
            put16(
                &mut self.pages[map.descriptor],
                map.offset + 0x1c,
                unused as u16,
            );
            put16(
                &mut self.pages[map.descriptor],
                map.offset + 0x32,
                (unused >> 16) as u16,
            );
        }
        self.finish_map(&map, if allocate { -1 } else { 1 })
    }
    pub(super) fn allocate_inode(&mut self, preferred: u32) -> Result<u32> {
        if self.enforce_reserve {
            let slot = self.edit(0)?;
            if dword(&self.pages[slot], 1024 + 0x10) <= 8 {
                return Err(b"filesystem system inode reserve reached");
            }
        }
        let first_group = (preferred - 1) / self.volume.inodes_per_group;
        for step in 0..self.groups() {
            let group = (first_group + step) % self.groups();
            let desc = self.descriptor(group)?;
            if pair(&desc, 0xe, 0x2e) == 0 {
                continue;
            }
            let map = self.map(group, true)?;
            let first = if group == 0 {
                self.first_inode as usize - 1
            } else {
                0
            };
            let bit = (first..self.volume.inodes_per_group as usize)
                .find(|&bit| self.pages[map.slot][bit / 8] & (1 << (bit % 8)) == 0)
                .ok_or(b"inode bitmap has no advertised space" as &[u8])?;
            let global = group as usize * self.volume.inodes_per_group as usize + bit;
            self.map_change(true, global, true)?;
            return Ok(global as u32 + 1);
        }
        Err(b"no free inodes")
    }
    pub(super) fn allocate_block(&mut self, preferred: u64) -> Result<u64> {
        if self.enforce_reserve {
            let slot = self.edit(0)?;
            let page = &self.pages[slot];
            let reserved = address(page, 1024 + 0x8, 1024 + 0x154);
            if reserved > self.volume.blocks {
                return Err(b"invalid filesystem system reserve");
            }
            if address(page, 1024 + 0xc, 1024 + 0x158) <= reserved.max(64) {
                return Err(b"filesystem system block reserve reached");
            }
        }
        let first_group = if preferred < self.volume.blocks {
            (preferred / u64::from(self.volume.blocks_per_group)) as u32
        } else {
            0
        };
        for step in 0..self.groups() {
            let group = (first_group + step) % self.groups();
            let desc = self.descriptor(group)?;
            if pair(&desc, 0xc, 0x2c) == 0 {
                continue;
            }
            let map = self.map(group, false)?;
            let start = u64::from(group) * u64::from(self.volume.blocks_per_group);
            let valid =
                (self.volume.blocks - start).min(u64::from(self.volume.blocks_per_group)) as usize;
            let preferred_bit = preferred.saturating_sub(start) as usize;
            let free = |bit: usize| self.pages[map.slot][bit / 8] & (1 << (bit % 8)) == 0;
            let bit = if preferred >= start && preferred_bit < valid && free(preferred_bit) {
                preferred_bit
            } else {
                (0..valid)
                    .find(|&bit| free(bit))
                    .ok_or(b"block bitmap has no advertised space" as &[u8])?
            };
            let block = start + bit as u64;
            self.map_change(false, block as usize, true)?;
            return Ok(block);
        }
        Err(b"no space left on device")
    }
    pub(super) fn check_data_range(&mut self, start: u64, length: u64) -> Result<()> {
        self.check_data_ranges(core::iter::once((start, length)))
    }
    pub(super) fn check_data_ranges(
        &mut self,
        ranges: impl Iterator<Item = (u64, u64)>,
    ) -> Result<()> {
        let mut current = None;
        let mut bitmap = [0; PAGE];
        let mut layout = None;
        for (mut start, length) in ranges {
            let end = start
                .checked_add(length)
                .filter(|&end| end <= self.volume.blocks)
                .ok_or(b"data extent exceeds filesystem" as &[u8])?;
            while start < end {
                let group = (start / u64::from(self.volume.blocks_per_group)) as u32;
                if current != Some(group) {
                    layout = Some(self.layout(group)?);
                    bitmap = self.snapshot(group, false)?;
                    current = Some(group);
                }
                let group_layout = layout.as_ref().unwrap();
                let stop = end.min(group_layout.end);
                if self.reserved_overlap(group_layout, start, stop) {
                    return Err(b"file data overlaps filesystem metadata");
                }
                for block in start..stop {
                    let bit = (block - group_layout.start) as usize;
                    if bitmap[bit / 8] & (1 << (bit % 8)) == 0 {
                        return Err(b"file data references unallocated space");
                    }
                }
                start = stop;
            }
        }
        Ok(())
    }
    pub(super) fn release_range(&mut self, start: u64, length: u64) -> Result<()> {
        self.release_ranges(core::iter::once((start, length)))
    }
    pub(super) fn release_ranges(
        &mut self,
        ranges: impl Iterator<Item = (u64, u64)> + Clone,
    ) -> Result<()> {
        self.check_data_ranges(ranges.clone())?;
        let mut active: Option<(Map, i64)> = None;
        for (mut start, length) in ranges {
            let end = start + length;
            while start < end {
                let group = (start / u64::from(self.volume.blocks_per_group)) as u32;
                if active.as_ref().is_none_or(|(view, _)| view.group != group) {
                    if let Some((view, delta)) = active.take() {
                        self.finish_map(&view, delta)?;
                    }
                    active = Some((self.map(group, false)?, 0));
                }
                let (view, delta) = active.as_mut().unwrap();
                let group_start = u64::from(group) * u64::from(self.volume.blocks_per_group);
                let stop = end.min(group_start + u64::from(self.volume.blocks_per_group));
                for block in start..stop {
                    let bit = (block - group_start) as usize;
                    if self.pages[view.slot][bit / 8] & (1 << (bit % 8)) == 0 {
                        return Err(b"overlapping block release ranges");
                    }
                    self.pages[view.slot][bit / 8] &= !(1 << (bit % 8));
                }
                *delta += (stop - start) as i64;
                start = stop;
            }
        }
        if let Some((view, delta)) = active {
            self.finish_map(&view, delta)?;
        }
        Ok(())
    }
    pub(super) fn inode_allocated(&mut self, number: u32) -> Result<bool> {
        if number == 0 || number > self.volume.inodes {
            return Err(b"inode allocation query is out of bounds");
        }
        let group = (number - 1) / self.volume.inodes_per_group;
        let bit = ((number - 1) % self.volume.inodes_per_group) as usize;
        let bitmap = self.snapshot(group, true)?;
        Ok(bitmap[bit / 8] & (1 << (bit % 8)) != 0)
    }
    pub(super) fn change_directories(&mut self, number: u32, delta: i32) -> Result<()> {
        let group = (number - 1) / self.volume.inodes_per_group;
        self.descriptor(group)?;
        let slot = self.edit(1 + u64::from(group) / 64)?;
        let offset = (group as usize % 64) * 64;
        let count =
            i64::from(pair(&self.pages[slot][offset..offset + 64], 0x10, 0x30)) + i64::from(delta);
        let count = u32::try_from(count).map_err(|_| b"directory counter overflow" as &[u8])?;
        if count > self.volume.inodes_per_group {
            return Err(b"directory counter exceeds group inodes");
        }
        put16(&mut self.pages[slot], offset + 0x10, count as u16);
        put16(&mut self.pages[slot], offset + 0x30, (count >> 16) as u16);
        self.checksum_group(slot, offset, group);
        Ok(())
    }
    pub(super) fn trim_groups(&mut self) -> Result<u64> {
        let mut total = 0;
        for group in 0..self.groups() {
            let bitmap = self.snapshot(group, false)?;
            let layout = self.layout(group)?;
            let valid = (layout.end - layout.start) as usize;
            let mut first = 0;
            while first < valid {
                if bitmap[first / 8] & (1 << (first % 8)) != 0 {
                    first += 1;
                    continue;
                }
                let mut end = first + 1;
                while end < valid && bitmap[end / 8] & (1 << (end % 8)) == 0 {
                    end += 1;
                }
                self.poisoned = true;
                self.dev
                    .discard(layout.start + first as u64, (end - first) as u64)?;
                total += (end - first) as u64;
                first = end;
            }
        }
        self.dev.flush()?;
        self.poisoned = false;
        Ok(total)
    }
}
