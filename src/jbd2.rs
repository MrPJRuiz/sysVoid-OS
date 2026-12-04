//! Bounded checksummed JBD2 recovery; callers authorize every home block.

use crate::ext4::crc32c;

const MAGIC: u32 = 0xc03b_3998;
const DESCRIPTOR: u32 = 1;
const COMMIT: u32 = 2;
const SUPERBLOCK_V2: u32 = 4;
const BLOCK_SIZE: usize = 4096;
const MAX_TRANSACTIONS: usize = 16;
const MAX_BLOCKS: usize = 12;

pub enum Replay {
    Uncommitted,
    Committed(u32),
    #[cfg(feature = "ext4-journal-retire-self-test")]
    Empty,
}

#[cfg(all(
    feature = "ext4-journal-self-test",
    not(feature = "ext4-journal-multi-self-test")
))]
pub fn recover_block(
    expected_target: u64,
    journal_blocks: u64,
    filesystem_uuid: &[u8; 16],
    data: &mut [u8; BLOCK_SIZE],
    read: impl FnMut(u32, &mut [u8; BLOCK_SIZE]) -> Result<(), &'static [u8]>,
) -> Result<Replay, &'static [u8]> {
    recover_blocks(
        &[expected_target],
        journal_blocks,
        filesystem_uuid,
        core::slice::from_mut(data),
        read,
    )
}

/// Apply committed updates to initialized home-block snapshots. An individual
/// transaction is published only after every payload checksum has passed.
pub fn recover_blocks(
    expected_targets: &[u64],
    journal_blocks: u64,
    filesystem_uuid: &[u8; 16],
    data: &mut [[u8; BLOCK_SIZE]],
    mut read: impl FnMut(u32, &mut [u8; BLOCK_SIZE]) -> Result<(), &'static [u8]>,
) -> Result<Replay, &'static [u8]> {
    if expected_targets.is_empty()
        || expected_targets.len() > MAX_BLOCKS
        || data.len() != expected_targets.len()
        || expected_targets
            .iter()
            .enumerate()
            .any(|(index, target)| expected_targets[..index].contains(target))
    {
        return Err(b"invalid JBD2 authorized recovery targets");
    }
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
        let mut destinations = [0; MAX_BLOCKS];
        let mut checksums = [0; MAX_BLOCKS];
        let mut escaped = [false; MAX_BLOCKS];
        let mut count = 0;
        let mut offset = 12;
        loop {
            if count == MAX_BLOCKS || offset + 16 > BLOCK_SIZE - 4 {
                return Err(b"JBD2 descriptor exceeds recovery block limit");
            }
            let target = u64::from(be(&block, offset)) | u64::from(be(&block, offset + 8)) << 32;
            let flags = be(&block, offset + 4);
            if flags & !0xb != 0 || (count == 0 && flags & 2 != 0) {
                return Err(b"unsupported JBD2 descriptor flags");
            }
            let destination = expected_targets
                .iter()
                .position(|&allowed| allowed == target)
                .ok_or(b"unauthorized JBD2 recovery target" as &[u8])?;
            if destinations[..count].contains(&destination) {
                return Err(b"duplicate JBD2 recovery target");
            }
            destinations[count] = destination;
            checksums[count] = be(&block, offset + 12);
            escaped[count] = flags & 1 != 0;
            offset += 16;
            if flags & 2 == 0 {
                if offset + 16 > BLOCK_SIZE - 4 || &block[offset..offset + 16] != filesystem_uuid {
                    return Err(b"JBD2 descriptor UUID mismatch");
                }
                offset += 16;
            }
            count += 1;
            if flags & 8 != 0 {
                break;
            }
        }
        if end - first - consumed < count as u32 + 2 {
            return Err(b"JBD2 transaction exceeds log bounds");
        }
        let mut commit_slot = advance(cursor);
        for _ in 0..count {
            commit_slot = advance(commit_slot);
        }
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

        // Stage the complete transaction before publishing any recovered block.
        let mut pending = [[0; BLOCK_SIZE]; MAX_BLOCKS];
        let mut data_slot = advance(cursor);
        for index in 0..count {
            read(data_slot, &mut pending[index])?;
            if crc32c(crc32c(seed, &sequence.to_be_bytes()), &pending[index]) != checksums[index] {
                return Err(b"JBD2 data checksum mismatch");
            }
            if escaped[index] {
                if pending[index][..4] != [0; 4] {
                    return Err(b"invalid escaped JBD2 data block");
                }
                pending[index][..4].copy_from_slice(&MAGIC.to_be_bytes());
            }
            data_slot = advance(data_slot);
        }
        for index in 0..count {
            data[destinations[index]].copy_from_slice(&pending[index]);
        }
        recovered = true;
        cursor = advance(commit_slot);
        consumed += count as u32 + 2;
        sequence = sequence.wrapping_add(1);
    }
    Err(b"JBD2 transaction count exceeds recovery limit")
}

#[cfg(all(
    feature = "ext4-journal-retire-self-test",
    not(feature = "ext4-journal-publish-self-test")
))]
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

/// Encode a bounded transaction. The caller must flush descriptor/data before
/// writing the commit record, then flush again before checkpointing home blocks.
#[cfg(any(feature = "ext4-journal-publish-self-test", feature = "ext4-mutation"))]
pub fn encode_transaction(
    uuid: &[u8; 16],
    sequence: u32,
    targets: &[u64],
    data: &[[u8; BLOCK_SIZE]],
    stored: &mut [[u8; BLOCK_SIZE]],
    descriptor: &mut [u8; BLOCK_SIZE],
    commit: &mut [u8; BLOCK_SIZE],
) -> Result<(), &'static [u8]> {
    if targets.is_empty()
        || targets.len() > MAX_BLOCKS
        || targets.len() != data.len()
        || stored.len() != data.len()
        || targets
            .iter()
            .enumerate()
            .any(|(index, target)| targets[..index].contains(target))
    {
        return Err(b"invalid JBD2 transaction targets");
    }
    descriptor.fill(0);
    commit.fill(0);
    let header = |block: &mut [u8; BLOCK_SIZE], kind: u32| {
        block[..4].copy_from_slice(&MAGIC.to_be_bytes());
        block[4..8].copy_from_slice(&kind.to_be_bytes());
        block[8..12].copy_from_slice(&sequence.to_be_bytes());
    };
    header(descriptor, DESCRIPTOR);
    header(commit, COMMIT);
    let seed = crc32c(!0, uuid);
    let mut offset = 12;
    for (index, &target) in targets.iter().enumerate() {
        stored[index].copy_from_slice(&data[index]);
        let escaped = be(&stored[index], 0) == MAGIC;
        if escaped {
            stored[index][..4].fill(0);
        }
        let flags: u32 = u32::from(escaped)
            | if index == 0 { 0 } else { 2 }
            | if index + 1 == targets.len() { 8 } else { 0 };
        descriptor[offset..offset + 4].copy_from_slice(&(target as u32).to_be_bytes());
        descriptor[offset + 4..offset + 8].copy_from_slice(&flags.to_be_bytes());
        descriptor[offset + 8..offset + 12].copy_from_slice(&((target >> 32) as u32).to_be_bytes());
        let checksum = crc32c(crc32c(seed, &sequence.to_be_bytes()), &stored[index]);
        descriptor[offset + 12..offset + 16].copy_from_slice(&checksum.to_be_bytes());
        offset += 16;
        if index == 0 {
            descriptor[offset..offset + 16].copy_from_slice(uuid);
            offset += 16;
        }
    }
    let checksum = crc32c(seed, descriptor);
    descriptor[BLOCK_SIZE - 4..].copy_from_slice(&checksum.to_be_bytes());
    let checksum = crc32c(seed, commit);
    commit[16..20].copy_from_slice(&checksum.to_be_bytes());
    Ok(())
}
