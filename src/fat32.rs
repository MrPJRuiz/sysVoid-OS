//! Read-only FAT32 root directory access on 512-byte logical blocks.

use crate::gpt::{BLOCK_SIZE, Partition};

const ENTRY_SIZE: usize = 32;
const MAX_ROOT_CLUSTERS: usize = 128;
const FAT_MASK: u32 = 0x0fff_ffff;

struct Volume {
    partition: Partition,
    fat: u64,
    data: u64,
    sectors_per_cluster: u64,
    clusters: u32,
    root: u32,
}

impl Volume {
    fn parse(partition: Partition, boot: &[u8; BLOCK_SIZE]) -> Result<Self, &'static [u8]> {
        let sectors_per_cluster = u64::from(boot[13]);
        let reserved = u64::from(word(boot, 14));
        let copies = u64::from(boot[16]);
        let sectors = u64::from(dword(boot, 32));
        let fat_size = u64::from(dword(boot, 36));
        let flags = word(boot, 40);
        let active = if flags & 0x80 == 0 {
            0
        } else {
            u64::from(flags & 0x0f)
        };
        if boot[510..] != [0x55, 0xaa]
            || usize::from(word(boot, 11)) != BLOCK_SIZE
            || !sectors_per_cluster.is_power_of_two()
            || sectors_per_cluster > 128
            || reserved == 0
            || !(1..=2).contains(&copies)
            || word(boot, 17) != 0
            || word(boot, 19) != 0
            || word(boot, 22) != 0
            || word(boot, 42) != 0
            || fat_size == 0
            || active >= copies
            || sectors > partition.last - partition.first + 1
        {
            return Err(b"unsupported FAT32 boot sector");
        }
        let data = reserved + copies * fat_size;
        let clusters = sectors
            .checked_sub(data)
            .ok_or(b"FAT32 metadata exceeds volume" as &[u8])?
            / sectors_per_cluster;
        if !(65_525..=0x0fff_ffed).contains(&clusters)
            || clusters + 2 > fat_size * (BLOCK_SIZE / 4) as u64
        {
            return Err(b"invalid FAT32 cluster count");
        }
        Ok(Self {
            partition,
            fat: reserved + active * fat_size,
            data,
            sectors_per_cluster,
            clusters: clusters as u32,
            root: dword(boot, 44),
        })
    }

    fn cluster_start(&self, cluster: u32) -> Result<u64, &'static [u8]> {
        if !(2..self.clusters + 2).contains(&cluster) {
            return Err(b"FAT32 cluster is outside the data region");
        }
        Ok(self.partition.first + self.data + u64::from(cluster - 2) * self.sectors_per_cluster)
    }

    fn next(
        &self,
        cluster: u32,
        read: &mut impl FnMut(u64, &mut [u8; BLOCK_SIZE]) -> Result<(), &'static [u8]>,
        block: &mut [u8; BLOCK_SIZE],
    ) -> Result<Option<u32>, &'static [u8]> {
        self.cluster_start(cluster)?;
        let offset = u64::from(cluster) * 4;
        read(
            self.partition.first + self.fat + offset / BLOCK_SIZE as u64,
            block,
        )?;
        let next = dword(block, (offset % BLOCK_SIZE as u64) as usize) & FAT_MASK;
        if next >= 0x0fff_fff8 {
            return Ok(None);
        }
        self.cluster_start(next)?;
        Ok(Some(next))
    }
}

pub fn read_root_file(
    partition: Partition,
    name: &[u8; 11],
    output: &mut [u8],
    mut read: impl FnMut(u64, &mut [u8; BLOCK_SIZE]) -> Result<(), &'static [u8]>,
) -> Result<usize, &'static [u8]> {
    let mut block = [0; BLOCK_SIZE];
    read(partition.first, &mut block)?;
    let volume = Volume::parse(partition, &block)?;
    let mut cluster = volume.root;

    for _ in 0..MAX_ROOT_CLUSTERS {
        let start = volume.cluster_start(cluster)?;
        for sector in 0..volume.sectors_per_cluster {
            read(start + sector, &mut block)?;
            for entry in block.chunks_exact(ENTRY_SIZE) {
                if entry[0] == 0 {
                    return Err(b"FAT32 root file is missing");
                }
                if entry[0] != 0xe5 && entry[11] & 0x18 == 0 && &entry[..11] == name {
                    let first = u32::from(word(entry, 20)) << 16 | u32::from(word(entry, 26));
                    let size = dword(entry, 28) as usize;
                    let output = output
                        .get_mut(..size)
                        .ok_or(b"FAT32 file exceeds probe buffer" as &[u8])?;
                    read_file(&volume, first, output, &mut read, &mut block)?;
                    return Ok(size);
                }
            }
        }
        cluster = volume
            .next(cluster, &mut read, &mut block)?
            .ok_or(b"FAT32 root file is missing" as &[u8])?;
    }
    Err(b"FAT32 root directory exceeds probe limit")
}

fn read_file(
    volume: &Volume,
    mut cluster: u32,
    mut output: &mut [u8],
    read: &mut impl FnMut(u64, &mut [u8; BLOCK_SIZE]) -> Result<(), &'static [u8]>,
    block: &mut [u8; BLOCK_SIZE],
) -> Result<(), &'static [u8]> {
    while !output.is_empty() {
        let start = volume.cluster_start(cluster)?;
        for sector in 0..volume.sectors_per_cluster {
            read(start + sector, block)?;
            let count = output.len().min(BLOCK_SIZE);
            let (destination, rest) = output.split_at_mut(count);
            destination.copy_from_slice(&block[..count]);
            output = rest;
            if output.is_empty() {
                if volume.next(cluster, read, block)?.is_some() {
                    return Err(b"FAT32 file chain is longer than its declared size");
                }
                return Ok(());
            }
        }
        cluster = volume
            .next(cluster, read, block)?
            .ok_or(b"FAT32 file chain ended early" as &[u8])?;
    }
    Ok(())
}

fn word(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(bytes[offset..offset + 2].try_into().unwrap())
}

fn dword(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}
