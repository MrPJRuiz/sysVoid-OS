//! Synchronous journaled mutations for the supported ext4 format.
//! The mutable device borrow serializes allocation, checkpoint, and discard.
use super::*;
use crate::jbd2;
#[path = "write/groups.rs"]
mod groups;
#[path = "write/open.rs"]
mod open;
pub(crate) use open::Pin;
#[path = "write/maintenance.rs"]
mod maintenance;
pub use maintenance::TrimOutcome;
#[path = "write/orphans.rs"]
mod orphans;
#[path = "write/trees.rs"]
mod trees;

pub const PAGE: usize = 4096;
const SLOTS: usize = 12;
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
    sparse_super: bool,
    first_inode: u32,
    read_only: bool,
    enforce_reserve: bool,
    pins: [open::Lease; 32],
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
        Self::open_mode(dev, false)
    }
    /// Refuse recovery work and preserve the device byte-for-byte at mount time.
    pub fn open_read_only(dev: &'a mut D) -> Result<Self> {
        Self::open_mode(dev, true)
    }
    pub fn is_read_only(&self) -> bool {
        self.read_only
    }
    /// Apply allocation reserves only at the unprivileged credential boundary.
    pub(crate) fn allocation_policy<T>(
        &mut self,
        privileged: bool,
        operation: impl FnOnce(&mut Self) -> Result<T>,
    ) -> Result<T> {
        let previous = self.enforce_reserve;
        self.enforce_reserve = !privileged;
        let result = operation(self);
        self.enforce_reserve = previous;
        result
    }
    fn open_mode(dev: &'a mut D, read_only: bool) -> Result<Self> {
        let sectors = dev.sectors();
        if sectors < 16 {
            return Err(b"device is too small");
        }
        let mut sb = [0; PAGE];
        dev.read_page(0, &mut sb)?;
        let dirty = dword(&sb, 1024 + 0x60) & 4 != 0;
        if read_only && (dirty || dword(&sb, 1024 + 0xe8) != 0) {
            return Err(b"read-only mount requires completed recovery");
        }
        let volume = Volume::read(
            Partition {
                first: 0,
                last: sectors - 1,
            },
            dirty,
            &mut |lba, sector| dev.read_sector(lba, sector),
        )?;
        let groups = volume.blocks.div_ceil(u64::from(volume.blocks_per_group));
        if groups > u64::from(u32::MAX)
            || u64::from(volume.inodes) != groups * u64::from(volume.inodes_per_group)
            || volume.blocks_per_group % 8 != 0
            || word(&sb, 1024 + 0xce) != 0
            || dword(&sb, 1024 + 0x48) != 0
            || dword(&sb, 1024 + 0x5c) & 4 == 0
            || dword(&sb, 1024 + 0xe0) != 8
        {
            return Err(b"unsupported mutation geometry or reserved descriptor blocks");
        }
        let sparse_super = dword(&sb, 1024 + 0x64) & 1 != 0;
        let first_inode = dword(&sb, 1024 + 0x54);
        if !(11..=volume.inodes_per_group).contains(&first_inode) {
            return Err(b"invalid first allocatable inode");
        }
        let journal = volume.inode(8, &mut sb, &mut |lba, out| dev.read_sector(lba, out))?;
        if journal.mode != REGULAR
            || journal.size < 16 * PAGE as u64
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
            sparse_super,
            first_inode,
            read_only,
            enforce_reserve: false,
            pins: [open::Lease::EMPTY; 32],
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
        fs.validate_journal_layout()?;
        if be(&fs.header, 28) != 0 && !dirty {
            return Err(b"active journal on a clean filesystem");
        }
        if dirty {
            fs.recover()?;
            fs.validate_groups()?;
        } else {
            fs.validate_groups()?;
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
            let original = fs.header;
            fs.header[40..44].copy_from_slice(&0x12_u32.to_be_bytes());
            fs.header[80] = 4;
            journal_checksum(&mut fs.header);
            if !read_only && fs.header != original {
                fs.dev.write_page(block, &fs.header)?;
                fs.dev.flush()?;
            }
        }
        fs.cleanup_orphans()?;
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
        if self.read_only {
            return Err(b"filesystem mount is read-only");
        }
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
        let desc = self.volume.group_descriptor(
            (number - 1) / self.volume.inodes_per_group,
            &mut descriptor_page,
            &mut |lba, out| self.dev.read_sector(lba, out),
        )?;
        let table = u64::from(dword(desc, 8)) | u64::from(dword(desc, 0x28)) << 32;
        let offset = u64::from((number - 1) % self.volume.inodes_per_group) * 256;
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
    pub fn len(&mut self, path: &[u8]) -> Result<u64> {
        self.begin()?;
        Ok(self.resolve(path)?.1.size)
    }
    pub fn read(&mut self, path: &[u8], offset: u64, out: &mut [u8]) -> Result<usize> {
        self.begin()?;
        let (_, inode) = self.resolve(path)?;
        self.read_inode(&inode, offset, out)
    }
    fn read_inode(&mut self, inode: &Inode, offset: u64, out: &mut [u8]) -> Result<usize> {
        if inode.mode != REGULAR {
            return Err(b"not a regular file");
        }
        let len = out.len().min(inode.size.saturating_sub(offset) as usize);
        let mut done = 0;
        let mut page = [0; PAGE];
        while done < len {
            let at = offset + done as u64;
            match self.file_address(&inode, (at / PAGE as u64) as u32) {
                Ok(block) => self.dev.read_page(block, &mut page)?,
                Err(error) if error == HOLE => page.fill(0),
                Err(error) => return Err(error),
            }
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
        self.write_inode(number, &inode, offset, data, now)
    }
    fn write_inode(
        &mut self,
        number: u32,
        inode: &Inode,
        offset: u64,
        data: &[u8],
        now: u32,
    ) -> Result<usize> {
        if data.len() > PAGE {
            return Err(b"write exceeds transaction chunk size");
        }
        if inode.mode != REGULAR || number < 11 {
            return Err(b"not a writable regular file");
        }
        let end = offset
            .checked_add(data.len() as u64)
            .ok_or(b"file size overflow" as &[u8])?;
        if end > u64::from(u32::MAX) * PAGE as u64 {
            return Err(b"file is too large");
        }
        if data.is_empty() {
            return Ok(0);
        }
        let (slot, ino) = self.inode_location(number)?;
        self.validate_data(slot, ino, number, inode.size)?;
        if end > inode.size {
            self.zero_tail(slot, ino, number, inode.size)?;
        }
        let mut done = 0;
        while done < data.len() {
            let at = offset + done as u64;
            let logical = (at / PAGE as u64) as u32;
            let start = at as usize % PAGE;
            let mapped = self.mapped_block(slot, ino, number, logical);
            let (block, existing) = match mapped {
                Ok(block) => (block, true),
                Err(error) if error == HOLE => {
                    let preferred = if logical == 0 {
                        0
                    } else {
                        match self.mapped_block(slot, ino, number, logical - 1) {
                            Ok(block) => block + 1,
                            Err(error) if error == HOLE => 0,
                            Err(error) => return Err(error),
                        }
                    };
                    let block = self.allocate_block(preferred)?;
                    self.append_extent(slot, ino, number, logical, block)?;
                    (block, false)
                }
                Err(error) => return Err(error),
            };
            let page = self.edit(block)?;
            if !existing {
                self.pages[page].fill(0);
            }
            let n = (PAGE - start).min(data.len() - done);
            self.pages[page][start..start + n].copy_from_slice(&data[done..done + n]);
            done += n;
        }
        self.set_size(slot, ino, end.max(inode.size))?;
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
            let address = self.file_address(dir, logical as u32)?;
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
            let address = self.file_address(dir, logical as u32)?;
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
            self.append_extent(slot, ino, parent, (dir.size / PAGE as u64) as u32, address)?;
            put32(
                &mut self.pages[slot],
                ino + 4,
                (dir.size + PAGE as u64) as u32,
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
        if mode & !0o1777 != 0 || (!directory && mode & 0o1000 != 0) {
            return Err(b"unsupported creation mode");
        }
        let (parent, dir, name) = self.parent(path)?;
        if self.find_entry(&dir, name)?.is_some() {
            return Err(b"file already exists");
        }
        let number = self.allocate_inode(parent)?;
        let (slot, ino) = self.inode_location(number)?;
        let raw = &mut self.pages[slot][ino..ino + 256];
        raw.fill(0);
        put16(raw, 0, (if directory { DIRECTORY } else { REGULAR }) | mode);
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
            self.append_extent(slot, ino, number, 0, address)?;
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
            self.change_directories(number, 1)?;
        }
        self.inode_checksum(slot, ino, number);
        self.insert_entry(parent, &dir, name, number, directory)?;
        self.touch(parent, now, i32::from(directory))?;
        self.commit()
    }
    pub fn truncate(&mut self, path: &[u8], length: u64, now: u32) -> Result<()> {
        self.begin()?;
        let (number, inode) = self.resolve(path)?;
        self.truncate_inode(number, &inode, length, now)
    }
    fn truncate_inode(&mut self, number: u32, inode: &Inode, length: u64, now: u32) -> Result<()> {
        if number < self.first_inode
            || inode.mode != REGULAR
            || length > u64::from(u32::MAX) * PAGE as u64
        {
            return Err(b"invalid truncate");
        }
        let (slot, offset) = self.inode_location(number)?;
        self.validate_data(slot, offset, number, inode.size)?;
        if length >= inode.size {
            self.zero_tail(slot, offset, number, inode.size)?;
            self.set_size(slot, offset, length)?;
            put32(&mut self.pages[slot], offset + 0xc, now);
            put32(&mut self.pages[slot], offset + 0x10, now);
            self.inode_checksum(slot, offset, number);
            return self.commit();
        }
        self.zero_tail(slot, offset, number, length)?;
        if word(&self.pages[slot], offset + 0x1a) == 0 {
            // An open unlinked inode already belongs to the durable orphan list.
            // Preserve its chain pointer while publishing the new logical size.
            self.set_size(slot, offset, length)?;
            put32(&mut self.pages[slot], offset + 0xc, now);
            put32(&mut self.pages[slot], offset + 0x10, now);
            self.inode_checksum(slot, offset, number);
            self.commit()?;
            return self.trim_pinned_inode(number, length);
        }
        self.enlist_orphan(slot, offset, number, length, now)?;
        self.commit()?;
        self.cleanup_orphans()
    }
    pub fn remove(&mut self, path: &[u8], now: u32) -> Result<()> {
        self.begin()?;
        let (parent, dir, name) = self.parent(path)?;
        let (number, inode) = self.resolve(path)?;
        if number < self.first_inode {
            return Err(b"reserved inode cannot be removed");
        }
        let directory = inode.mode == DIRECTORY;
        if directory {
            let mut page = [0; PAGE];
            let mut dot = false;
            let mut dotdot = false;
            for logical in 0..inode.size / PAGE as u64 {
                let address = self.file_address(&inode, logical as u32)?;
                self.dev.read_page(address, &mut page)?;
                directory_lookup(&inode, &page, b"")?;
                let mut at = 0;
                while at < PAGE - 12 {
                    let length = usize::from(word(&page, at + 4));
                    let referenced = dword(&page, at);
                    let entry = &page[at + 8..at + 8 + usize::from(page[at + 6])];
                    if referenced != 0 {
                        if entry == b"." {
                            if dot || referenced != number {
                                return Err(b"invalid directory self entry");
                            }
                            dot = true;
                        } else if entry == b".." {
                            if dotdot || referenced != parent {
                                return Err(b"invalid directory parent entry");
                            }
                            dotdot = true;
                        } else {
                            return Err(b"directory is not empty");
                        }
                    }
                    at += length;
                }
            }
            if !dot || !dotdot {
                return Err(b"directory is missing dot entries");
            }
        }
        let (slot, offset) = self.inode_location(number)?;
        let links = word(&self.pages[slot], offset + 0x1a);
        if directory && links != 2 {
            return Err(b"unsupported directory link count");
        }
        self.validate_data(slot, offset, number, inode.size)?;
        let cleanup = directory || links == 1;
        if cleanup {
            put16(&mut self.pages[slot], offset + 0x1a, 0);
            self.enlist_orphan(
                slot,
                offset,
                number,
                if self.is_pinned(number) {
                    inode.size
                } else {
                    0
                },
                now,
            )?;
        } else {
            put16(&mut self.pages[slot], offset + 0x1a, links - 1);
            put32(&mut self.pages[slot], offset + 0xc, now);
            self.inode_checksum(slot, offset, number);
        }
        let (address, at) = self.find_entry(&dir, name)?.ok_or(NOT_FOUND)?;
        let page = self.edit(address)?;
        put32(&mut self.pages[page], at, 0);
        self.pages[page][at + 6] = 0;
        self.dir_checksum(page, dir.checksum_seed);
        self.touch(parent, now, -i32::from(directory))?;
        self.commit()?;
        if cleanup {
            self.cleanup_orphans()?;
        }
        Ok(())
    }
    /// Synchronous discard holds the same exclusive borrow used by allocation.
    pub fn trim(&mut self) -> Result<u64> {
        self.begin()?;
        if self.read_only {
            return Err(b"filesystem mount is read-only");
        }
        if !self.dev.supports_discard() {
            return Err(b"discard is unsupported");
        }
        self.trim_groups()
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
        let mut cleanup = false;
        if let Some((address, offset)) = destination {
            let (replaced, target) = self.resolve(new)?;
            if replaced == number {
                return Ok(());
            }
            if directory || target.mode != REGULAR || replaced < self.first_inode {
                return Err(b"only regular-file replacement is supported");
            }
            let (slot, ino) = self.inode_location(replaced)?;
            self.validate_data(slot, ino, replaced, target.size)?;
            let links = word(&self.pages[slot], ino + 0x1a);
            if links == 1 {
                put16(&mut self.pages[slot], ino + 0x1a, 0);
                self.enlist_orphan(
                    slot,
                    ino,
                    replaced,
                    if self.is_pinned(replaced) {
                        target.size
                    } else {
                        0
                    },
                    now,
                )?;
                cleanup = true;
            } else {
                put16(&mut self.pages[slot], ino + 0x1a, links - 1);
                put32(&mut self.pages[slot], ino + 0xc, now);
                self.inode_checksum(slot, ino, replaced);
            }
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
        self.commit()?;
        if cleanup {
            self.cleanup_orphans()?;
        }
        Ok(())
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
    /// Alternate access controls are not interpreted by the credential layer.
    pub has_attributes: bool,
}

impl<D: Device> Filesystem<'_, D> {
    pub fn metadata(&mut self, path: &[u8]) -> Result<Metadata> {
        self.begin()?;
        let (number, inode) = self.resolve(path)?;
        self.metadata_inode(number, &inode)
    }
    fn metadata_inode(&mut self, number: u32, inode: &Inode) -> Result<Metadata> {
        let (slot, offset) = self.inode_location(number)?;
        let raw = &self.pages[slot][offset..offset + 256];
        Ok(Metadata {
            directory: inode.mode == DIRECTORY,
            uid: u32::from(word(raw, 2)) | u32::from(word(raw, 0x78)) << 16,
            gid: u32::from(word(raw, 0x18)) | u32::from(word(raw, 0x7a)) << 16,
            mode: word(raw, 0) & 0o7777,
            links: word(raw, 0x1a),
            size: inode.size,
            has_attributes: dword(raw, 0x68) != 0
                || word(raw, 0x76) != 0
                || raw[128 + usize::from(word(raw, 0x80))..]
                    .iter()
                    .any(|&b| b != 0),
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
        if mode & !0o1777 != 0 || (inode.mode != DIRECTORY && mode & 0o1000 != 0) {
            return Err(b"unsupported permission mode");
        }
        put16(raw, 0, inode.mode | mode);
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
        if self.read_only {
            return Ok(());
        }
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
            let address = self.file_address(&dir, logical as u32)?;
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

impl<D: Device> Filesystem<'_, D> {
    pub fn link(&mut self, existing: &[u8], new: &[u8], now: u32) -> Result<()> {
        self.begin()?;
        let (number, inode) = self.resolve(existing)?;
        if inode.mode != REGULAR || number < self.first_inode {
            return Err(b"only regular files can be hard linked");
        }
        let (parent, dir, name) = self.parent(new)?;
        if self.find_entry(&dir, name)?.is_some() {
            return Err(b"hard-link destination already exists");
        }
        let (slot, offset) = self.inode_location(number)?;
        let links = word(&self.pages[slot], offset + 0x1a);
        if links >= 65000 {
            return Err(b"hard-link count limit exceeded");
        }
        self.insert_entry(parent, &dir, name, number, false)?;
        self.touch(parent, now, 0)?;
        put16(&mut self.pages[slot], offset + 0x1a, links + 1);
        put32(&mut self.pages[slot], offset + 0xc, now);
        self.inode_checksum(slot, offset, number);
        self.commit()
    }
}
