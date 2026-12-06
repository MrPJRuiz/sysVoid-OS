//! Bounded internal-pointer DIR64 relocation into data staging, before mapping.
use crate::pe;
const MAX_PATCHES: usize = 512;
const MAX_BLOCKS: usize = 128;
const MAX_DIRECTORY: usize = 16 * 1024;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Image(pe::Error),
    Missing,
    Stripped,
    Bounds,
    Block,
    Type,
    Target,
    Overlap,
    Limit,
    Pointer,
}
#[derive(Clone, Copy)]
struct Patch {
    at: usize,
    value: u64,
}
/// Validates the entire table before touching output. No executable mapping is changed.
pub fn stage(image: &pe::Image<'_>, base: u64, output: &mut [u8]) -> Result<usize, Error> {
    let mut patches = [Patch { at: 0, value: 0 }; MAX_PATCHES];
    let mut count = 0;
    let directory = image.directory(5).filter(|d| d.size != 0);
    if base != image.preferred_base() && image.relocations_stripped() {
        return Err(Error::Stripped);
    }
    if base
        .checked_add(image.image_size() as u64)
        .is_none_or(|end| end > 0x8000_0000_0000)
    {
        return Err(Error::Bounds);
    }
    if let Some(d) = directory {
        if image.relocations_stripped() {
            return Err(Error::Stripped);
        }
        if d.address % 4 != 0 {
            return Err(Error::Block);
        }
        if d.size as usize > MAX_DIRECTORY {
            return Err(Error::Limit);
        }
        let bytes = image.rva_bytes(d.address, d.size).map_err(Error::Image)?;
        let mut cursor = 0;
        let mut blocks = 0;
        while cursor < bytes.len() {
            blocks += 1;
            if blocks > MAX_BLOCKS {
                return Err(Error::Limit);
            }
            let h = bytes.get(cursor..cursor + 8).ok_or(Error::Block)?;
            let page = u32::from_le_bytes(h[..4].try_into().unwrap());
            let size = u32::from_le_bytes(h[4..].try_into().unwrap()) as usize;
            if page % 4096 != 0 || page as usize >= image.image_size() || size < 8 || size % 4 != 0
            {
                return Err(Error::Block);
            }
            let end = cursor
                .checked_add(size)
                .filter(|&n| n <= bytes.len())
                .ok_or(Error::Block)?;
            for entry in bytes[cursor + 8..end].chunks_exact(2) {
                let word = u16::from_le_bytes(entry.try_into().unwrap());
                let kind = word >> 12;
                if kind == 0 {
                    continue;
                }
                if kind != 10 {
                    return Err(Error::Type);
                }
                let offset = u32::from(word & 0xfff);
                if offset > 4088 {
                    return Err(Error::Target);
                }
                let at = page.checked_add(offset).ok_or(Error::Target)?;
                let target_end = at.checked_add(8).ok_or(Error::Target)?;
                if !image.sections().any(|s| {
                    s.readable()
                        && at >= s.rva
                        && s.rva
                            .checked_add(s.raw_size)
                            .is_some_and(|end| target_end <= end)
                }) {
                    return Err(Error::Target);
                }
                let dir_end = d.address.checked_add(d.size).ok_or(Error::Bounds)?;
                if at < dir_end && d.address < target_end {
                    return Err(Error::Overlap);
                }
                if patches[..count]
                    .iter()
                    .any(|p| (at as usize) < p.at + 8 && p.at < target_end as usize)
                {
                    return Err(Error::Overlap);
                }
                let value = u64::from_le_bytes(
                    image
                        .rva_bytes(at, 8)
                        .map_err(Error::Image)?
                        .try_into()
                        .unwrap(),
                );
                let relative = value
                    .checked_sub(image.preferred_base())
                    .filter(|&r| r < image.image_size() as u64)
                    .ok_or(Error::Pointer)?;
                let value = base.checked_add(relative).ok_or(Error::Pointer)?;
                if count == MAX_PATCHES {
                    return Err(Error::Limit);
                }
                patches[count] = Patch {
                    at: at as usize,
                    value,
                };
                count += 1;
            }
            cursor = end;
        }
        if base != image.preferred_base() && count == 0 {
            return Err(Error::Missing);
        }
    } else if base != image.preferred_base() {
        return Err(Error::Missing);
    }
    image.stage_into(output).map_err(Error::Image)?;
    for p in &patches[..count] {
        output[p.at..p.at + 8].copy_from_slice(&p.value.to_le_bytes());
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    const SAMPLE: &[u8] = include_bytes!("../assets/pe/relocated.exe");
    fn headers(b: &[u8]) -> (usize, usize) {
        let p = u32::from_le_bytes(b[60..64].try_into().unwrap()) as usize;
        (p, p + 24)
    }
    fn file_offset(b: &[u8], rva: u32) -> usize {
        let image = pe::Image::parse(b).unwrap();
        let s = image
            .sections()
            .find(|s| rva >= s.rva && rva < s.rva + s.raw_size)
            .unwrap();
        (s.raw_offset + rva - s.rva) as usize
    }
    fn refused(b: &[u8]) {
        let image = pe::Image::parse(b).unwrap();
        let mut out = vec![0xa5; image.image_size()];
        assert!(stage(&image, 0x7f8000010000, &mut out).is_err());
        assert!(out.iter().all(|&x| x == 0xa5));
    }
    #[test]
    fn positive_negative_and_zero_delta_patch_code_and_data_without_touching_source() {
        let image = pe::Image::parse(SAMPLE).unwrap();
        for base in [0x7f8000010000, 0x100000000, image.preferred_base()] {
            let mut out = vec![0xa5; image.image_size() + 32];
            assert_eq!(
                stage(&image, base, &mut out[16..16 + image.image_size()]),
                Ok(2)
            );
            let mapped = &out[16..16 + image.image_size()];
            assert_eq!(
                u64::from_le_bytes(mapped[0x1002..0x100a].try_into().unwrap()),
                base + 0x2000
            );
            assert_eq!(
                u64::from_le_bytes(mapped[0x2000..0x2008].try_into().unwrap()),
                base + 0x2008
            );
            assert_eq!(&mapped[0x2008..0x200c], &41u32.to_le_bytes());
            assert!(
                out[..16]
                    .iter()
                    .chain(out[16 + image.image_size()..].iter())
                    .all(|&b| b == 0xa5)
            );
        }
        assert_eq!(
            u64::from_le_bytes(SAMPLE[0x202..0x20a].try_into().unwrap()),
            image.preferred_base() + 0x2000
        );
        let mut out = vec![0xa5; image.image_size() - 1];
        assert!(stage(&image, 0x7f8000010000, &mut out).is_err());
        assert!(out.iter().all(|&b| b == 0xa5));
    }
    #[test]
    fn rejects_bad_blocks_types_targets_overlaps_and_external_pointers_atomically() {
        let (_, o) = headers(SAMPLE);
        let d = pe::Image::parse(SAMPLE).unwrap().directory(5).unwrap();
        let raw = file_offset(SAMPLE, d.address);
        for (relative, value) in [
            (4, 0u32),
            (4, 7),
            (4, 10),
            (4, 28),
            (0, 0x1001),
            (0, 0xfffff000),
            (0, 0),
        ] {
            let mut b = SAMPLE.to_vec();
            b[raw + relative..raw + relative + 4].copy_from_slice(&value.to_le_bytes());
            refused(&b);
        }
        for word in [0x3002u16, 0xafff] {
            let mut b = SAMPLE.to_vec();
            b[raw + 8..raw + 10].copy_from_slice(&word.to_le_bytes());
            refused(&b);
        }
        for word in [0xa002u16, 0xa006] {
            let mut b = SAMPLE.to_vec();
            b[raw + 12..raw + 16].copy_from_slice(&0x1000u32.to_le_bytes());
            b[raw + 20..raw + 22].copy_from_slice(&word.to_le_bytes());
            refused(&b);
        }
        let mut b = SAMPLE.to_vec();
        b[raw..raw + 4].copy_from_slice(&d.address.to_le_bytes());
        b[raw + 8..raw + 10].copy_from_slice(&0xa000u16.to_le_bytes());
        refused(&b);
        let mut b = SAMPLE.to_vec();
        b[0x202..0x20a].copy_from_slice(&u64::MAX.to_le_bytes());
        refused(&b);
        let mut b = SAMPLE.to_vec();
        b[o + 112 + 5 * 8..o + 120 + 5 * 8].fill(0);
        refused(&b);
        let (p, _) = headers(SAMPLE);
        let mut b = SAMPLE.to_vec();
        b[p + 22] |= 1;
        refused(&b);
        let mut b = SAMPLE.to_vec();
        b[o + 116 + 5 * 8..o + 120 + 5 * 8].copy_from_slice(&23u32.to_le_bytes());
        refused(&b);
    }
    #[test]
    fn directory_block_and_patch_budgets_are_enforced_before_writes() {
        let (p, o) = headers(SAMPLE);
        let table = o + u16::from_le_bytes(SAMPLE[p + 20..p + 22].try_into().unwrap()) as usize;
        for size in [129 * 8, MAX_DIRECTORY + 4] {
            let mut b = SAMPLE.to_vec();
            let raw_size = size.div_ceil(512) * 512;
            b.resize(1536 + raw_size, 0);
            b[table + 88..table + 92].copy_from_slice(&(size as u32).to_le_bytes());
            b[table + 96..table + 100].copy_from_slice(&(raw_size as u32).to_le_bytes());
            b[o + 56..o + 60]
                .copy_from_slice(&((0x3000 + size).div_ceil(4096) as u32 * 4096).to_le_bytes());
            b[o + 116 + 5 * 8..o + 120 + 5 * 8].copy_from_slice(&(size as u32).to_le_bytes());
            if size == 129 * 8 {
                for block in b[1536..1536 + size].chunks_exact_mut(8) {
                    block[..4].copy_from_slice(&0x1000u32.to_le_bytes());
                    block[4..].copy_from_slice(&8u32.to_le_bytes());
                }
            }
            let image = pe::Image::parse(&b).unwrap();
            let mut out = vec![0xa5; image.image_size()];
            assert_eq!(stage(&image, 0x7f8000010000, &mut out), Err(Error::Limit));
            assert!(out.iter().all(|&b| b == 0xa5));
        }
        let mut b = SAMPLE.to_vec();
        b.resize(5120 + 1536, 0);
        b[table + 48..table + 52].copy_from_slice(&4096u32.to_le_bytes());
        b[table + 56..table + 60].copy_from_slice(&4096u32.to_le_bytes());
        b[table + 88..table + 92].copy_from_slice(&1044u32.to_le_bytes());
        b[table + 96..table + 100].copy_from_slice(&1536u32.to_le_bytes());
        b[table + 100..table + 104].copy_from_slice(&5120u32.to_le_bytes());
        b[o + 116 + 5 * 8..o + 120 + 5 * 8].copy_from_slice(&1044u32.to_le_bytes());
        for value in b[1024..5120].chunks_exact_mut(8) {
            value.copy_from_slice(&0x140002008u64.to_le_bytes());
        }
        b[5120..5132].copy_from_slice(&SAMPLE[1536..1548]);
        b[5132..5136].copy_from_slice(&0x2000u32.to_le_bytes());
        b[5136..5140].copy_from_slice(&1032u32.to_le_bytes());
        for (i, word) in b[5140..6164].chunks_exact_mut(2).enumerate() {
            word.copy_from_slice(&(0xa000 | ((i * 8) as u16)).to_le_bytes());
        }
        let image = pe::Image::parse(&b).unwrap();
        let mut out = vec![0xa5; image.image_size()];
        assert_eq!(stage(&image, 0x7f8000010000, &mut out), Err(Error::Limit));
        assert!(out.iter().all(|&b| b == 0xa5));
    }
    #[test]
    fn bounded_mutations_never_panic_or_partially_change_rejected_destinations() {
        for i in 0..4096usize {
            let mut b = SAMPLE.to_vec();
            let at = (i * 811 + 17) % b.len();
            b[at] ^= (i as u8).wrapping_mul(37) | 1;
            if let Ok(image) = pe::Image::parse(&b) {
                let mut out = vec![0xa5; image.image_size()];
                if stage(&image, 0x7f8000010000, &mut out).is_err() {
                    assert!(out.iter().all(|&x| x == 0xa5));
                }
            }
        }
    }
}
