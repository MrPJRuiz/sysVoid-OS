//! Checksummed 4 KiB ext4 reader and an opt-in journaled mutation API.

#[cfg(feature = "ext4-mutation")]
#[path = "ext4/write.rs"]
pub mod write;

use crate::gpt::{BLOCK_SIZE as SECTOR_SIZE, Partition};

const BLOCK_SIZE: usize = 4096;
const HOLE: &[u8] = b"unallocated ext4 logical block";
const SECTORS_PER_BLOCK: u64 = (BLOCK_SIZE / SECTOR_SIZE) as u64;
const DESCRIPTOR_SIZE: usize = 64;
const INODE_SIZE: usize = 256;
const ROOT_INODE: u32 = 2;
const FILE_TYPE: u16 = 0xf000;
const DIRECTORY: u16 = 0x4000;
const REGULAR: u16 = 0x8000;
const EXTENTS: u32 = 0x80000;

type Result<T> = core::result::Result<T, &'static [u8]>;

struct Volume {
    partition: Partition,
    blocks: u64,
    inodes: u32,
    inodes_per_group: u32,
    blocks_per_group: u32,
    checksum_seed: u32,
    #[cfg(any(feature = "ext4-journal-self-test", feature = "ext4-mutation"))]
    uuid: [u8; 16],
}

struct Inode {
    mode: u16,
    size: u64,
    checksum_seed: u32,
    extents: [u8; 60],
}

impl Volume {
    fn read(
        partition: Partition,
        recovery: bool,
        sector: &mut impl FnMut(u64, &mut [u8; SECTOR_SIZE]) -> Result<()>,
    ) -> Result<Self> {
        let mut superblock = [0; 1024];
        for (index, half) in superblock
            .as_chunks_mut::<SECTOR_SIZE>()
            .0
            .iter_mut()
            .enumerate()
        {
            let lba = partition.first + 2 + index as u64;
            if lba > partition.last {
                return Err(b"ext4 partition is too small for a superblock");
            }
            sector(lba, half)?;
        }
        if word(&superblock, 0x38) != 0xef53
            || dword(&superblock, 0x18) != 2
            || dword(&superblock, 0x14) != 0
            || word(&superblock, 0x58) as usize != INODE_SIZE
            || word(&superblock, 0xfe) as usize != DESCRIPTOR_SIZE
            || superblock[0x175] != 1
        {
            return Err(b"unsupported ext4 superblock format");
        }
        if crc32c(!0, &superblock[..0x3fc]) != dword(&superblock, 0x3fc) {
            return Err(b"ext4 superblock checksum mismatch");
        }

        let compatible = dword(&superblock, 0x5c);
        let incompatible = dword(&superblock, 0x60);
        let read_only = dword(&superblock, 0x64);
        let required = if recovery { 0xc6 } else { 0xc2 };
        if incompatible != required
            || compatible & !0x2c != 0
            || read_only & !0x46b != 0
            || read_only & 0x400 == 0
            || word(&superblock, 0x3a) != 1
        {
            return Err(b"ext4 volume is dirty or uses unsupported features");
        }
        if recovery
            && (compatible & 4 == 0
                || dword(&superblock, 0xe0) != 8
                || dword(&superblock, 0xe4) != 0)
        {
            return Err(b"unsupported ext4 internal journal");
        }
        let blocks =
            u64::from(dword(&superblock, 4)) | (u64::from(dword(&superblock, 0x150)) << 32);
        let blocks_per_group = dword(&superblock, 0x20);
        let inodes = dword(&superblock, 0);
        let inodes_per_group = dword(&superblock, 0x28);
        if blocks < 2
            || blocks > (partition.last - partition.first + 1) / SECTORS_PER_BLOCK
            || blocks_per_group == 0
            || blocks_per_group > (BLOCK_SIZE * 8) as u32
            || inodes_per_group == 0
            || inodes_per_group > (BLOCK_SIZE * 8) as u32
            || inodes_per_group % (BLOCK_SIZE / INODE_SIZE) as u32 != 0
            || u64::from(inodes.div_ceil(inodes_per_group))
                > blocks.div_ceil(u64::from(blocks_per_group))
        {
            return Err(b"ext4 geometry exceeds the partition");
        }
        Ok(Self {
            partition,
            blocks,
            inodes,
            inodes_per_group,
            blocks_per_group,
            checksum_seed: crc32c(!0, &superblock[0x68..0x78]),
            #[cfg(any(feature = "ext4-journal-self-test", feature = "ext4-mutation"))]
            uuid: superblock[0x68..0x78].try_into().unwrap(),
        })
    }

    fn read_block(
        &self,
        index: u64,
        block: &mut [u8; BLOCK_SIZE],
        sector: &mut impl FnMut(u64, &mut [u8; SECTOR_SIZE]) -> Result<()>,
    ) -> Result<()> {
        if index >= self.blocks {
            return Err(b"ext4 block exceeds the filesystem");
        }
        let start = self.partition.first + index * SECTORS_PER_BLOCK;
        for (offset, part) in block
            .as_chunks_mut::<SECTOR_SIZE>()
            .0
            .iter_mut()
            .enumerate()
        {
            sector(start + offset as u64, part)?;
        }
        Ok(())
    }

    fn group_descriptor<'a>(
        &self,
        group: u32,
        block: &'a mut [u8; BLOCK_SIZE],
        sector: &mut impl FnMut(u64, &mut [u8; SECTOR_SIZE]) -> Result<()>,
    ) -> Result<&'a [u8]> {
        let descriptor = u64::from(group) * DESCRIPTOR_SIZE as u64;
        self.read_block(1 + descriptor / BLOCK_SIZE as u64, block, sector)?;
        let offset = (descriptor % BLOCK_SIZE as u64) as usize;
        let group_descriptor = &mut block[offset..offset + DESCRIPTOR_SIZE];
        let expected = word(group_descriptor, 0x1e);
        group_descriptor[0x1e..0x20].fill(0);
        let checksum = crc32c(
            crc32c(self.checksum_seed, &group.to_le_bytes()),
            group_descriptor,
        );
        if checksum as u16 != expected {
            return Err(b"ext4 group descriptor checksum mismatch");
        }
        Ok(group_descriptor)
    }

    fn inode(
        &self,
        number: u32,
        block: &mut [u8; BLOCK_SIZE],
        sector: &mut impl FnMut(u64, &mut [u8; SECTOR_SIZE]) -> Result<()>,
    ) -> Result<Inode> {
        if !(1..=self.inodes).contains(&number) {
            return Err(b"ext4 inode number exceeds the filesystem");
        }
        let group = (number - 1) / self.inodes_per_group;
        let group_start = u64::from(group) * u64::from(self.blocks_per_group);
        let group_end = (group_start + u64::from(self.blocks_per_group)).min(self.blocks);
        let group_descriptor = self.group_descriptor(group, block, sector)?;
        let table = u64::from(dword(group_descriptor, 8))
            | (u64::from(dword(group_descriptor, 0x28)) << 32);
        let table_blocks = u64::from(self.inodes_per_group) * INODE_SIZE as u64 / BLOCK_SIZE as u64;
        if table < group_start
            || table == 0
            || table
                .checked_add(table_blocks)
                .is_none_or(|end| end > group_end)
        {
            return Err(b"ext4 inode table exceeds its block group");
        }

        let inode_offset = ((number - 1) % self.inodes_per_group) as usize * INODE_SIZE;
        self.read_block(table + (inode_offset / BLOCK_SIZE) as u64, block, sector)?;
        let offset = inode_offset % BLOCK_SIZE;
        self.decode_inode(number, &mut block[offset..offset + INODE_SIZE], false)
    }

    fn decode_inode(&self, number: u32, inode: &mut [u8], allow_unlinked: bool) -> Result<Inode> {
        let extra = usize::from(word(inode, 0x80));
        if extra > INODE_SIZE - 128 || extra % 4 != 0 {
            return Err(b"invalid ext4 extended inode size");
        }
        let generation = dword(inode, 0x64);
        let seed = crc32c(
            crc32c(self.checksum_seed, &number.to_le_bytes()),
            &generation.to_le_bytes(),
        );
        let mut expected = u32::from(word(inode, 0x7c));
        inode[0x7c..0x7e].fill(0);
        let mut mask = 0xffff;
        if extra >= 4 {
            expected |= u32::from(word(inode, 0x82)) << 16;
            inode[0x82..0x84].fill(0);
            mask = u32::MAX;
        }
        if crc32c(seed, inode) & mask != expected {
            return Err(b"ext4 inode checksum mismatch");
        }
        let mode = word(inode, 0) & FILE_TYPE;
        if !matches!(mode, DIRECTORY | REGULAR)
            || dword(inode, 0x20) != EXTENTS
            || (!allow_unlinked && word(inode, 0x1a) == 0)
        {
            return Err(b"unsupported ext4 inode type or flags");
        }
        let size = u64::from(dword(inode, 4)) | (u64::from(dword(inode, 0x6c)) << 32);
        if size > u64::from(u32::MAX) * BLOCK_SIZE as u64 {
            return Err(b"ext4 inode size exceeds supported logical range");
        }
        Ok(Inode {
            mode,
            size,
            checksum_seed: seed,
            extents: inode[0x28..0x64].try_into().unwrap(),
        })
    }

    fn leaf_address(&self, extents: &[u8], capacity: usize, logical: u32) -> Result<u64> {
        let count = usize::from(word(extents, 2));
        if word(extents, 0) != 0xf30a
            || usize::from(word(extents, 4)) != capacity
            || word(extents, 6) != 0
            || count > capacity
        {
            return Err(b"unsupported ext4 extent tree");
        }
        let mut last = 0;
        let mut physical = None;
        for extent in extents[12..12 + count * 12].chunks_exact(12) {
            let first = dword(extent, 0);
            let length = u32::from(word(extent, 4));
            let start = u64::from(dword(extent, 8)) | (u64::from(word(extent, 6)) << 32);
            let end = first
                .checked_add(length)
                .ok_or(b"ext4 extent overflow" as &[u8])?;
            if first < last
                || length == 0
                || length > 0x8000
                || start == 0
                || start
                    .checked_add(u64::from(length))
                    .is_none_or(|end| end > self.blocks)
            {
                return Err(b"invalid or unwritten ext4 extent");
            }
            last = end;
            if (first..end).contains(&logical) {
                physical = Some(start + u64::from(logical - first));
            }
        }
        physical.ok_or(HOLE)
    }

    fn file_block_address(&self, inode: &Inode, logical: u32) -> Result<u64> {
        self.leaf_address(&inode.extents, 4, logical)
    }

    fn file_block_address_read(
        &self,
        inode: &Inode,
        logical: u32,
        scratch: &mut [u8; BLOCK_SIZE],
        sector: &mut impl FnMut(u64, &mut [u8; SECTOR_SIZE]) -> Result<()>,
    ) -> Result<u64> {
        if word(&inode.extents, 6) == 0 {
            return self.file_block_address(inode, logical);
        }
        let root = &inode.extents;
        let count = usize::from(word(root, 2));
        if word(root, 0) != 0xf30a
            || word(root, 4) != 4
            || word(root, 6) != 1
            || !(1..=4).contains(&count)
        {
            return Err(b"unsupported ext4 extent tree depth");
        }
        let mut nodes = [0; 4];
        let mut selected = None;
        for index in 0..count {
            let at = 12 + index * 12;
            let key = dword(root, at);
            let address = u64::from(dword(root, at + 4)) | u64::from(word(root, at + 8)) << 32;
            let next = if index + 1 < count {
                Some(dword(root, at + 12))
            } else {
                None
            };
            if next.is_some_and(|next| next <= key)
                || address == 0
                || address >= self.blocks
                || word(root, at + 10) != 0
                || nodes[..index].contains(&address)
            {
                return Err(b"invalid ext4 extent index");
            }
            nodes[index] = address;
            if logical >= key && next.is_none_or(|next| logical < next) {
                selected = Some((address, key, next));
            }
        }
        let (address, key, next) = selected.ok_or(HOLE)?;
        self.read_block(address, scratch, sector)?;
        if crc32c(inode.checksum_seed, &scratch[..BLOCK_SIZE - 4]) != dword(scratch, BLOCK_SIZE - 4)
        {
            return Err(b"ext4 extent block checksum mismatch");
        }
        let entries = usize::from(word(scratch, 2));
        if entries == 0 || entries > 340 || dword(scratch, 12) != key {
            return Err(b"invalid ext4 extent leaf coverage");
        }
        let last = 12 + (entries - 1) * 12;
        let end = dword(scratch, last)
            .checked_add(u32::from(word(scratch, last + 4)))
            .ok_or(b"extent coverage overflow" as &[u8])?;
        if next.is_some_and(|next| end > next) {
            return Err(b"overlapping ext4 extent leaves");
        }
        let physical = self.leaf_address(scratch, 340, logical)?;
        if nodes[..count].contains(&physical) {
            return Err(b"file data points at an extent tree block");
        }
        Ok(physical)
    }

    #[cfg(feature = "ext4-journal-self-test")]
    fn allocated_file_block(
        &self,
        inode: &Inode,
        logical: u32,
        block: &mut [u8; BLOCK_SIZE],
        sector: &mut impl FnMut(u64, &mut [u8; SECTOR_SIZE]) -> Result<()>,
    ) -> Result<()> {
        let address = self.file_block_address_read(inode, logical, block, sector)?;
        self.read_block(address, block, sector)
    }

    fn file_block(
        &self,
        inode: &Inode,
        logical: u32,
        block: &mut [u8; BLOCK_SIZE],
        sector: &mut impl FnMut(u64, &mut [u8; SECTOR_SIZE]) -> Result<()>,
    ) -> Result<()> {
        match self.file_block_address_read(inode, logical, block, sector) {
            Ok(address) => self.read_block(address, block, sector),
            Err(error) if error == HOLE && inode.mode == REGULAR => {
                block.fill(0);
                Ok(())
            }
            Err(error) => Err(error),
        }
    }

    fn resolve(
        &self,
        path: &[u8],
        block: &mut [u8; BLOCK_SIZE],
        sector: &mut impl FnMut(u64, &mut [u8; SECTOR_SIZE]) -> Result<()>,
    ) -> Result<(u32, Inode)> {
        if path.is_empty() || path.len() > 1024 {
            return Err(b"invalid ext4 path length");
        }
        let mut current = ROOT_INODE;
        let mut inode = self.inode(current, block, sector)?;
        let mut components = path.split(|&byte| byte == b'/').peekable();
        let mut depth = 0;
        while let Some(name) = components.next() {
            depth += 1;
            if depth > 16
                || name.is_empty()
                || name.len() > 255
                || name == b"."
                || name == b".."
                || name.contains(&0)
            {
                return Err(b"unsupported ext4 path component");
            }
            let block_count = inode.size / BLOCK_SIZE as u64;
            if inode.mode != DIRECTORY
                || !inode.size.is_multiple_of(BLOCK_SIZE as u64)
                || !(1..=32).contains(&block_count)
            {
                return Err(b"unsupported ext4 directory");
            }
            let mut number = None;
            for logical in 0..block_count {
                self.file_block(&inode, logical as u32, block, sector)?;
                if let Some(found) = directory_lookup(&inode, block, name)? {
                    number = Some(found);
                    break;
                }
            }
            current = number.ok_or(b"ext4 path entry is missing" as &[u8])?;
            inode = self.inode(current, block, sector)?;
        }
        Ok((current, inode))
    }

    fn root_file(
        &self,
        path: &[u8],
        block: &mut [u8; BLOCK_SIZE],
        sector: &mut impl FnMut(u64, &mut [u8; SECTOR_SIZE]) -> Result<()>,
    ) -> Result<Inode> {
        let (_, inode) = self.resolve(path, block, sector)?;
        if inode.mode != REGULAR {
            return Err(b"ext4 path does not resolve to a regular file");
        }
        Ok(inode)
    }
}

#[cfg(all(
    feature = "ext4-write-self-test",
    not(feature = "ext4-journal-self-test"),
    not(feature = "nvme-trim-self-test")
))]
pub fn existing_file_sector(
    partition: Partition,
    name: &[u8],
    logical_sector: u32,
    mut sector: impl FnMut(u64, &mut [u8; SECTOR_SIZE]) -> Result<()>,
) -> Result<u64> {
    let volume = Volume::read(partition, false, &mut sector)?;
    let mut block = [0; BLOCK_SIZE];
    let inode = volume.root_file(name, &mut block, &mut sector)?;
    let logical_sector = u64::from(logical_sector);
    if (logical_sector + 1) * SECTOR_SIZE as u64 > inode.size {
        return Err(b"ext4 overwrite would extend the existing file");
    }
    let physical =
        volume.file_block_address(&inode, (logical_sector / SECTORS_PER_BLOCK) as u32)?;
    Ok(partition.first + physical * SECTORS_PER_BLOCK + logical_sector % SECTORS_PER_BLOCK)
}

#[cfg(any(
    not(feature = "ext4-journal-self-test"),
    all(
        feature = "ext4-journal-retire-self-test",
        not(feature = "ext4-journal-publish-self-test")
    )
))]
pub fn read_root_file(
    partition: Partition,
    name: &[u8],
    output: &mut [u8],
    mut sector: impl FnMut(u64, &mut [u8; SECTOR_SIZE]) -> Result<()>,
) -> Result<usize> {
    let volume = Volume::read(partition, false, &mut sector)?;
    let mut block = [0; BLOCK_SIZE];
    let inode = volume.root_file(name, &mut block, &mut sector)?;
    if inode.size > output.len() as u64 {
        return Err(b"ext4 file exceeds the probe buffer");
    }
    let len = inode.size as usize;
    for (logical, chunk) in output[..len].chunks_mut(BLOCK_SIZE).enumerate() {
        volume.file_block(&inode, logical as u32, &mut block, &mut sector)?;
        chunk.copy_from_slice(&block[..chunk.len()]);
    }
    Ok(len)
}

#[cfg(feature = "ext4-journal-self-test")]
pub struct JournalRecovery {
    pub replay: crate::jbd2::Replay,
    pub data_lba: u64,
    #[cfg(feature = "ext4-journal-publish-self-test")]
    pub publish: PublishPlan,
    #[cfg(all(
        feature = "ext4-journal-retire-self-test",
        not(feature = "ext4-journal-publish-self-test")
    ))]
    pub journal_lba: u64,
}

#[cfg(feature = "ext4-journal-publish-self-test")]
pub struct PublishPlan {
    pub targets: [u64; 2],
    pub count: usize,
    pub uuid: [u8; 16],
    pub sequence: u32,
    pub slots: [u64; 5],
}

#[cfg(all(
    feature = "ext4-journal-retire-self-test",
    not(feature = "ext4-journal-publish-self-test")
))]
pub fn clear_recovery_flag(block: &mut [u8; BLOCK_SIZE]) -> Result<()> {
    let superblock = &mut block[1024..2048];
    let flags = dword(superblock, 0x60);
    if flags != 0xc6 || crc32c(!0, &superblock[..0x3fc]) != dword(superblock, 0x3fc) {
        return Err(b"ext4 recovery superblock changed before retirement");
    }
    superblock[0x60..0x64].copy_from_slice(&(flags & !4).to_le_bytes());
    let checksum = crc32c(!0, &superblock[..0x3fc]);
    superblock[0x3fc..].copy_from_slice(&checksum.to_le_bytes());
    Ok(())
}

#[cfg(feature = "ext4-journal-self-test")]
pub fn read_journal_fixture(
    partition: Partition,
    output: &mut [u8; 8193],
    mut sector: impl FnMut(u64, &mut [u8; SECTOR_SIZE]) -> Result<()>,
) -> Result<JournalRecovery> {
    let volume = Volume::read(partition, true, &mut sector)?;
    let mut block = [0; BLOCK_SIZE];
    let inode = volume.root_file(b"SYSVOID.TXT", &mut block, &mut sector)?;
    if inode.size != output.len() as u64 {
        return Err(b"JBD2 test file has unexpected length");
    }
    for (logical, chunk) in output.chunks_mut(BLOCK_SIZE).enumerate() {
        volume.file_block(&inode, logical as u32, &mut block, &mut sector)?;
        chunk.copy_from_slice(&block[..chunk.len()]);
    }

    let target = volume.file_block_address(&inode, 1)?;
    let journal = volume.inode(8, &mut block, &mut sector)?;
    if journal.mode != REGULAR || !journal.size.is_multiple_of(BLOCK_SIZE as u64) {
        return Err(b"unsupported ext4 journal inode");
    }
    #[cfg(feature = "ext4-journal-multi-self-test")]
    let replay = {
        let targets = [target, volume.file_block_address(&inode, 0)?];
        let mut recovered = [[0; BLOCK_SIZE]; 2];
        recovered[0].copy_from_slice(&output[BLOCK_SIZE..2 * BLOCK_SIZE]);
        recovered[1].copy_from_slice(&output[..BLOCK_SIZE]);
        let replay = crate::jbd2::recover_blocks(
            &targets,
            journal.size / BLOCK_SIZE as u64,
            &volume.uuid,
            &mut recovered,
            |logical, block| volume.allocated_file_block(&journal, logical, block, &mut sector),
        )?;
        if matches!(replay, crate::jbd2::Replay::Committed(_)) {
            output[..BLOCK_SIZE].copy_from_slice(&recovered[1]);
            output[BLOCK_SIZE..BLOCK_SIZE * 2].copy_from_slice(&recovered[0]);
        }
        replay
    };
    #[cfg(not(feature = "ext4-journal-multi-self-test"))]
    let replay = crate::jbd2::recover_block(
        target,
        journal.size / BLOCK_SIZE as u64,
        &volume.uuid,
        &mut block,
        |logical, block| volume.allocated_file_block(&journal, logical, block, &mut sector),
    )?;
    #[cfg(not(feature = "ext4-journal-multi-self-test"))]
    if matches!(replay, crate::jbd2::Replay::Committed(_)) {
        output[BLOCK_SIZE..BLOCK_SIZE * 2].copy_from_slice(&block);
    }
    #[cfg(feature = "ext4-journal-publish-self-test")]
    let publish = {
        volume.allocated_file_block(&journal, 0, &mut block, &mut sector)?;
        let sequence = u32::from_be_bytes(block[24..28].try_into().unwrap());
        if u32::from_be_bytes(block[28..32].try_into().unwrap()) != 1 {
            return Err(b"JBD2 publish fixture does not start at journal block one");
        }
        let targets = [target, volume.file_block_address(&inode, 0)?];
        let count = if cfg!(feature = "ext4-journal-publish-multi-self-test") {
            2
        } else {
            1
        };
        let mut slots = [0; 5];
        for index in 0..slots.len() {
            let address = volume.file_block_address(&journal, index as u32 + 1)?;
            if targets.contains(&address) || address == 0 {
                return Err(b"JBD2 publish overlaps a home block");
            }
            let slot = partition.first + address * SECTORS_PER_BLOCK;
            if slots[..index].contains(&slot) {
                return Err(b"JBD2 publish fixture has overlapping journal blocks");
            }
            slots[index] = slot;
        }
        PublishPlan {
            targets,
            count,
            uuid: volume.uuid,
            sequence,
            slots,
        }
    };
    Ok(JournalRecovery {
        replay,
        #[cfg(feature = "ext4-journal-publish-self-test")]
        publish,
        data_lba: partition.first + target * SECTORS_PER_BLOCK,
        #[cfg(all(
            feature = "ext4-journal-retire-self-test",
            not(feature = "ext4-journal-publish-self-test")
        ))]
        journal_lba: partition.first + volume.file_block_address(&journal, 0)? * SECTORS_PER_BLOCK,
    })
}

#[cfg(all(
    feature = "ext4-trim-self-test",
    not(feature = "ext4-journal-self-test")
))]
pub fn free_block_lba(
    partition: Partition,
    candidate: u64,
    mut sector: impl FnMut(u64, &mut [u8; SECTOR_SIZE]) -> Result<()>,
) -> Result<u64> {
    let volume = Volume::read(partition, false, &mut sector)?;
    if candidate == 0 || candidate >= volume.blocks || volume.blocks_per_group % 8 != 0 {
        return Err(b"ext4 discard candidate is outside the validated volume");
    }
    let per_group = u64::from(volume.blocks_per_group);
    let group = u32::try_from(candidate / per_group)
        .map_err(|_| b"ext4 block group overflow" as &[u8])?;
    let mut block = [0; BLOCK_SIZE];
    let descriptor = volume.group_descriptor(group, &mut block, &mut sector)?;
    let bitmap = u64::from(dword(descriptor, 0)) | (u64::from(dword(descriptor, 0x20)) << 32);
    let group_start = u64::from(group) * per_group;
    if word(descriptor, 0x12) & 2 != 0
        || bitmap == 0
        || !(group_start..(group_start + per_group).min(volume.blocks)).contains(&bitmap)
    {
        return Err(b"ext4 block bitmap is uninitialized or outside its group");
    }
    let expected = u32::from(word(descriptor, 0x18)) | (u32::from(word(descriptor, 0x38)) << 16);
    volume.read_block(bitmap, &mut block, &mut sector)?;
    if crc32c(
        volume.checksum_seed,
        &block[..volume.blocks_per_group as usize / 8],
    ) != expected
    {
        return Err(b"ext4 discard rejected a bad block bitmap checksum");
    }
    let bit = (candidate % per_group) as usize;
    if block[bit / 8] & (1 << (bit % 8)) != 0 {
        return Err(b"ext4 discard rejected an allocated block");
    }
    Ok(partition.first + candidate * SECTORS_PER_BLOCK)
}

fn directory_lookup(root: &Inode, block: &[u8; BLOCK_SIZE], name: &[u8]) -> Result<Option<u32>> {
    let end = BLOCK_SIZE - 12;
    if block[end..end + 8] != [0, 0, 0, 0, 12, 0, 0, 0xde]
        || crc32c(root.checksum_seed, &block[..end]) != dword(block, end + 8)
    {
        return Err(b"ext4 directory block checksum mismatch");
    }
    let mut offset = 0;
    while offset < end {
        let entry = &block[offset..end];
        if entry.len() < 8 {
            return Err(b"truncated ext4 directory entry");
        }
        let len = usize::from(word(entry, 4));
        let name_len = usize::from(entry[6]);
        if !(8..=entry.len()).contains(&len) || len % 4 != 0 || name_len > len - 8 {
            return Err(b"invalid ext4 directory record length");
        }
        let inode = dword(entry, 0);
        if inode != 0 && &entry[8..8 + name_len] == name {
            return Ok(Some(inode));
        }
        offset += len;
    }
    Ok(None)
}

fn word(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(bytes[offset..offset + 2].try_into().unwrap())
}

fn dword(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

pub(crate) fn crc32c(mut crc: u32, bytes: &[u8]) -> u32 {
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0x82f6_3b78 & 0_u32.wrapping_sub(crc & 1));
        }
    }
    crc
}
