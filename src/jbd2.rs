//! Read-only recovery of a bounded checksummed JBD2 log.

use crate::ext4::crc32c;

const MAGIC: u32 = 0xc03b_3998;
const DESCRIPTOR: u32 = 1;
const COMMIT: u32 = 2;
const SUPERBLOCK_V2: u32 = 4;
const BLOCK_SIZE: usize = 4096;
const MAX_TRANSACTIONS: usize = 16;

pub enum Replay {
    Uncommitted,
    Committed(u32),
    #[cfg(feature = "ext4-journal-retire-self-test")]
    Empty,
}

pub fn recover_block(
    expected_target: u64,
    journal_blocks: u64,
    filesystem_uuid: &[u8; 16],
    data: &mut [u8; BLOCK_SIZE],
    mut read: impl FnMut(u32, &mut [u8; BLOCK_SIZE]) -> Result<(), &'static [u8]>,
) -> Result<Replay, &'static [u8]> {
    let mut block = [0; BLOCK_SIZE];
    read(0, &mut block)?;
    if be(&block, 0) != MAGIC || be(&block, 4) != SUPERBLOCK_V2 {
        return Err(b"unsupported JBD2 superblock");
    }
    verify_checksum(
        !0,
        &mut block[..1024],
        0xfc,
        b"JBD2 superblock checksum mismatch",
    )?;
    let end = be(&block, 16);
    let first = be(&block, 20);
    let mut sequence = be(&block, 24);
    let mut cursor = be(&block, 28);
    if be(&block, 12) != BLOCK_SIZE as u32
        || u64::from(end) != journal_blocks
        || first == 0
        || end.checked_sub(first).is_none_or(|length| length < 4)
        || be(&block, 32) != 0
        || be(&block, 36) != 0
        || be(&block, 40) != 0x12 // 64-bit block tags and checksum v3.
        || be(&block, 44) != 0
        || &block[48..64] != filesystem_uuid
        || be(&block, 64) != 1
        || block[80] != 4
    // CRC32C.
    {
        return Err(b"unsupported JBD2 features or log geometry");
    }
    #[cfg(feature = "ext4-journal-retire-self-test")]
    if cursor == 0 {
        return Ok(Replay::Empty);
    }
    if !(first..end).contains(&cursor) {
        return Err(b"JBD2 cursor lies outside the log");
    }
    let seed = crc32c(!0, filesystem_uuid);
    let advance = |position| {
        if position + 1 == end {
            first
        } else {
            position + 1
        }
    };
    let mut recovered = false;
    let mut consumed = 0;
    for index in 0..=MAX_TRANSACTIONS {
        if consumed >= end - first {
            return Err(b"JBD2 log has no end marker");
        }
        read(cursor, &mut block)?;
        if block.iter().all(|&byte| byte == 0) {
            return Ok(if recovered {
                Replay::Committed(sequence)
            } else {
                Replay::Uncommitted
            });
        }
        if index == MAX_TRANSACTIONS {
            break;
        }
        if end - first - consumed < 3 {
            return Err(b"JBD2 transaction exceeds log bounds");
        }
        verify_record(&block, DESCRIPTOR, sequence)?;
        verify_checksum(
            seed,
            &mut block,
            BLOCK_SIZE - 4,
            b"JBD2 descriptor checksum mismatch",
        )?;
        let target = u64::from(be(&block, 12)) | u64::from(be(&block, 20)) << 32;
        if target != expected_target || be(&block, 16) != 8 || &block[28..44] != filesystem_uuid {
            return Err(b"unsupported JBD2 descriptor tag or recovery target");
        }
        let expected = be(&block, 24);
        let data_slot = advance(cursor);
        let commit_slot = advance(data_slot);
        read(commit_slot, &mut block)?;
        if block.iter().all(|&byte| byte == 0) {
            return Ok(if recovered {
                Replay::Committed(sequence)
            } else {
                Replay::Uncommitted
            });
        }
        verify_record(&block, COMMIT, sequence)?;
        verify_checksum(seed, &mut block, 16, b"JBD2 commit checksum mismatch")?;

        read(data_slot, data)?;
        if crc32c(crc32c(seed, &sequence.to_be_bytes()), data) != expected {
            return Err(b"JBD2 data checksum mismatch");
        }
        recovered = true;
        cursor = advance(commit_slot);
        consumed += 3;
        sequence = sequence.wrapping_add(1);
    }
    Err(b"JBD2 transaction count exceeds recovery limit")
}

#[cfg(feature = "ext4-journal-retire-self-test")]
pub fn retire_header(block: &mut [u8; BLOCK_SIZE], sequence: u32) {
    // This header was validated by recover_block before any disk writes.
    block[24..28].copy_from_slice(&sequence.to_be_bytes());
    block[28..32].fill(0);
    block[0xfc..0x100].fill(0);
    let checksum = crc32c(!0, &block[..1024]);
    block[0xfc..0x100].copy_from_slice(&checksum.to_be_bytes());
}

fn be(block: &[u8], offset: usize) -> u32 {
    u32::from_be_bytes(block[offset..offset + 4].try_into().unwrap())
}

fn verify_record(block: &[u8], kind: u32, sequence: u32) -> Result<(), &'static [u8]> {
    if be(block, 0) != MAGIC || be(block, 4) != kind || be(block, 8) != sequence {
        return Err(b"unexpected JBD2 record or sequence");
    }
    Ok(())
}

fn verify_checksum(
    seed: u32,
    bytes: &mut [u8],
    offset: usize,
    error: &'static [u8],
) -> Result<(), &'static [u8]> {
    let expected = be(bytes, offset);
    bytes[offset..offset + 4].fill(0);
    if crc32c(seed, bytes) != expected {
        return Err(error);
    }
    Ok(())
}
