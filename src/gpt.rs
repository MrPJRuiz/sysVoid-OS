//! Read-only GPT discovery for 512-byte logical blocks.

pub const BLOCK_SIZE: usize = 512;
const ENTRY_SIZE: usize = 128;
const MAX_ENTRIES: usize = 128;
const EFI_SYSTEM_PARTITION: [u8; 16] = [
    0x28, 0x73, 0x2a, 0xc1, 0x1f, 0xf8, 0xd2, 0x11, 0xba, 0x4b, 0x00, 0xa0, 0xc9, 0x3e, 0xc9, 0x3b,
];

#[derive(Clone, Copy)]
pub struct Partition {
    pub first: u64,
    pub last: u64,
}

pub fn find_efi_partition(
    blocks: u64,
    mut read: impl FnMut(u64, &mut [u8; BLOCK_SIZE]) -> Result<(), &'static [u8]>,
) -> Result<Partition, &'static [u8]> {
    let mut block = [0; BLOCK_SIZE];
    read(1, &mut block)?;
    let header_size = word(&block, 12) as usize;
    if &block[..8] != b"EFI PART"
        || word(&block, 8) != 0x0001_0000
        || !(92..=BLOCK_SIZE).contains(&header_size)
        || word(&block, 20) != 0
        || qword(&block, 24) != 1
    {
        return Err(b"unsupported primary GPT header");
    }
    let header_crc = word(&block, 16);
    block[16..20].fill(0);
    if !crc32_extend(!0, &block[..header_size]) != header_crc {
        return Err(b"GPT header checksum mismatch");
    }

    let backup = qword(&block, 32);
    let first_usable = qword(&block, 40);
    let last_usable = qword(&block, 48);
    let start = qword(&block, 72);
    let count = word(&block, 80) as usize;
    if word(&block, 84) != ENTRY_SIZE as u32 || !(1..=MAX_ENTRIES).contains(&count) {
        return Err(b"unsupported GPT partition entry layout");
    }
    let length = count * ENTRY_SIZE;
    let table_blocks = length.div_ceil(BLOCK_SIZE) as u64;
    if backup.checked_add(1) != Some(blocks)
        || start < 2
        || start
            .checked_add(table_blocks)
            .is_none_or(|end| end > first_usable)
        || first_usable > last_usable
        || last_usable >= backup.saturating_sub(table_blocks)
    {
        return Err(b"GPT ranges exceed the namespace layout");
    }

    let table_crc = word(&block, 88);
    let mut crc = !0;
    let mut efi_partition = None;
    for index in 0..table_blocks {
        read(start + index, &mut block)?;
        let bytes = (length - index as usize * BLOCK_SIZE).min(BLOCK_SIZE);
        crc = crc32_extend(crc, &block[..bytes]);
        for entry in block[..bytes].chunks_exact(ENTRY_SIZE) {
            if entry[..16] != EFI_SYSTEM_PARTITION {
                continue;
            }
            let first = qword(entry, 32);
            let last = qword(entry, 40);
            if first_usable <= first && first <= last && last <= last_usable {
                efi_partition.get_or_insert(Partition { first, last });
            }
        }
    }
    if !crc != table_crc {
        return Err(b"GPT partition array checksum mismatch");
    }
    efi_partition.ok_or(b"GPT has no usable EFI System Partition")
}

fn word(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

fn qword(bytes: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes(bytes[offset..offset + 8].try_into().unwrap())
}

fn crc32_extend(mut crc: u32, bytes: &[u8]) -> u32 {
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & 0_u32.wrapping_sub(crc & 1));
        }
    }
    crc
}
