//! Inline/one-level extent trees with checksummed external leaves.
use super::*;
const LEAF: usize = 340;
const MAX: usize = 4 * LEAF;
#[derive(Clone, Copy)]
struct Extent {
    logical: u32,
    length: u32,
    physical: u64,
}
const EMPTY: Extent = Extent {
    logical: 0,
    length: 0,
    physical: 0,
};
struct Tree {
    entries: [Extent; MAX],
    len: usize,
    nodes: [u64; 4],
    node_count: usize,
}
impl Tree {
    fn new() -> Self {
        Self {
            entries: [EMPTY; MAX],
            len: 0,
            nodes: [0; 4],
            node_count: 0,
        }
    }
    fn push(&mut self, e: Extent) -> Result<()> {
        if self.len == MAX {
            return Err(b"extent tree is full");
        }
        self.entries[self.len] = e;
        self.len += 1;
        Ok(())
    }
}
fn physical(e: &[u8]) -> u64 {
    u64::from(dword(e, 8)) | u64::from(word(e, 6)) << 32
}
fn encode(block: &mut [u8], at: usize, e: Extent) {
    put32(block, at, e.logical);
    put16(block, at + 4, e.length as u16);
    put16(block, at + 6, (e.physical >> 32) as u16);
    put32(block, at + 8, e.physical as u32);
}
fn header(block: &mut [u8], count: usize, max: usize, depth: u16) {
    put16(block, 0, 0xf30a);
    put16(block, 2, count as u16);
    put16(block, 4, max as u16);
    put16(block, 6, depth);
}
impl<D: Device> Filesystem<'_, D> {
    fn seed(&self, slot: usize, offset: usize, number: u32) -> u32 {
        crc32c(
            crc32c(self.volume.checksum_seed, &number.to_le_bytes()),
            &dword(&self.pages[slot], offset + 0x64).to_le_bytes(),
        )
    }
    fn cached_page(&mut self, address: u64, out: &mut [u8; PAGE]) -> Result<()> {
        if let Some(slot) = self.addresses[..self.used]
            .iter()
            .position(|&b| b == address)
        {
            out.copy_from_slice(&self.pages[slot]);
            Ok(())
        } else {
            self.dev.read_page(address, out)
        }
    }
    fn collect_leaf(&self, tree: &mut Tree, leaf: &[u8], max: usize) -> Result<()> {
        let count = usize::from(word(leaf, 2));
        if word(leaf, 0) != 0xf30a
            || usize::from(word(leaf, 4)) != max
            || word(leaf, 6) != 0
            || count > max
        {
            return Err(b"invalid writable extent leaf");
        }
        for raw in leaf[12..12 + count * 12].chunks_exact(12) {
            let e = Extent {
                logical: dword(raw, 0),
                length: u32::from(word(raw, 4)),
                physical: physical(raw),
            };
            let next = if tree.len == 0 {
                0
            } else {
                let prior = tree.entries[tree.len - 1];
                prior
                    .logical
                    .checked_add(prior.length)
                    .ok_or(b"extent logical overflow" as &[u8])?
            };
            if e.logical < next
                || e.length == 0
                || e.length > 0x8000
                || e.logical.checked_add(e.length).is_none()
                || e.physical == 0
                || e.physical
                    .checked_add(u64::from(e.length))
                    .is_none_or(|end| end > self.volume.blocks)
            {
                return Err(b"invalid writable extent");
            }
            tree.push(e)?;
        }
        Ok(())
    }
    fn collect_tree(&mut self, slot: usize, offset: usize, number: u32) -> Result<Tree> {
        let root: [u8; 60] = self.pages[slot][offset + 0x28..offset + 0x64]
            .try_into()
            .unwrap();
        let mut tree = Tree::new();
        let depth = word(&root, 6);
        if depth == 0 {
            self.collect_leaf(&mut tree, &root, 4)?;
            return Ok(tree);
        }
        let count = usize::from(word(&root, 2));
        if word(&root, 0) != 0xf30a
            || word(&root, 4) != 4
            || depth != 1
            || !(1..=4).contains(&count)
        {
            return Err(b"unsupported writable extent depth");
        }
        let seed = self.seed(slot, offset, number);
        let mut leaf = [0; PAGE];
        for index in 0..count {
            let at = 12 + index * 12;
            let key = dword(&root, at);
            let address = u64::from(dword(&root, at + 4)) | u64::from(word(&root, at + 8)) << 32;
            let next = if tree.len == 0 {
                0
            } else {
                let prior = tree.entries[tree.len - 1];
                prior
                    .logical
                    .checked_add(prior.length)
                    .ok_or(b"extent logical overflow" as &[u8])?
            };
            if key < next || word(&root, at + 10) != 0 || tree.nodes[..index].contains(&address) {
                return Err(b"invalid writable extent index");
            }
            self.check_data_range(address, 1)?;
            self.cached_page(address, &mut leaf)?;
            if crc32c(seed, &leaf[..PAGE - 4]) != dword(&leaf, PAGE - 4)
                || word(&leaf, 2) == 0
                || dword(&leaf, 12) != key
            {
                return Err(b"writable extent leaf checksum or index mismatch");
            }
            self.collect_leaf(&mut tree, &leaf, LEAF)?;
            tree.nodes[index] = address;
            tree.node_count += 1;
        }
        Ok(tree)
    }
    pub(super) fn validate_data(
        &mut self,
        slot: usize,
        offset: usize,
        number: u32,
        size: u64,
    ) -> Result<()> {
        self.validate_allocations(slot, offset, number, size, false)
    }
    pub(super) fn validate_orphan_data(
        &mut self,
        slot: usize,
        offset: usize,
        number: u32,
        size: u64,
    ) -> Result<()> {
        self.validate_allocations(slot, offset, number, size, true)
    }
    fn validate_allocations(
        &mut self,
        slot: usize,
        offset: usize,
        number: u32,
        size: u64,
        allow_tail: bool,
    ) -> Result<()> {
        let tree = self.collect_tree(slot, offset, number)?;
        let raw = &self.pages[slot][offset..offset + 256];
        let data_blocks = tree.entries[..tree.len]
            .iter()
            .map(|e| u64::from(e.length))
            .sum::<u64>();
        let sectors = u64::from(dword(raw, 0x1c)) | u64::from(word(raw, 0x74)) << 32;
        if dword(raw, 0x68) != 0
            || word(raw, 0x76) != 0
            || (!allow_tail
                && tree.entries[..tree.len].last().is_some_and(|e| {
                    u64::from(e.logical) + u64::from(e.length) > size.div_ceil(PAGE as u64)
                }))
            || (!allow_tail
                && word(raw, 0) & FILE_TYPE == DIRECTORY
                && data_blocks != size.div_ceil(PAGE as u64))
            || sectors != (data_blocks + tree.node_count as u64) * 8
        {
            return Err(b"unsupported writable inode accounting or attributes");
        }
        let mut order = [0_usize; MAX];
        for (index, entry) in order[..tree.len].iter_mut().enumerate() {
            *entry = index;
        }
        order[..tree.len].sort_unstable_by_key(|&index| tree.entries[index].physical);
        let mut end = 0;
        for &index in &order[..tree.len] {
            let e = tree.entries[index];
            if e.physical < end {
                return Err(b"overlapping writable extents");
            }
            end = e.physical + u64::from(e.length);
            if tree.nodes[..tree.node_count]
                .iter()
                .any(|&node| (e.physical..end).contains(&node))
            {
                return Err(b"file data overlaps its extent tree");
            }
        }
        self.check_data_ranges(order[..tree.len].iter().map(|&index| {
            let extent = tree.entries[index];
            (extent.physical, u64::from(extent.length))
        }))?;
        Ok(())
    }
    fn store_tree(
        &mut self,
        slot: usize,
        offset: usize,
        number: u32,
        tree: &mut Tree,
    ) -> Result<()> {
        let needed = if tree.len <= 4 {
            0
        } else {
            tree.len.div_ceil(LEAF)
        };
        if needed > 4 {
            return Err(b"extent tree exceeds root index capacity");
        }
        for index in needed..tree.node_count {
            self.release_range(tree.nodes[index], 1)?;
        }
        for index in tree.node_count..needed {
            tree.nodes[index] = self.allocate_block(0)?;
        }
        let mut root = [0; 60];
        header(
            &mut root,
            if needed == 0 { tree.len } else { needed },
            4,
            u16::from(needed != 0),
        );
        if needed == 0 {
            for (index, &e) in tree.entries[..tree.len].iter().enumerate() {
                encode(&mut root, 12 + index * 12, e);
            }
        } else {
            let seed = self.seed(slot, offset, number);
            let mut before = [0; PAGE];
            for index in 0..needed {
                let first = index * LEAF;
                let count = (tree.len - first).min(LEAF);
                let mut leaf = [0; PAGE];
                header(&mut leaf, count, LEAF, 0);
                for (position, &e) in tree.entries[first..first + count].iter().enumerate() {
                    encode(&mut leaf, 12 + position * 12, e);
                }
                let checksum = crc32c(seed, &leaf[..PAGE - 4]);
                put32(&mut leaf, PAGE - 4, checksum);
                self.cached_page(tree.nodes[index], &mut before)?;
                if leaf != before {
                    let target = self.edit(tree.nodes[index])?;
                    self.pages[target].copy_from_slice(&leaf);
                }
                let at = 12 + index * 12;
                put32(&mut root, at, tree.entries[first].logical);
                put32(&mut root, at + 4, tree.nodes[index] as u32);
                put16(&mut root, at + 8, (tree.nodes[index] >> 32) as u16);
            }
        }
        tree.node_count = needed;
        self.pages[slot][offset + 0x28..offset + 0x64].copy_from_slice(&root);
        let blocks = tree.entries[..tree.len]
            .iter()
            .map(|e| u64::from(e.length))
            .sum::<u64>()
            + needed as u64;
        let sectors = blocks
            .checked_mul(8)
            .filter(|&n| n < (1_u64 << 48))
            .ok_or(b"inode sector count overflow" as &[u8])?;
        put32(&mut self.pages[slot], offset + 0x1c, sectors as u32);
        put16(&mut self.pages[slot], offset + 0x74, (sectors >> 32) as u16);
        if sectors > u64::from(u32::MAX) {
            let sb = self.edit(0)?;
            let flags = dword(&self.pages[sb], 1024 + 0x64);
            put32(&mut self.pages[sb], 1024 + 0x64, flags | 8);
            super_checksum(&mut self.pages[sb]);
        }
        Ok(())
    }
    pub(super) fn append_extent(
        &mut self,
        slot: usize,
        offset: usize,
        number: u32,
        logical: u32,
        physical: u64,
    ) -> Result<()> {
        let mut tree = self.collect_tree(slot, offset, number)?;
        let at = tree.entries[..tree.len].partition_point(|e| e.logical < logical);
        if at > 0 && tree.entries[at - 1].logical + tree.entries[at - 1].length > logical
            || at < tree.len && tree.entries[at].logical == logical
        {
            return Err(b"logical block is already allocated");
        }
        if at > 0
            && tree.entries[at - 1].logical + tree.entries[at - 1].length == logical
            && tree.entries[at - 1].physical + u64::from(tree.entries[at - 1].length) == physical
            && tree.entries[at - 1].length < 0x8000
        {
            tree.entries[at - 1].length += 1;
        } else if at < tree.len
            && logical.checked_add(1) == Some(tree.entries[at].logical)
            && physical + 1 == tree.entries[at].physical
            && tree.entries[at].length < 0x8000
        {
            tree.entries[at].logical = logical;
            tree.entries[at].physical = physical;
            tree.entries[at].length += 1;
        } else {
            tree.push(EMPTY)?;
            tree.entries.copy_within(at..tree.len - 1, at + 1);
            tree.entries[at] = Extent {
                logical,
                length: 1,
                physical,
            };
        }
        // Joining both neighbors avoids wasting extent slots when filling a hole.
        let mut index = 1;
        while index < tree.len {
            let left = tree.entries[index - 1];
            let right = tree.entries[index];
            if left.logical + left.length == right.logical
                && left.physical + u64::from(left.length) == right.physical
                && left.length + right.length <= 0x8000
            {
                tree.entries[index - 1].length += right.length;
                tree.entries.copy_within(index + 1..tree.len, index);
                tree.len -= 1;
            } else {
                index += 1;
            }
        }
        self.store_tree(slot, offset, number, &mut tree)
    }
    fn cut_tree(
        &mut self,
        slot: usize,
        offset: usize,
        number: u32,
        tree: &mut Tree,
        keep: u32,
    ) -> Result<()> {
        let mut released = [(0_u64, 0_u64); MAX];
        let mut releases = 0;
        let mut retained = 0;
        for index in 0..tree.len {
            let mut extent = tree.entries[index];
            let take = keep.saturating_sub(extent.logical).min(extent.length);
            if take < extent.length {
                released[releases] = (
                    extent.physical + u64::from(take),
                    u64::from(extent.length - take),
                );
                releases += 1;
            }
            if take > 0 {
                extent.length = take;
                tree.entries[retained] = extent;
                retained += 1;
            }
        }
        released[..releases].sort_unstable_by_key(|range| range.0);
        self.release_ranges(released[..releases].iter().copied())?;
        tree.len = retained;
        self.store_tree(slot, offset, number, tree)
    }
    /// Free a suffix from one physical group. Orphan tracking keeps the desired
    /// final size durable while subsequent transactions release the remaining tail.
    pub(super) fn trim_orphan_batch(
        &mut self,
        slot: usize,
        offset: usize,
        number: u32,
        keep: u32,
    ) -> Result<bool> {
        let mut tree = self.collect_tree(slot, offset, number)?;
        if tree.len == 0 {
            return Ok(false);
        }
        let last = tree.entries[tree.len - 1];
        let end = last
            .logical
            .checked_add(last.length)
            .ok_or(b"orphan extent overflow" as &[u8])?;
        if end <= keep {
            return Ok(false);
        }
        let per = u64::from(self.volume.blocks_per_group);
        let group = (last.physical + u64::from(last.length) - 1) / per;
        let mut cutoff = end;
        for extent in tree.entries[..tree.len].iter().rev() {
            let extent_end = extent
                .logical
                .checked_add(extent.length)
                .ok_or(b"orphan extent overflow" as &[u8])?;
            if extent_end <= keep || (extent.physical + u64::from(extent.length) - 1) / per != group
            {
                break;
            }
            let take = keep.saturating_sub(extent.logical).min(extent.length);
            let physical_cut = (extent.physical + u64::from(take)).max(group * per);
            cutoff = extent.logical + (physical_cut - extent.physical) as u32;
            if physical_cut > extent.physical {
                break;
            }
        }
        if cutoff >= end {
            return Err(b"orphan cleanup made no progress");
        }
        self.cut_tree(slot, offset, number, &mut tree, cutoff)?;
        Ok(true)
    }
    pub(super) fn file_address(&mut self, inode: &Inode, logical: u32) -> Result<u64> {
        let addresses = &self.addresses[..self.used];
        let pages = &self.pages;
        let device = &mut self.dev;
        self.volume
            .file_block_address_read(inode, logical, &mut [0; PAGE], &mut |lba, sector| {
                if let Some(slot) = addresses.iter().position(|&block| block == lba / 8) {
                    let start = lba as usize % 8 * 512;
                    sector.copy_from_slice(&pages[slot][start..start + 512]);
                    Ok(())
                } else {
                    device.read_sector(lba, sector)
                }
            })
    }
    pub(super) fn mapped_block(
        &mut self,
        slot: usize,
        offset: usize,
        number: u32,
        logical: u32,
    ) -> Result<u64> {
        let raw = &self.pages[slot][offset..offset + 256];
        let inode = Inode {
            mode: word(raw, 0) & FILE_TYPE,
            size: u64::from(dword(raw, 4)) | u64::from(dword(raw, 0x6c)) << 32,
            checksum_seed: self.seed(slot, offset, number),
            extents: raw[0x28..0x64].try_into().unwrap(),
        };
        self.file_address(&inode, logical)
    }
    pub(super) fn set_size(&mut self, slot: usize, offset: usize, size: u64) -> Result<()> {
        put32(&mut self.pages[slot], offset + 4, size as u32);
        put32(&mut self.pages[slot], offset + 0x6c, (size >> 32) as u32);
        if size > 0x7fff_ffff {
            let sb = self.edit(0)?;
            let flags = dword(&self.pages[sb], 1024 + 0x64);
            put32(&mut self.pages[sb], 1024 + 0x64, flags | 2);
            super_checksum(&mut self.pages[sb]);
        }
        Ok(())
    }
    /// Clear the retained physical tail before exposing bytes past an old EOF.
    /// Holes have no backing page and already read as zero.
    pub(super) fn zero_tail(
        &mut self,
        slot: usize,
        offset: usize,
        number: u32,
        size: u64,
    ) -> Result<()> {
        if size % PAGE as u64 == 0 {
            return Ok(());
        }
        match self.mapped_block(slot, offset, number, (size / PAGE as u64) as u32) {
            Ok(address) => {
                let page = self.edit(address)?;
                self.pages[page][size as usize % PAGE..].fill(0);
                Ok(())
            }
            Err(error) if error == HOLE => Ok(()),
            Err(error) => Err(error),
        }
    }
}
