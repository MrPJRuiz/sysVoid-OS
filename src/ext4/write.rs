//! Synchronous journaled mutations for the supported ext4 format.
//! The mutable device borrow serializes allocation, checkpoint, and discard.
use super::*;
use crate::jbd2;

pub const PAGE: usize = 4096;
const SLOTS: usize = 8;
const NOT_FOUND: &[u8] = b"ext4 path entry is missing";

/// An exclusively owned partition. Implementations must honor flush ordering;
/// no other filesystem instance or external writer may mutate the same media.
pub trait Device {
    fn sectors(&self) -> u64;
    fn read_sector(&mut self, lba: u64, out: &mut [u8; 512]) -> Result<()>;
    fn write_page(&mut self, block: u64, data: &[u8; PAGE]) -> Result<()>;
    fn flush(&mut self) -> Result<()>;
    fn supports_discard(&self) -> bool {
        false
    }
    fn discard(&mut self, _first: u64, _count: u64) -> Result<()> {
        Err(b"discard is unsupported")
    }
    fn read_page(&mut self, block: u64, out: &mut [u8; PAGE]) -> Result<()> {
        for (index, sector) in out.as_chunks_mut::<512>().0.iter_mut().enumerate() {
            self.read_sector(block * 8 + index as u64, sector)?;
        }
        Ok(())
    }
}

pub struct Filesystem<'a, D: Device> {
    dev: &'a mut D,
    volume: Volume,
    journal: Inode,
    header: [u8; PAGE],
    addresses: [u64; SLOTS],
    pages: [[u8; PAGE]; SLOTS],
    used: usize,
    poisoned: bool,
}

fn put16(b: &mut [u8], at: usize, value: u16) {
    b[at..at + 2].copy_from_slice(&value.to_le_bytes());
}
fn put32(b: &mut [u8], at: usize, value: u32) {
    b[at..at + 4].copy_from_slice(&value.to_le_bytes());
}
fn be(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes(b[at..at + 4].try_into().unwrap())
}
fn journal_checksum(header: &mut [u8; PAGE]) {
    header[0xfc..0x100].fill(0);
    let checksum = crc32c(!0, &header[..1024]);
    header[0xfc..0x100].copy_from_slice(&checksum.to_be_bytes());
}
fn super_checksum(page: &mut [u8; PAGE]) {
    let checksum = crc32c(!0, &page[1024..2044]);
    put32(page, 2044, checksum);
}

impl<'a, D: Device> Filesystem<'a, D> {
    pub fn open(dev: &'a mut D) -> Result<Self> {
        let sectors = dev.sectors();
        if sectors < 16 {
            return Err(b"device is too small");
        }
        let mut sb = [0; PAGE];
        dev.read_page(0, &mut sb)?;
        let dirty = dword(&sb, 1024 + 0x60) & 4 != 0;
        let volume = Volume::read(
            Partition {
                first: 0,
                last: sectors - 1,
            },
            dirty,
            &mut |lba, sector| dev.read_sector(lba, sector),
        )?;
        // Limit mutations until multi-group accounting and lazy bitmap initialization are supported.
        if volume.blocks > u64::from(volume.blocks_per_group)
            || volume.inodes != volume.inodes_per_group
            || volume.blocks_per_group % 8 != 0
            || dword(&sb, 1024 + 0x48) != 0
            || dword(&sb, 1024 + 0x5c) & 4 == 0
            || dword(&sb, 1024 + 0xe0) != 8
        {
            return Err(
                b"mutation requires one fully initialized block group and an internal journal",
            );
        }
        let journal = volume.inode(8, &mut sb, &mut |lba, out| dev.read_sector(lba, out))?;
        if journal.mode != REGULAR
            || journal.size < 12 * PAGE as u64
            || !journal.size.is_multiple_of(PAGE as u64)
        {
            return Err(b"unsupported mutation journal");
        }
        let mut fs = Self {
            dev,
            volume,
            journal,
            header: [0; PAGE],
            addresses: [0; SLOTS],
            pages: [[0; PAGE]; SLOTS],
            used: 0,
            poisoned: false,
        };
        let block = fs.journal_block(0)?;
        fs.dev.read_page(block, &mut fs.header)?;
        if be(&fs.header, 0) != 0xc03b3998
            || be(&fs.header, 4) != 4
            || be(&fs.header, 12) != PAGE as u32
            || u64::from(be(&fs.header, 16)) != fs.journal.size / PAGE as u64
            || be(&fs.header, 20) != 1
            || be(&fs.header, 32) != 0
            || fs.header[48..64] != fs.volume.uuid
            || be(&fs.header, 64) != 1
        {
            return Err(b"invalid mutation journal geometry");
        }
        if be(&fs.header, 28) != 0 && !dirty {
            return Err(b"active journal on a clean filesystem");
        }
        if dirty {
            fs.recover()?;
        } else {
            fs.maps()?;
            fs.used = 0;
            let flags = be(&fs.header, 40);
            if !matches!(flags, 0 | 1 | 2 | 3 | 0x12 | 0x13)
                || be(&fs.header, 36) != 0
                || be(&fs.header, 44) != 0
            {
                return Err(b"unsupported mutation journal features");
            }
            if flags & 0x10 != 0 {
                let expected = be(&fs.header, 0xfc);
                let mut copy = fs.header;
                journal_checksum(&mut copy);
                if be(&copy, 0xfc) != expected {
                    return Err(b"mutation journal checksum mismatch");
                }
            }
            // Change the format only while the old journal and filesystem are clean.
            fs.header[40..44].copy_from_slice(&0x12_u32.to_be_bytes());
            fs.header[80] = 4;
            journal_checksum(&mut fs.header);
            fs.dev.write_page(block, &fs.header)?;
            fs.dev.flush()?;
        }
        Ok(fs)
    }

    fn journal_block(&self, logical: u32) -> Result<u64> {
        self.volume.file_block_address(&self.journal, logical)
    }
    fn is_journal(&self, block: u64) -> bool {
        self.journal.extents[12..12 + usize::from(word(&self.journal.extents, 2)).min(4) * 12]
            .chunks_exact(12)
            .any(|e| {
                let first = u64::from(dword(e, 8)) | u64::from(word(e, 6)) << 32;
                (first..first + u64::from(word(e, 4))).contains(&block)
            })
    }
    fn dirty_marker(&mut self, dirty: bool) -> Result<()> {
        let mut page = [0; PAGE];
        self.dev.read_page(0, &mut page)?;
        if crc32c(!0, &page[1024..2044]) != dword(&page, 2044) {
            return Err(b"changed superblock checksum");
        }
        put32(&mut page, 1024 + 0x60, if dirty { 0xc6 } else { 0xc2 });
        super_checksum(&mut page);
        self.dev.write_page(0, &page)?;
        self.dev.flush()
    }
    fn retire(&mut self, sequence: u32) -> Result<()> {
        self.header[24..28].copy_from_slice(&sequence.to_be_bytes());
        self.header[28..32].fill(0);
        journal_checksum(&mut self.header);
        self.dev.write_page(self.journal_block(0)?, &self.header)?;
        self.dev.flush()?;
        self.dirty_marker(false)
    }
    fn recover(&mut self) -> Result<()> {
        let mut validated = self.header;
        journal_checksum(&mut validated);
        if be(&validated, 0xfc) != be(&self.header, 0xfc)
            || be(&self.header, 40) != 0x12
            || be(&self.header, 36) != 0
            || be(&self.header, 44) != 0
            || self.header[80] != 4
        {
            return Err(b"invalid recovery journal checksum or features");
        }
        if be(&self.header, 28) == 0 {
            let expected = be(&self.header, 0xfc);
            let mut copy = self.header;
            journal_checksum(&mut copy);
            if expected != be(&copy, 0xfc) || be(&self.header, 40) != 0x12 {
                return Err(b"invalid empty recovery journal");
            }
            return self.dirty_marker(false);
        }
        if be(&self.header, 28) != 1 {
            return Err(b"unsupported mutation recovery cursor");
        }
        let mut descriptor = [0; PAGE];
        self.dev
            .read_page(self.journal_block(1)?, &mut descriptor)?;
        if descriptor.iter().all(|&byte| byte == 0) {
            return self.retire(be(&self.header, 24));
        }
        let mut at = 12;
        let mut count = 0;
        loop {
            if count == SLOTS || at + 16 > PAGE - 4 {
                return Err(b"mutation recovery exceeds transaction limit");
            }
            let target = u64::from(be(&descriptor, at)) | u64::from(be(&descriptor, at + 8)) << 32;
            if target >= self.volume.blocks
                || self.is_journal(target)
                || self.addresses[..count].contains(&target)
            {
                return Err(b"unsafe mutation recovery target");
            }
            self.addresses[count] = target;
            count += 1;
            let flags = be(&descriptor, at + 4);
            at += 16;
            if flags & 2 == 0 {
                at += 16;
            }
            if flags & 8 != 0 {
                break;
            }
        }
        for i in 0..count {
            self.dev.read_page(self.addresses[i], &mut self.pages[i])?;
        }
        let mut recovered = [[0; PAGE]; SLOTS];
        recovered[..count].copy_from_slice(&self.pages[..count]);
        let volume = &self.volume;
        let journal = &self.journal;
        let device = &mut self.dev;
        let result = jbd2::recover_blocks(
            &self.addresses[..count],
            self.journal.size / PAGE as u64,
            &self.volume.uuid,
            &mut recovered[..count],
            |logical, out| device.read_page(volume.file_block_address(journal, logical)?, out),
        )?;
        match result {
            jbd2::Replay::Committed(next) => {
                for i in 0..count {
                    self.dev.write_page(self.addresses[i], &recovered[i])?;
                }
                self.dev.flush()?;
                self.retire(next)
            }
            jbd2::Replay::Uncommitted => self.retire(be(&self.header, 24)),
            #[cfg(feature = "ext4-journal-retire-self-test")]
            jbd2::Replay::Empty => Err(b"unexpected empty mutation replay"),
        }
    }
    fn begin(&mut self) -> Result<()> {
        if self.poisoned {
            return Err(b"filesystem requires recovery after an I/O error");
        }
        self.used = 0;
        Ok(())
    }
    fn edit(&mut self, block: u64) -> Result<usize> {
        if block >= self.volume.blocks || self.is_journal(block) {
            return Err(b"unsafe mutation target");
        }
        if let Some(slot) = self.addresses[..self.used].iter().position(|&v| v == block) {
            return Ok(slot);
        }
        if self.used == SLOTS {
            return Err(b"transaction is too large");
        }
        let slot = self.used;
        self.dev.read_page(block, &mut self.pages[slot])?;
        self.addresses[slot] = block;
        self.used += 1;
        Ok(slot)
    }
    fn commit(&mut self) -> Result<()> {
        if self.used == 0 {
            return Ok(());
        }
        self.poisoned = true;
        let result = self.commit_inner();
        if result.is_ok() {
            self.poisoned = false;
            self.used = 0;
        }
        result
    }
    fn commit_inner(&mut self) -> Result<()> {
        let sequence = be(&self.header, 24);
        // Remove stale descriptor, commit, and terminator before advertising a new log.
        let zeros = [0; PAGE];
        for logical in [1, self.used as u32 + 2, self.used as u32 + 3] {
            self.dev.write_page(self.journal_block(logical)?, &zeros)?;
        }
        self.dev.flush()?;
        self.dirty_marker(true)?;
        self.header[28..32].copy_from_slice(&1_u32.to_be_bytes());
        journal_checksum(&mut self.header);
        self.dev.write_page(self.journal_block(0)?, &self.header)?;
        self.dev.flush()?;
        for i in 0..self.used {
            if self.addresses[i] == 0 {
                put32(&mut self.pages[i], 1024 + 0x60, 0xc6);
                super_checksum(&mut self.pages[i]);
            }
        }
        let mut stored = [[0; PAGE]; SLOTS];
        let mut descriptor = [0; PAGE];
        let mut commit = [0; PAGE];
        jbd2::encode_transaction(
            &self.volume.uuid,
            sequence,
            &self.addresses[..self.used],
            &self.pages[..self.used],
            &mut stored[..self.used],
            &mut descriptor,
            &mut commit,
        )?;
        self.dev.write_page(self.journal_block(1)?, &descriptor)?;
        for i in 0..self.used {
            self.dev
                .write_page(self.journal_block(i as u32 + 2)?, &stored[i])?;
        }
        self.dev.flush()?;
        self.dev
            .write_page(self.journal_block(self.used as u32 + 2)?, &commit)?;
        self.dev.flush()?;
        for i in 0..self.used {
            self.dev.write_page(self.addresses[i], &self.pages[i])?;
        }
        self.dev.flush()?;
        self.retire(sequence.wrapping_add(1))
    }
}

impl<D: Device> Filesystem<'_, D> {
    fn inode_location(&mut self, number: u32) -> Result<(usize, usize)> {
        if number == 0 || number > self.volume.inodes {
            return Err(b"inode out of range");
        }
        let mut descriptor_page = [0; PAGE];
        let desc = self
            .volume
            .group_descriptor(0, &mut descriptor_page, &mut |lba, out| {
                self.dev.read_sector(lba, out)
            })?;
        let table = u64::from(dword(desc, 8)) | u64::from(dword(desc, 0x28)) << 32;
        let offset = u64::from(number - 1) * 256;
        Ok((
            self.edit(table + offset / PAGE as u64)?,
            offset as usize % PAGE,
        ))
    }
    fn inode_checksum(&mut self, slot: usize, offset: usize, number: u32) {
        let inode = &mut self.pages[slot][offset..offset + 256];
        let seed = crc32c(
            crc32c(self.volume.checksum_seed, &number.to_le_bytes()),
            &dword(inode, 0x64).to_le_bytes(),
        );
        inode[0x7c..0x7e].fill(0);
        let high = word(inode, 0x80) >= 4;
        if high {
            inode[0x82..0x84].fill(0);
        }
        let checksum = crc32c(seed, inode);
        put16(inode, 0x7c, checksum as u16);
        if high {
            put16(inode, 0x82, (checksum >> 16) as u16);
        }
    }
    fn resolve(&mut self, path: &[u8]) -> Result<(u32, Inode)> {
        let mut scratch = [0; PAGE];
        if path.is_empty() {
            return Ok((
                2,
                self.volume.inode(2, &mut scratch, &mut |lba, out| {
                    self.dev.read_sector(lba, out)
                })?,
            ));
        }
        self.volume.resolve(path, &mut scratch, &mut |lba, out| {
            self.dev.read_sector(lba, out)
        })
    }
    fn parent<'p>(&mut self, path: &'p [u8]) -> Result<(u32, Inode, &'p [u8])> {
        if path.is_empty()
            || path.len() > 1024
            || path.iter().filter(|&&byte| byte == b'/').count() >= 16
        {
            return Err(b"invalid mutation path");
        }
        let split = path.iter().rposition(|&b| b == b'/');
        let (prefix, name) = if let Some(at) = split {
            (&path[..at], &path[at + 1..])
        } else {
            (&b""[..], path)
        };
        if name.is_empty()
            || name.len() > 255
            || name == b"."
            || name == b".."
            || name.contains(&0)
            || path.first() == Some(&b'/')
        {
            return Err(b"invalid mutation name");
        }
        let (number, inode) = self.resolve(prefix)?;
        if inode.mode != DIRECTORY {
            return Err(b"parent is not a directory");
        }
        Ok((number, inode, name))
    }
    fn metadata_block(&mut self, block: u64) -> Result<bool> {
        let group = self.edit(1)?;
        let desc = &self.pages[group];
        let bitmap = u64::from(dword(desc, 0)) | u64::from(dword(desc, 0x20)) << 32;
        let inodemap = u64::from(dword(desc, 4)) | u64::from(dword(desc, 0x24)) << 32;
        let table = u64::from(dword(desc, 8)) | u64::from(dword(desc, 0x28)) << 32;
        let length = u64::from(self.volume.inodes_per_group) * 256 / PAGE as u64;
        if table < 2
            || table
                .checked_add(length)
                .is_none_or(|end| end > self.volume.blocks)
            || (table..table + length).contains(&bitmap)
            || (table..table + length).contains(&inodemap)
        {
            return Err(b"invalid inode table allocation geometry");
        }
        Ok(block < 2
            || block == bitmap
            || block == inodemap
            || (table..table + length).contains(&block)
            || self.is_journal(block))
    }
    fn validate_data(&mut self, slot: usize, ino: usize, size: u64) -> Result<()> {
        let (bitmap, _) = self.maps()?;
        let raw = &self.pages[slot][ino..ino + 256];
        if dword(raw, 0x68) != 0
            || word(raw, 0x76) != 0
            || word(raw, 0x74) != 0
            || dword(raw, 0x6c) != 0
            || u64::from(dword(raw, 0x1c)) != size.div_ceil(PAGE as u64) * 8
        {
            return Err(b"unsupported writable inode accounting or attributes");
        }
        let count = word(raw, 0x2a) as usize;
        if count > 4 {
            return Err(b"unsupported writable extent tree");
        }
        let extents: [u8; 60] = raw[0x28..0x64].try_into().unwrap();
        let mut next_logical = 0_u32;
        for i in 0..count {
            let a = &extents[12 + i * 12..24 + i * 12];
            let start = u64::from(dword(a, 8)) | u64::from(word(a, 6)) << 32;
            let length = u32::from(word(a, 4));
            if dword(a, 0) != next_logical || length == 0 || length > 0x8000 {
                return Err(b"writable extents must be dense and initialized");
            }
            next_logical = next_logical
                .checked_add(length)
                .ok_or(b"extent size overflow" as &[u8])?;
            let end = start + u64::from(length);
            for j in 0..i {
                let b = &extents[12 + j * 12..24 + j * 12];
                let prior = u64::from(dword(b, 8)) | u64::from(word(b, 6)) << 32;
                if start < prior + u64::from(word(b, 4)) && prior < end {
                    return Err(b"overlapping writable extents");
                }
            }
        }
        if u64::from(next_logical) != size.div_ceil(PAGE as u64) {
            return Err(b"extent coverage disagrees with file size");
        }
        for logical in 0..size.div_ceil(PAGE as u64) {
            let block = self.raw_block(&self.pages[slot][ino..ino + 256], logical as u32)?;
            if self.metadata_block(block)?
                || self.pages[bitmap][block as usize / 8] & (1 << (block % 8)) == 0
            {
                return Err(b"file data overlaps metadata or unallocated space");
            }
        }
        Ok(())
    }
    fn maps(&mut self) -> Result<(usize, usize)> {
        let mut scratch = [0; PAGE];
        self.volume
            .group_descriptor(0, &mut scratch, &mut |lba, out| {
                self.dev.read_sector(lba, out)
            })?;
        let d = self.edit(1)?;
        let s = self.edit(0)?;
        if word(&self.pages[d], 0x12) & 3 != 0 {
            return Err(b"uninitialized allocation bitmap");
        }
        let blockmap =
            u64::from(dword(&self.pages[d], 0)) | u64::from(dword(&self.pages[d], 0x20)) << 32;
        let inodemap =
            u64::from(dword(&self.pages[d], 4)) | u64::from(dword(&self.pages[d], 0x24)) << 32;
        if blockmap < 2 || inodemap < 2 || blockmap == inodemap {
            return Err(b"invalid allocation bitmap location");
        }
        let b = self.edit(blockmap)?;
        let i = self.edit(inodemap)?;
        let expected =
            |page: &[u8], lo, hi| u32::from(word(page, lo)) | u32::from(word(page, hi)) << 16;
        if crc32c(
            self.volume.checksum_seed,
            &self.pages[b][..self.volume.blocks_per_group as usize / 8],
        ) != expected(&self.pages[d], 0x18, 0x38)
            || crc32c(
                self.volume.checksum_seed,
                &self.pages[i][..self.volume.inodes_per_group as usize / 8],
            ) != expected(&self.pages[d], 0x1a, 0x3a)
        {
            return Err(b"allocation bitmap checksum mismatch");
        }
        let freeblocks = (0..self.volume.blocks as usize)
            .filter(|&bit| self.pages[b][bit / 8] & (1 << (bit % 8)) == 0)
            .count() as u32;
        let freeinodes = (0..self.volume.inodes as usize)
            .filter(|&bit| self.pages[i][bit / 8] & (1 << (bit % 8)) == 0)
            .count() as u32;
        if freeblocks != expected(&self.pages[d], 0xc, 0x2c)
            || freeinodes != expected(&self.pages[d], 0xe, 0x2e)
            || u64::from(freeblocks)
                != u64::from(dword(&self.pages[s], 1024 + 0xc))
                    | u64::from(dword(&self.pages[s], 1024 + 0x158)) << 32
            || freeinodes != dword(&self.pages[s], 1024 + 0x10)
        {
            return Err(b"allocation counters disagree with bitmaps");
        }
        for block in 0..self.volume.blocks {
            if self.pages[b][block as usize / 8] & (1 << (block % 8)) == 0
                && self.metadata_block(block)?
            {
                return Err(b"reserved metadata block is marked free");
            }
        }
        let first = dword(&self.pages[s], 1024 + 0x54).max(11);
        if first > self.volume.inodes {
            return Err(b"invalid first allocatable inode");
        }
        for number in 1..first {
            let bit = number as usize - 1;
            if self.pages[i][bit / 8] & (1 << (bit % 8)) == 0 {
                return Err(b"reserved inode is marked free");
            }
        }
        Ok((b, i))
    }
    fn map_change(&mut self, inode: bool, bit: usize, allocate: bool) -> Result<()> {
        let (blocks, inodes) = self.maps()?;
        let map = if inode { inodes } else { blocks };
        let limit = if inode {
            self.volume.inodes as usize
        } else {
            self.volume.blocks as usize
        };
        if bit >= limit || (self.pages[map][bit / 8] & (1 << (bit % 8)) != 0) == allocate {
            return Err(b"invalid allocation transition");
        }
        self.pages[map][bit / 8] ^= 1 << (bit % 8);
        let d = self.edit(1)?;
        let s = self.edit(0)?;
        let (lo, hi, sb, checksum_lo, checksum_hi) = if inode {
            (0xe, 0x2e, 0x10, 0x1a, 0x3a)
        } else {
            (0xc, 0x2c, 0xc, 0x18, 0x38)
        };
        let count = u32::from(word(&self.pages[d], lo)) | u32::from(word(&self.pages[d], hi)) << 16;
        let count = if allocate {
            count.checked_sub(1)
        } else {
            count.checked_add(1)
        }
        .ok_or(b"allocation counter overflow" as &[u8])?;
        put16(&mut self.pages[d], lo, count as u16);
        put16(&mut self.pages[d], hi, (count >> 16) as u16);
        put32(&mut self.pages[s], 1024 + sb, count);
        if !inode {
            put32(&mut self.pages[s], 1024 + 0x158, 0);
        }
        if inode && allocate {
            let unused =
                u32::from(word(&self.pages[d], 0x1c)) | u32::from(word(&self.pages[d], 0x32)) << 16;
            let unused = unused.min(self.volume.inodes - bit as u32 - 1);
            put16(&mut self.pages[d], 0x1c, unused as u16);
            put16(&mut self.pages[d], 0x32, (unused >> 16) as u16);
        }
        let checksum = crc32c(
            self.volume.checksum_seed,
            &self.pages[map][..if inode {
                self.volume.inodes_per_group as usize / 8
            } else {
                self.volume.blocks_per_group as usize / 8
            }],
        );
        put16(&mut self.pages[d], checksum_lo, checksum as u16);
        put16(&mut self.pages[d], checksum_hi, (checksum >> 16) as u16);
        self.group_checksum(d);
        super_checksum(&mut self.pages[s]);
        Ok(())
    }
    fn group_checksum(&mut self, slot: usize) {
        put16(&mut self.pages[slot], 0x1e, 0);
        let checksum = crc32c(
            crc32c(self.volume.checksum_seed, &0_u32.to_le_bytes()),
            &self.pages[slot][..64],
        );
        put16(&mut self.pages[slot], 0x1e, checksum as u16);
    }
    fn allocate_block(&mut self, preferred: u64) -> Result<u64> {
        let (map, _) = self.maps()?;
        let free = |block: usize| self.pages[map][block / 8] & (1 << (block % 8)) == 0;
        let block = if preferred >= 2 && preferred < self.volume.blocks && free(preferred as usize)
        {
            preferred as usize
        } else {
            (2..self.volume.blocks as usize)
                .find(|&b| free(b))
                .ok_or(b"no space left on device" as &[u8])?
        };
        if self.is_journal(block as u64) {
            return Err(b"journal block is incorrectly marked free");
        }
        self.map_change(false, block, true)?;
        Ok(block as u64)
    }
    fn raw_block(&self, raw: &[u8], logical: u32) -> Result<u64> {
        self.volume.file_block_address(
            &Inode {
                mode: word(raw, 0) & FILE_TYPE,
                size: u64::from(dword(raw, 4)),
                checksum_seed: 0,
                extents: raw[0x28..0x64].try_into().unwrap(),
            },
            logical,
        )
    }
    fn append_extent(
        &mut self,
        slot: usize,
        offset: usize,
        logical: u32,
        physical: u64,
    ) -> Result<()> {
        let raw = &mut self.pages[slot][offset..offset + 256];
        let count = word(raw, 0x2a) as usize;
        if count > 4 || word(raw, 0x2e) != 0 {
            return Err(b"unsupported writable extent tree");
        }
        if count > 0 {
            let at = 0x34 + (count - 1) * 12;
            let first = dword(raw, at);
            let len = word(raw, at + 4);
            let disk = u64::from(dword(raw, at + 8)) | u64::from(word(raw, at + 6)) << 32;
            if first + u32::from(len) == logical
                && disk + u64::from(len) == physical
                && len < 0x8000
            {
                put16(raw, at + 4, len + 1);
                return Ok(());
            }
        }
        if count == 4 {
            return Err(b"file requires an external extent tree");
        }
        let at = 0x34 + count * 12;
        put32(raw, at, logical);
        put16(raw, at + 4, 1);
        put16(raw, at + 6, (physical >> 32) as u16);
        put32(raw, at + 8, physical as u32);
        put16(raw, 0x2a, count as u16 + 1);
        Ok(())
    }
    pub fn len(&mut self, path: &[u8]) -> Result<u64> {
        if self.poisoned {
            return Err(b"filesystem requires recovery after an I/O error");
        }
        Ok(self.resolve(path)?.1.size)
    }
    pub fn read(&mut self, path: &[u8], offset: u64, out: &mut [u8]) -> Result<usize> {
        if self.poisoned {
            return Err(b"filesystem requires recovery after an I/O error");
        }
        let (_, inode) = self.resolve(path)?;
        if inode.mode != REGULAR {
            return Err(b"not a regular file");
        }
        let len = out.len().min(inode.size.saturating_sub(offset) as usize);
        let mut done = 0;
        let mut page = [0; PAGE];
        while done < len {
            let at = offset + done as u64;
            let block = self
                .volume
                .file_block_address(&inode, (at / PAGE as u64) as u32)?;
            self.dev.read_page(block, &mut page)?;
            let start = at as usize % PAGE;
            let n = (PAGE - start).min(len - done);
            out[done..done + n].copy_from_slice(&page[start..start + n]);
            done += n;
        }
        Ok(done)
    }
    pub fn write_at(&mut self, path: &[u8], offset: u64, data: &[u8], now: u32) -> Result<usize> {
        self.begin()?;
        if data.len() > PAGE {
            return Err(b"write exceeds transaction chunk size");
        }
        let (number, inode) = self.resolve(path)?;
        if inode.mode != REGULAR || number < 11 {
            return Err(b"not a writable regular file");
        }
        if offset > inode.size {
            return Err(b"sparse writes are unsupported");
        }
        let end = offset
            .checked_add(data.len() as u64)
            .ok_or(b"file size overflow" as &[u8])?;
        if end > u64::from(u32::MAX) {
            return Err(b"file is too large");
        }
        if data.is_empty() {
            return Ok(0);
        }
        let (slot, ino) = self.inode_location(number)?;
        self.validate_data(slot, ino, inode.size)?;
        let mut done = 0;
        while done < data.len() {
            let at = offset + done as u64;
            let logical = (at / PAGE as u64) as u32;
            let start = at as usize % PAGE;
            let existing = u64::from(logical) < inode.size.div_ceil(PAGE as u64);
            let block = if existing {
                self.raw_block(&self.pages[slot][ino..ino + 256], logical)?
            } else {
                let preferred = if logical == 0 {
                    0
                } else {
                    self.raw_block(&self.pages[slot][ino..ino + 256], logical - 1)? + 1
                };
                let block = self.allocate_block(preferred)?;
                self.append_extent(slot, ino, logical, block)?;
                let sectors = dword(&self.pages[slot], ino + 0x1c)
                    .checked_add(8)
                    .ok_or(b"file block count overflow" as &[u8])?;
                put32(&mut self.pages[slot], ino + 0x1c, sectors);
                block
            };
            let page = self.edit(block)?;
            if !existing {
                self.pages[page].fill(0);
            }
            let n = (PAGE - start).min(data.len() - done);
            self.pages[page][start..start + n].copy_from_slice(&data[done..done + n]);
            done += n;
        }
        put32(&mut self.pages[slot], ino + 4, end.max(inode.size) as u32);
        put32(&mut self.pages[slot], ino + 0xc, now);
        put32(&mut self.pages[slot], ino + 0x10, now);
        self.inode_checksum(slot, ino, number);
        self.commit()?;
        Ok(done)
    }
}

impl<D: Device> Filesystem<'_, D> {
    fn find_entry(&mut self, dir: &Inode, name: &[u8]) -> Result<Option<(u64, usize)>> {
        if dir.mode != DIRECTORY
            || !dir.size.is_multiple_of(PAGE as u64)
            || dir.size / PAGE as u64 > 32
        {
            return Err(b"unsupported writable directory");
        }
        let mut page = [0; PAGE];
        for logical in 0..dir.size / PAGE as u64 {
            let address = self.volume.file_block_address(dir, logical as u32)?;
            if self.metadata_block(address)? {
                return Err(b"directory overlaps filesystem metadata");
            }
            self.dev.read_page(address, &mut page)?;
            directory_lookup(dir, &page, b"")?;
            let mut at = 0;
            while at < PAGE - 12 {
                let len = word(&page, at + 4) as usize;
                if dword(&page, at) != 0 && &page[at + 8..at + 8 + page[at + 6] as usize] == name {
                    return Ok(Some((address, at)));
                }
                at += len;
            }
        }
        Ok(None)
    }
    fn dir_checksum(&mut self, slot: usize, seed: u32) {
        let checksum = crc32c(seed, &self.pages[slot][..PAGE - 12]);
        put32(&mut self.pages[slot], PAGE - 4, checksum);
    }
    fn insert_entry(
        &mut self,
        parent: u32,
        dir: &Inode,
        name: &[u8],
        number: u32,
        directory: bool,
    ) -> Result<()> {
        let needed = (8 + name.len() + 3) & !3;
        let mut scratch = [0; PAGE];
        let mut location = None;
        for logical in 0..dir.size / PAGE as u64 {
            let address = self.volume.file_block_address(dir, logical as u32)?;
            if self.metadata_block(address)? {
                return Err(b"directory overlaps filesystem metadata");
            }
            self.dev.read_page(address, &mut scratch)?;
            directory_lookup(dir, &scratch, b"")?;
            let mut at = 0;
            while at < PAGE - 12 {
                let len = word(&scratch, at + 4) as usize;
                let live = dword(&scratch, at) != 0;
                let minimal = if live {
                    (8 + scratch[at + 6] as usize + 3) & !3
                } else {
                    0
                };
                if len - minimal >= needed {
                    location = Some((address, at, minimal, len));
                    break;
                }
                at += len;
            }
            if location.is_some() {
                break;
            }
        }
        let (address, at, minimal, len) = if let Some(found) = location {
            found
        } else {
            let address = self.allocate_block(0)?;
            let (slot, ino) = self.inode_location(parent)?;
            self.append_extent(slot, ino, (dir.size / PAGE as u64) as u32, address)?;
            put32(
                &mut self.pages[slot],
                ino + 4,
                (dir.size + PAGE as u64) as u32,
            );
            put32(
                &mut self.pages[slot],
                ino + 0x1c,
                (dir.size / PAGE as u64 * 8 + 8) as u32,
            );
            self.inode_checksum(slot, ino, parent);
            let page = self.edit(address)?;
            self.pages[page].fill(0);
            self.pages[page][PAGE - 12..PAGE - 4].copy_from_slice(&[0, 0, 0, 0, 12, 0, 0, 0xde]);
            (address, 0, 0, PAGE - 12)
        };
        let page = self.edit(address)?;
        if minimal != 0 {
            put16(&mut self.pages[page], at + 4, minimal as u16);
        }
        let start = at + minimal;
        let available = len - minimal;
        self.pages[page][start..start + available].fill(0);
        put32(&mut self.pages[page], start, number);
        put16(&mut self.pages[page], start + 4, available as u16);
        self.pages[page][start + 6] = name.len() as u8;
        self.pages[page][start + 7] = if directory { 2 } else { 1 };
        self.pages[page][start + 8..start + 8 + name.len()].copy_from_slice(name);
        self.dir_checksum(page, dir.checksum_seed);
        Ok(())
    }
    fn touch(&mut self, number: u32, now: u32, links: i32) -> Result<()> {
        let (slot, ino) = self.inode_location(number)?;
        put32(&mut self.pages[slot], ino + 0xc, now);
        put32(&mut self.pages[slot], ino + 0x10, now);
        let count = i32::from(word(&self.pages[slot], ino + 0x1a)) + links;
        if !(1..=65000).contains(&count) {
            return Err(b"directory link count overflow");
        }
        put16(&mut self.pages[slot], ino + 0x1a, count as u16);
        self.inode_checksum(slot, ino, number);
        Ok(())
    }
    pub fn create(
        &mut self,
        path: &[u8],
        directory: bool,
        uid: u32,
        gid: u32,
        mode: u16,
        now: u32,
    ) -> Result<()> {
        self.begin()?;
        let (parent, dir, name) = self.parent(path)?;
        if self.find_entry(&dir, name)?.is_some() {
            return Err(b"file already exists");
        }
        let (_, map) = self.maps()?;
        let superblock = self.edit(0)?;
        let first = dword(&self.pages[superblock], 1024 + 0x54).max(11);
        let bit = (first as usize - 1..self.volume.inodes as usize)
            .find(|&b| self.pages[map][b / 8] & (1 << (b % 8)) == 0)
            .ok_or(b"no free inodes" as &[u8])?;
        let number = bit as u32 + 1;
        self.map_change(true, bit, true)?;
        let (slot, ino) = self.inode_location(number)?;
        let raw = &mut self.pages[slot][ino..ino + 256];
        raw.fill(0);
        put16(
            raw,
            0,
            (if directory { DIRECTORY } else { REGULAR }) | (mode & 0o777),
        );
        put16(raw, 2, uid as u16);
        put16(raw, 0x18, gid as u16);
        put16(raw, 0x78, (uid >> 16) as u16);
        put16(raw, 0x7a, (gid >> 16) as u16);
        put16(raw, 0x1a, if directory { 2 } else { 1 });
        put32(raw, 0x20, EXTENTS);
        put16(raw, 0x28, 0xf30a);
        put16(raw, 0x2c, 4);
        put16(raw, 0x80, 32);
        for at in [8, 12, 16, 0x90] {
            put32(raw, at, now);
        }
        let generation = now.wrapping_add(number).wrapping_add(be(&self.header, 24));
        put32(raw, 0x64, generation);
        if directory {
            let address = self.allocate_block(0)?;
            self.append_extent(slot, ino, 0, address)?;
            put32(&mut self.pages[slot], ino + 4, PAGE as u32);
            put32(&mut self.pages[slot], ino + 0x1c, 8);
            let page = self.edit(address)?;
            self.pages[page].fill(0);
            put32(&mut self.pages[page], 0, number);
            put16(&mut self.pages[page], 4, 12);
            self.pages[page][6] = 1;
            self.pages[page][7] = 2;
            self.pages[page][8] = b'.';
            put32(&mut self.pages[page], 12, parent);
            put16(&mut self.pages[page], 16, (PAGE - 24) as u16);
            self.pages[page][18] = 2;
            self.pages[page][19] = 2;
            self.pages[page][20..22].copy_from_slice(b"..");
            self.pages[page][PAGE - 12..PAGE - 4].copy_from_slice(&[0, 0, 0, 0, 12, 0, 0, 0xde]);
            let seed = crc32c(
                crc32c(self.volume.checksum_seed, &number.to_le_bytes()),
                &generation.to_le_bytes(),
            );
            self.dir_checksum(page, seed);
            let group = self.edit(1)?;
            let dirs = u32::from(word(&self.pages[group], 0x10))
                | u32::from(word(&self.pages[group], 0x30)) << 16;
            put16(&mut self.pages[group], 0x10, (dirs + 1) as u16);
            put16(&mut self.pages[group], 0x30, ((dirs + 1) >> 16) as u16);
            self.group_checksum(group);
        }
        self.inode_checksum(slot, ino, number);
        self.insert_entry(parent, &dir, name, number, directory)?;
        self.touch(parent, now, i32::from(directory))?;
        self.commit()
    }
    fn free_tail(&mut self, slot: usize, ino: usize, keep: u32) -> Result<()> {
        let (map, _) = self.maps()?;
        let count = word(&self.pages[slot], ino + 0x2a) as usize;
        if count > 4 {
            return Err(b"unsupported extent tree");
        }
        let mut extents = [0; 60];
        extents[..12].copy_from_slice(&self.pages[slot][ino + 0x28..ino + 0x34]);
        let mut retained = 0;
        let mut freed = 0_u32;
        for index in 0..count {
            let at = ino + 0x34 + index * 12;
            let logical = dword(&self.pages[slot], at);
            let len = u32::from(word(&self.pages[slot], at + 4));
            let physical = u64::from(dword(&self.pages[slot], at + 8))
                | u64::from(word(&self.pages[slot], at + 6)) << 32;
            if len == 0
                || len > 0x8000
                || physical == 0
                || physical + u64::from(len) > self.volume.blocks
            {
                return Err(b"invalid writable extent");
            }
            let take = keep.saturating_sub(logical).min(len);
            for offset in take..len {
                let block = (physical + u64::from(offset)) as usize;
                if self.is_journal(block as u64)
                    || self.pages[map][block / 8] & (1 << (block % 8)) == 0
                {
                    return Err(b"invalid block release");
                }
                self.pages[map][block / 8] &= !(1 << (block % 8));
                freed += 1;
            }
            if take > 0 {
                extents[12 + retained * 12..24 + retained * 12]
                    .copy_from_slice(&self.pages[slot][at..at + 12]);
                put16(&mut extents, 16 + retained * 12, take as u16);
                retained += 1;
            }
        }
        put16(&mut extents, 2, retained as u16);
        self.pages[slot][ino + 0x28..ino + 0x64].copy_from_slice(&extents);
        let blocks = dword(&self.pages[slot], ino + 0x1c)
            .checked_sub(freed * 8)
            .ok_or(b"file block count underflow" as &[u8])?;
        put32(&mut self.pages[slot], ino + 0x1c, blocks);
        let group = self.edit(1)?;
        let sb = self.edit(0)?;
        let free = u32::from(word(&self.pages[group], 0xc))
            | u32::from(word(&self.pages[group], 0x2c)) << 16;
        let free = free
            .checked_add(freed)
            .ok_or(b"free count overflow" as &[u8])?;
        put16(&mut self.pages[group], 0xc, free as u16);
        put16(&mut self.pages[group], 0x2c, (free >> 16) as u16);
        put32(&mut self.pages[sb], 1024 + 0xc, free);
        put32(&mut self.pages[sb], 1024 + 0x158, 0);
        let checksum = crc32c(
            self.volume.checksum_seed,
            &self.pages[map][..self.volume.blocks_per_group as usize / 8],
        );
        put16(&mut self.pages[group], 0x18, checksum as u16);
        put16(&mut self.pages[group], 0x38, (checksum >> 16) as u16);
        self.group_checksum(group);
        super_checksum(&mut self.pages[sb]);
        Ok(())
    }
    pub fn truncate(&mut self, path: &[u8], length: u64, now: u32) -> Result<()> {
        self.begin()?;
        let (number, inode) = self.resolve(path)?;
        if number < 11 || inode.mode != REGULAR || length > inode.size {
            return Err(b"invalid truncate");
        }
        let (slot, ino) = self.inode_location(number)?;
        self.validate_data(slot, ino, inode.size)?;
        self.free_tail(slot, ino, length.div_ceil(PAGE as u64) as u32)?;
        if length % PAGE as u64 != 0 {
            let block = self.raw_block(
                &self.pages[slot][ino..ino + 256],
                (length / PAGE as u64) as u32,
            )?;
            let page = self.edit(block)?;
            self.pages[page][length as usize % PAGE..].fill(0);
        }
        put32(&mut self.pages[slot], ino + 4, length as u32);
        put32(&mut self.pages[slot], ino + 0xc, now);
        put32(&mut self.pages[slot], ino + 0x10, now);
        self.inode_checksum(slot, ino, number);
        self.commit()
    }
    pub fn remove(&mut self, path: &[u8], now: u32) -> Result<()> {
        self.begin()?;
        let (parent, dir, name) = self.parent(path)?;
        let (number, inode) = self.resolve(path)?;
        if number < 11 {
            return Err(b"reserved inode cannot be removed");
        }
        let directory = inode.mode == DIRECTORY;
        if directory {
            let mut page = [0; PAGE];
            for logical in 0..inode.size / PAGE as u64 {
                self.dev.read_page(
                    self.volume.file_block_address(&inode, logical as u32)?,
                    &mut page,
                )?;
                directory_lookup(&inode, &page, b"")?;
                let mut at = 0;
                while at < PAGE - 12 {
                    let len = word(&page, at + 4) as usize;
                    let name = &page[at + 8..at + 8 + page[at + 6] as usize];
                    if dword(&page, at) != 0 && name != b"." && name != b".." {
                        return Err(b"directory is not empty");
                    }
                    at += len;
                }
            }
        }
        let (slot, ino) = self.inode_location(number)?;
        if word(&self.pages[slot], ino + 0x1a) != if directory { 2 } else { 1 } {
            return Err(b"removing multiply linked files is unsupported");
        }
        self.validate_data(slot, ino, inode.size)?;
        self.free_tail(slot, ino, 0)?;
        self.map_change(true, number as usize - 1, false)?;
        put32(&mut self.pages[slot], ino + 4, 0);
        put16(&mut self.pages[slot], ino + 0x1a, 0);
        put32(&mut self.pages[slot], ino + 0x14, now);
        self.inode_checksum(slot, ino, number);
        let (address, offset) = self.find_entry(&dir, name)?.ok_or(NOT_FOUND)?;
        let page = self.edit(address)?;
        put32(&mut self.pages[page], offset, 0);
        self.pages[page][offset + 6] = 0;
        self.dir_checksum(page, dir.checksum_seed);
        if directory {
            let group = self.edit(1)?;
            let count = u32::from(word(&self.pages[group], 0x10))
                | u32::from(word(&self.pages[group], 0x30)) << 16;
            let count = count
                .checked_sub(1)
                .ok_or(b"directory count underflow" as &[u8])?;
            put16(&mut self.pages[group], 0x10, count as u16);
            put16(&mut self.pages[group], 0x30, (count >> 16) as u16);
            self.group_checksum(group);
        }
        self.touch(parent, now, -i32::from(directory))?;
        self.commit()
    }
    /// Synchronous discard holds the same exclusive borrow used by allocation.
    pub fn trim(&mut self) -> Result<u64> {
        self.begin()?;
        if !self.dev.supports_discard() {
            return Err(b"discard is unsupported");
        }
        let (map, _) = self.maps()?;
        let mut total = 0;
        let mut first = 2_usize;
        while first < self.volume.blocks as usize {
            if self.pages[map][first / 8] & (1 << (first % 8)) != 0 {
                first += 1;
                continue;
            }
            let mut end = first + 1;
            while end < self.volume.blocks as usize
                && self.pages[map][end / 8] & (1 << (end % 8)) == 0
            {
                end += 1;
            }
            for block in first..end {
                if self.is_journal(block as u64) {
                    return Err(b"trim would discard the journal");
                }
            }
            self.poisoned = true;
            self.dev.discard(first as u64, (end - first) as u64)?;
            total += (end - first) as u64;
            first = end;
        }
        self.dev.flush()?;
        self.poisoned = false;
        self.used = 0;
        Ok(total)
    }
}

impl<D: Device> Filesystem<'_, D> {
    pub fn rename(&mut self, old: &[u8], new: &[u8], now: u32) -> Result<()> {
        self.begin()?;
        if old == new {
            self.resolve(old)?;
            return Ok(());
        }
        if new.starts_with(old) && new.get(old.len()) == Some(&b'/') {
            return Err(b"cannot move a directory into itself");
        }
        let (oldparent, olddir, oldname) = self.parent(old)?;
        let (newparent, newdir, newname) = self.parent(new)?;
        let destination = self.find_entry(&newdir, newname)?;
        let (number, inode) = self.resolve(old)?;
        if number < 11 {
            return Err(b"reserved inode cannot be renamed");
        }
        let directory = inode.mode == DIRECTORY;
        if let Some((address, offset)) = destination {
            let (replaced, target) = self.resolve(new)?;
            if replaced == number {
                return Ok(());
            }
            if directory || target.mode != REGULAR || replaced < 11 {
                return Err(b"only regular-file replacement is supported");
            }
            let (slot, ino) = self.inode_location(replaced)?;
            if word(&self.pages[slot], ino + 0x1a) != 1 {
                return Err(b"replacing multiply linked files is unsupported");
            }
            self.validate_data(slot, ino, target.size)?;
            self.free_tail(slot, ino, 0)?;
            self.map_change(true, replaced as usize - 1, false)?;
            put32(&mut self.pages[slot], ino + 4, 0);
            put16(&mut self.pages[slot], ino + 0x1a, 0);
            put32(&mut self.pages[slot], ino + 0x14, now);
            self.inode_checksum(slot, ino, replaced);
            let page = self.edit(address)?;
            put32(&mut self.pages[page], offset, number);
            self.pages[page][offset + 7] = 1;
            self.dir_checksum(page, newdir.checksum_seed);
        } else {
            self.insert_entry(newparent, &newdir, newname, number, directory)?;
        }
        let (address, offset) = self.find_entry(&olddir, oldname)?.ok_or(NOT_FOUND)?;
        let page = self.edit(address)?;
        put32(&mut self.pages[page], offset, 0);
        self.pages[page][offset + 6] = 0;
        self.dir_checksum(page, olddir.checksum_seed);
        if directory && oldparent != newparent {
            let (address, offset) = self
                .find_entry(&inode, b"..")?
                .ok_or(b"directory has no parent entry" as &[u8])?;
            let page = self.edit(address)?;
            put32(&mut self.pages[page], offset, newparent);
            self.dir_checksum(page, inode.checksum_seed);
        }
        self.touch(
            oldparent,
            now,
            if directory && oldparent != newparent {
                -1
            } else {
                0
            },
        )?;
        self.touch(
            newparent,
            now,
            if directory && oldparent != newparent {
                1
            } else {
                0
            },
        )?;
        let (slot, ino) = self.inode_location(number)?;
        put32(&mut self.pages[slot], ino + 0xc, now);
        self.inode_checksum(slot, ino, number);
        self.commit()
    }
}

/// Ownership and permission bits for the kernel's future VFS access checks.
pub struct Metadata {
    pub directory: bool,
    pub uid: u32,
    pub gid: u32,
    pub mode: u16,
    pub links: u16,
    pub size: u64,
}

impl<D: Device> Filesystem<'_, D> {
    pub fn metadata(&mut self, path: &[u8]) -> Result<Metadata> {
        self.begin()?;
        let (number, inode) = self.resolve(path)?;
        let (slot, offset) = self.inode_location(number)?;
        let raw = &self.pages[slot][offset..offset + 256];
        Ok(Metadata {
            directory: inode.mode == DIRECTORY,
            uid: u32::from(word(raw, 2)) | u32::from(word(raw, 0x78)) << 16,
            gid: u32::from(word(raw, 0x18)) | u32::from(word(raw, 0x7a)) << 16,
            mode: word(raw, 0) & 0o777,
            links: word(raw, 0x1a),
            size: inode.size,
        })
    }
    /// The caller must authorize ownership and mode changes before calling this.
    pub fn set_metadata(
        &mut self,
        path: &[u8],
        uid: u32,
        gid: u32,
        mode: u16,
        now: u32,
    ) -> Result<()> {
        self.begin()?;
        let (number, inode) = self.resolve(path)?;
        if number < 11 {
            return Err(b"reserved inode metadata cannot be changed");
        }
        let (slot, offset) = self.inode_location(number)?;
        let raw = &mut self.pages[slot][offset..offset + 256];
        put16(raw, 0, inode.mode | (mode & 0o777));
        put16(raw, 2, uid as u16);
        put16(raw, 0x78, (uid >> 16) as u16);
        put16(raw, 0x18, gid as u16);
        put16(raw, 0x7a, (gid >> 16) as u16);
        put32(raw, 0xc, now);
        self.inode_checksum(slot, offset, number);
        self.commit()
    }
    pub fn sync(&mut self) -> Result<()> {
        self.begin()?;
        self.poisoned = true;
        self.dev.flush()?;
        self.poisoned = false;
        Ok(())
    }
}

pub struct DirectoryEntry<'a> {
    pub name: &'a [u8],
    pub inode: u32,
    pub file_type: u8,
}

impl<D: Device> Filesystem<'_, D> {
    /// Enumerate live entries, including dot entries. The returned cookie is a
    /// live-entry index; it remains meaningful only while the directory is unchanged.
    /// Returning false from the visitor leaves that entry for the next call.
    pub fn read_dir(
        &mut self,
        path: &[u8],
        skip: u64,
        mut visitor: impl FnMut(DirectoryEntry<'_>) -> bool,
    ) -> Result<u64> {
        self.begin()?;
        let (_, dir) = self.resolve(path)?;
        if dir.mode != DIRECTORY
            || !dir.size.is_multiple_of(PAGE as u64)
            || dir.size / PAGE as u64 > 32
        {
            return Err(b"unsupported directory enumeration");
        }
        let mut page = [0; PAGE];
        let mut index = 0;
        for logical in 0..dir.size / PAGE as u64 {
            let address = self.volume.file_block_address(&dir, logical as u32)?;
            if self.metadata_block(address)? {
                return Err(b"directory overlaps filesystem metadata");
            }
            self.dev.read_page(address, &mut page)?;
            directory_lookup(&dir, &page, b"")?;
            let mut at = 0;
            while at < PAGE - 12 {
                let length = usize::from(word(&page, at + 4));
                let inode = dword(&page, at);
                if inode != 0 {
                    if index >= skip
                        && !visitor(DirectoryEntry {
                            name: &page[at + 8..at + 8 + usize::from(page[at + 6])],
                            inode,
                            file_type: page[at + 7],
                        })
                    {
                        return Ok(index);
                    }
                    index += 1;
                }
                at += length;
            }
        }
        Ok(index)
    }
}
