//! Bounded PE32+ application inspection and data-only staging. No execution or imports.
pub const MAX_SECTIONS: usize = 96;
pub const MAX_IMAGE_SIZE: usize = 64 * 1024 * 1024;
const READ: u32 = 0x4000_0000;
const WRITE: u32 = 0x8000_0000;
const EXECUTE: u32 = 0x2000_0000;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Truncated,
    Signature,
    Architecture,
    NotApplication,
    NotLibrary,
    Subsystem,
    Header,
    Alignment,
    ImageSize,
    Section,
    Overlap,
    Entry,
    Directory,
    UnbackedRva,
    DestinationSize,
    WritableExecutable,
}
type Result<T> = core::result::Result<T, Error>;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subsystem {
    Gui,
    Console,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Section {
    pub name: [u8; 8],
    pub rva: u32,
    pub virtual_size: u32,
    pub raw_offset: u32,
    pub raw_size: u32,
    pub characteristics: u32,
}
impl Section {
    pub fn readable(self) -> bool {
        self.characteristics & READ != 0
    }
    pub fn writable(self) -> bool {
        self.characteristics & WRITE != 0
    }
    pub fn executable(self) -> bool {
        self.characteristics & EXECUTE != 0
    }
    pub fn mapped_size(self) -> u32 {
        self.virtual_size.max(self.raw_size)
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Directory {
    pub address: u32,
    pub size: u32,
}
/// All fields used to stage data stay private and cannot be changed after validation.
pub struct Image<'a> {
    bytes: &'a [u8],
    base: u64,
    entry: u32,
    image_size: u32,
    headers_size: u32,
    subsystem: Subsystem,
    sections: [Section; MAX_SECTIONS],
    count: usize,
    directories: [Directory; 16],
    directory_count: usize,
    relocations_stripped: bool,
    library: bool,
}
fn bytes(data: &[u8], at: usize, len: usize) -> Result<&[u8]> {
    data.get(at..at.checked_add(len).ok_or(Error::Truncated)?)
        .ok_or(Error::Truncated)
}
fn word(data: &[u8], at: usize) -> Result<u16> {
    Ok(u16::from_le_bytes(bytes(data, at, 2)?.try_into().unwrap()))
}
fn dword(data: &[u8], at: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(bytes(data, at, 4)?.try_into().unwrap()))
}
fn qword(data: &[u8], at: usize) -> Result<u64> {
    Ok(u64::from_le_bytes(bytes(data, at, 8)?.try_into().unwrap()))
}
fn end(start: u32, len: u32) -> Result<u32> {
    start.checked_add(len).ok_or(Error::Section)
}
fn rounded(value: u32, alignment: u32) -> Result<u32> {
    value
        .checked_add(alignment - 1)
        .map(|v| v & !(alignment - 1))
        .ok_or(Error::ImageSize)
}
fn overlap(a: u32, alen: u32, b: u32, blen: u32) -> Result<bool> {
    Ok(alen != 0 && blen != 0 && a < end(b, blen)? && b < end(a, alen)?)
}
impl<'a> Image<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self> {
        Self::parse_kind(data, false, MAX_IMAGE_SIZE)
    }
    /// Explicit data inspection only; application entry paths continue to reject DLLs.
    pub fn inspect_dll(data: &'a [u8]) -> Result<Self> {
        Self::parse_kind(data, true, MAX_IMAGE_SIZE)
    }
    pub fn is_library(&self) -> bool {
        self.library
    }
    /// Hosted metadata inspection only. The kernel's admission and staging
    /// limits remain unchanged. No staging buffer is allocated by this method.
    #[cfg(not(target_os="uefi"))]
    pub fn inspect_large_host(data:&'a[u8],library:bool)->Result<Self>{
        Self::parse_kind(data,library,512*1024*1024)
    }
    fn parse_kind(data: &'a [u8], library: bool, limit:usize) -> Result<Self> {
        if bytes(data, 0, 2)? != b"MZ" {
            return Err(Error::Signature);
        }
        bytes(data, 0, 64)?;
        let pe = dword(data, 0x3c)? as usize;
        if pe < 64 || pe % 8 != 0 {
            return Err(Error::Header);
        }
        if bytes(data, pe, 4)? != b"PE\0\0" {
            return Err(Error::Signature);
        }
        let coff = bytes(data, pe.checked_add(4).ok_or(Error::Header)?, 20)?;
        if word(coff, 0)? != 0x8664 {
            return Err(Error::Architecture);
        }
        let count = usize::from(word(coff, 2)?);
        if !(1..=MAX_SECTIONS).contains(&count) {
            return Err(Error::Header);
        }
        let flags = word(coff, 18)?;
        if flags & 2 == 0 || flags & 0x100 != 0 || (flags & 0x2000 != 0) != library {
            return Err(if library {
                Error::NotLibrary
            } else {
                Error::NotApplication
            });
        }
        let opt_len = usize::from(word(coff, 16)?);
        let opt = bytes(data, pe + 24, opt_len)?;
        if opt_len < 112 {
            return Err(Error::Header);
        }
        if word(opt, 0)? != 0x20b {
            return Err(Error::Architecture);
        }
        let subsystem = match word(opt, 68)? {
            2 => Subsystem::Gui,
            3 => Subsystem::Console,
            _ => return Err(Error::Subsystem),
        };
        let section_alignment = dword(opt, 32)?;
        let file_alignment = dword(opt, 36)?;
        // Initial supported subset uses independent 4-KiB-or-larger section pages.
        if !(512..=65536).contains(&file_alignment)
            || !file_alignment.is_power_of_two()
            || !(4096..=2 * 1024 * 1024).contains(&section_alignment)
            || !section_alignment.is_power_of_two()
            || section_alignment < file_alignment
        {
            return Err(Error::Alignment);
        }
        let image_size = dword(opt, 56)?;
        let headers_size = dword(opt, 60)?;
        let base = qword(opt, 24)?;
        if image_size == 0
            || image_size as usize > limit
            || image_size % section_alignment != 0
            || base == 0
            || base % 65536 != 0
            || base
                .checked_add(u64::from(image_size))
                .is_none_or(|last| last > 0x0000_8000_0000_0000)
        {
            return Err(Error::ImageSize);
        }
        let table_at = (pe + 24).checked_add(opt_len).ok_or(Error::Header)?;
        let table = bytes(data, table_at, count * 40)?;
        if headers_size == 0
            || headers_size % file_alignment != 0
            || headers_size >= image_size
            || (headers_size as usize) < table_at + table.len()
        {
            return Err(Error::Header);
        }
        bytes(data, 0, headers_size as usize)?;
        let directory_count = dword(opt, 108)? as usize;
        if directory_count > 16 || 112 + directory_count * 8 > opt_len {
            return Err(Error::Directory);
        }
        let mut image = Self {
            bytes: data,
            base,
            entry: dword(opt, 16)?,
            image_size,
            headers_size,
            subsystem,
            sections: [Section::default(); MAX_SECTIONS],
            count,
            directories: [Directory::default(); 16],
            directory_count,
            relocations_stripped: flags & 1 != 0,
            library,
        };
        let first_rva = rounded(headers_size, section_alignment)?;
        for (i, h) in table.chunks_exact(40).enumerate() {
            let section = Section {
                name: h[..8].try_into().unwrap(),
                virtual_size: dword(h, 8)?,
                rva: dword(h, 12)?,
                raw_size: dword(h, 16)?,
                raw_offset: dword(h, 20)?,
                characteristics: dword(h, 36)?,
            };
            let mapped = section.mapped_size();
            if mapped == 0
                || section.rva < first_rva
                || section.rva % section_alignment != 0
                || rounded(end(section.rva, mapped)?, section_alignment)? > image_size
            {
                return Err(Error::Section);
            }
            if section.raw_size > 0 {
                if section.raw_offset < headers_size
                    || section.raw_offset % file_alignment != 0
                    || section.raw_size % file_alignment != 0
                {
                    return Err(Error::Section);
                }
                end(section.raw_offset, section.raw_size)?;
                bytes(data, section.raw_offset as usize, section.raw_size as usize)?;
            }
            for old in &image.sections[..i] {
                if overlap(
                    old.rva,
                    rounded(old.mapped_size(), section_alignment)?,
                    section.rva,
                    rounded(mapped, section_alignment)?,
                )? || overlap(
                    old.raw_offset,
                    old.raw_size,
                    section.raw_offset,
                    section.raw_size,
                )? {
                    return Err(Error::Overlap);
                }
            }
            if i > 0 && section.rva <= image.sections[i - 1].rva {
                return Err(Error::Section);
            }
            image.sections[i] = section;
        }
        if !library || image.entry != 0 {
            if !image.sections().any(|s| {
                s.executable()
                    && image.entry >= s.rva
                    && image.entry
                        < s.rva.saturating_add(if s.virtual_size == 0 {
                            s.raw_size
                        } else {
                            s.raw_size.min(s.virtual_size)
                        })
            }) {
                return Err(Error::Entry);
            }
            // Entry bytes must be file-backed, never a zero-filled virtual tail.
            image.rva_bytes(image.entry, 1)?;
        }
        for i in 0..directory_count {
            let dir = Directory {
                address: dword(opt, 112 + i * 8)?,
                size: dword(opt, 116 + i * 8)?,
            };
            if dir.size > 0 {
                if dir.address == 0 {
                    return Err(Error::Directory);
                }
                if i == 4 {
                    // Security directory uses a FILE OFFSET, not an RVA. No trust is inferred.
                    if dir.address % 8 != 0 || dir.size % 8 != 0 || dir.address < headers_size {
                        return Err(Error::Directory);
                    }
                    bytes(data, dir.address as usize, dir.size as usize)
                        .map_err(|_| Error::Directory)?;
                    for section in image.sections() {
                        if overlap(dir.address, dir.size, section.raw_offset, section.raw_size)? {
                            return Err(Error::Directory);
                        }
                    }
                } else {
                    image
                        .rva_bytes(dir.address, dir.size)
                        .map_err(|_| Error::Directory)?;
                }
            }
            image.directories[i] = dir;
        }
        Ok(image)
    }
    pub fn preferred_base(&self) -> u64 {
        self.base
    }
    pub fn entry_rva(&self) -> u32 {
        self.entry
    }
    pub fn image_size(&self) -> usize {
        self.image_size as usize
    }
    pub fn headers_size(&self) -> usize {
        self.headers_size as usize
    }
    pub fn subsystem(&self) -> Subsystem {
        self.subsystem
    }
    pub fn sections(&self) -> impl Iterator<Item = Section> + '_ {
        self.sections[..self.count].iter().copied()
    }
    pub fn relocations_stripped(&self) -> bool {
        self.relocations_stripped
    }
    /// Index 4 (security) is a file offset; other addresses are RVAs.
    /// Presence does not imply usable imports, valid inner structures or signature trust.
    pub fn directory(&self, index: usize) -> Option<Directory> {
        (index < self.directory_count).then(|| self.directories[index])
    }
    /// Translate only one wholly file-backed range, not a pointer or virtual padding.
    pub fn rva_bytes(&self, rva: u32, len: u32) -> Result<&'a [u8]> {
        if len == 0 {
            return Err(Error::UnbackedRva);
        }
        let last = rva.checked_add(len).ok_or(Error::UnbackedRva)?;
        if last <= self.headers_size {
            return bytes(self.bytes, rva as usize, len as usize);
        }
        for s in self.sections() {
            if rva >= s.rva && last <= s.rva.checked_add(s.raw_size).ok_or(Error::UnbackedRva)? {
                return bytes(
                    self.bytes,
                    (s.raw_offset + (rva - s.rva)) as usize,
                    len as usize,
                );
            }
        }
        Err(Error::UnbackedRva)
    }
    /// Copies an image layout as DATA. Does not relocate, bind, map or execute anything.
    /// Failed size or W^X checks leave the caller's destination unchanged.
    pub fn stage_into(&self, output: &mut [u8]) -> Result<()> {
        if self.image_size()>MAX_IMAGE_SIZE || output.len() != self.image_size() {
            return Err(Error::DestinationSize);
        }
        if self.sections().any(|s| s.writable() && s.executable()) {
            return Err(Error::WritableExecutable);
        }
        output.fill(0);
        output[..self.headers_size()].copy_from_slice(&self.bytes[..self.headers_size()]);
        for s in self.sections() {
            let len = s.raw_size as usize;
            if len == 0 {
                continue;
            }
            output[s.rva as usize..s.rva as usize + len]
                .copy_from_slice(&self.bytes[s.raw_offset as usize..s.raw_offset as usize + len]);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const FIXTURE: &[u8] = include_bytes!("../assets/pe/return42.exe");
    fn offsets(b: &[u8]) -> (usize, usize, usize) {
        let p = dword(b, 0x3c).unwrap() as usize;
        (p, p + 24, p + 24 + usize::from(word(b, p + 20).unwrap()))
    }
    fn put16(b: &mut [u8], p: usize, n: u16) {
        b[p..p + 2].copy_from_slice(&n.to_le_bytes());
    }
    fn put32(b: &mut [u8], p: usize, n: u32) {
        b[p..p + 4].copy_from_slice(&n.to_le_bytes());
    }
    fn bss() -> Vec<u8> {
        let mut b = FIXTURE.to_vec();
        let (p, o, t) = offsets(&b);
        put16(&mut b, p + 6, 2);
        put32(&mut b, o + 56, 0x3000);
        b[t + 40..t + 80].fill(0);
        b[t + 40..t + 44].copy_from_slice(b".bss");
        put32(&mut b, t + 48, 0x600);
        put32(&mut b, t + 52, 0x2000);
        // A zero-length raw section must never cause indexing at this ignored offset.
        put32(&mut b, t + 60, u32::MAX);
        put32(&mut b, t + 76, READ | WRITE);
        b
    }
    #[test]
    fn independent_linker_fixture_stages_without_execution() {
        let image = Image::parse(FIXTURE).unwrap();
        assert_eq!(image.subsystem(), Subsystem::Console);
        assert_eq!(
            (
                image.preferred_base(),
                image.entry_rva(),
                image.image_size()
            ),
            (0x140000000, 0x1000, 8192)
        );
        assert_eq!(image.rva_bytes(0x1000, 6).unwrap(), b"\xb8\x2a\0\0\0\xc3");
        let section = image.sections().next().unwrap();
        assert!(section.readable() && section.executable() && !section.writable());
        assert!(image.directory(99).is_none());
        let mut output = vec![0xa5; image.image_size() + 32];
        image
            .stage_into(&mut output[16..16 + image.image_size()])
            .unwrap();
        assert!(output[..16].iter().all(|&b| b == 0xa5));
        assert!(output[16 + image.image_size()..].iter().all(|&b| b == 0xa5));
        let out = &output[16..16 + image.image_size()];
        assert_eq!(&out[..512], &FIXTURE[..512]);
        assert_eq!(&out[4096..4608], &FIXTURE[512..1024]);
        assert!(out[512..4096].iter().chain(&out[4608..]).all(|&b| b == 0));
    }
    #[test]
    fn zero_fill_ignores_empty_raw_offsets() {
        let b = bss();
        let image = Image::parse(&b).unwrap();
        let mut out = vec![0xa5; image.image_size()];
        image.stage_into(&mut out).unwrap();
        assert!(out[0x2000..].iter().all(|&b| b == 0));
        assert_eq!(image.rva_bytes(0x2000, 1).err(), Some(Error::UnbackedRva));
    }
    #[test]
    fn every_truncated_fixture_is_refused() {
        for end in 0..FIXTURE.len() {
            assert!(Image::parse(&FIXTURE[..end]).is_err(), "prefix {end}");
        }
    }
    #[test]
    fn wrong_platforms_and_file_types_are_not_windows_applications() {
        let (p, o, _) = offsets(FIXTURE);
        for (offset, value, error) in [
            (p + 4, 0xaa64, Error::Architecture),
            (o, 0x10b, Error::Architecture),
            (o + 68, 10, Error::Subsystem),
            (o + 68, 1, Error::Subsystem),
            (p + 22, 0x2022, Error::NotApplication),
            (p + 22, 0, Error::NotApplication),
            (p + 22, 0x122, Error::NotApplication),
        ] {
            let mut b = FIXTURE.to_vec();
            put16(&mut b, offset, value);
            assert_eq!(Image::parse(&b).err(), Some(error));
        }
        let mut b = FIXTURE.to_vec();
        b[0] = 0;
        assert_eq!(Image::parse(&b).err(), Some(Error::Signature));
        b = FIXTURE.to_vec();
        b[p] = 0;
        assert_eq!(Image::parse(&b).err(), Some(Error::Signature));
    }
    #[test]
    fn malicious_sizes_offsets_and_alignment_are_bounded() {
        let (p, o, t) = offsets(FIXTURE);
        for (offset, value) in [
            (0x3c, u32::MAX),
            (o + 32, 0),
            (o + 32, 512),
            (o + 36, 3),
            (o + 56, u32::MAX),
            (o + 56, 0),
            (o + 60, 0),
            (o + 60, 1),
            (o + 108, 17),
            (t + 12, 0xfffff000),
            (t + 16, u32::MAX),
            (t + 20, 0xfffffe00),
            (t + 20, 0),
        ] {
            let mut b = FIXTURE.to_vec();
            put32(&mut b, offset, value);
            assert!(Image::parse(&b).is_err(), "offset {offset:x}");
        }
        for n in [0, 97, u16::MAX] {
            let mut b = FIXTURE.to_vec();
            put16(&mut b, p + 6, n);
            assert!(Image::parse(&b).is_err());
        }
        for n in [0, 111, u16::MAX] {
            let mut b = FIXTURE.to_vec();
            put16(&mut b, p + 20, n);
            assert!(Image::parse(&b).is_err());
        }
    }
    #[test]
    fn overlapping_raw_or_virtual_sections_are_refused() {
        let mut b = bss();
        let (_, _, t) = offsets(&b);
        put32(&mut b, t + 52, 0x1000);
        assert_eq!(Image::parse(&b).err(), Some(Error::Overlap));
        let mut b = bss();
        put32(&mut b, t + 56, 512);
        put32(&mut b, t + 60, 512);
        assert_eq!(Image::parse(&b).err(), Some(Error::Overlap));
    }
    #[test]
    fn entry_cannot_target_headers_padding_or_non_executable_data() {
        let (_, o, t) = offsets(FIXTURE);
        for rva in [0, 0x80, 0x1006, 0x1100, 0x2000, u32::MAX] {
            let mut b = FIXTURE.to_vec();
            put32(&mut b, o + 16, rva);
            assert_eq!(Image::parse(&b).err(), Some(Error::Entry));
        }
        let mut b = FIXTURE.to_vec();
        put32(&mut b, t + 36, READ | WRITE);
        assert_eq!(Image::parse(&b).err(), Some(Error::Entry));
    }
    #[test]
    fn rva_translation_never_exposes_virtual_padding_or_adjacent_ranges() {
        let image = Image::parse(FIXTURE).unwrap();
        assert_eq!(image.rva_bytes(0, 2).unwrap(), b"MZ");
        for (rva, size) in [(0, 0), (511, 2), (0x11ff, 2), (0x1200, 1), (u32::MAX, 2)] {
            assert!(image.rva_bytes(rva, size).is_err());
        }
    }
    #[test]
    fn directories_are_bounded_and_certificates_use_file_offsets() {
        let (_, o, _) = offsets(FIXTURE);
        let mut b = FIXTURE.to_vec();
        put32(&mut b, o + 120, 0x1000);
        put32(&mut b, o + 124, 6);
        let image = Image::parse(&b).unwrap();
        assert_eq!(image.directory(1).unwrap().size, 6);
        put32(&mut b, o + 120, 0x11ff);
        assert_eq!(Image::parse(&b).err(), Some(Error::Directory));
        let mut b = FIXTURE.to_vec();
        b.extend_from_slice(&[0; 16]);
        put32(&mut b, o + 144, 1024);
        put32(&mut b, o + 148, 16);
        assert_eq!(
            Image::parse(&b).unwrap().directory(4).unwrap().address,
            1024
        );
        put32(&mut b, o + 144, 0x1000);
        assert_eq!(Image::parse(&b).err(), Some(Error::Directory));
        put32(&mut b, o + 144, 512);
        assert_eq!(Image::parse(&b).err(), Some(Error::Directory));
        put32(&mut b, o + 144, 1025);
        assert_eq!(Image::parse(&b).err(), Some(Error::Directory));
    }
    #[test]
    fn rejected_staging_preserves_destination_bytes() {
        let mut b = FIXTURE.to_vec();
        let (_, _, t) = offsets(&b);
        put32(&mut b, t + 36, READ | WRITE | EXECUTE);
        let image = Image::parse(&b).unwrap();
        let mut out = vec![0xa5; image.image_size()];
        assert_eq!(image.stage_into(&mut out), Err(Error::WritableExecutable));
        assert!(out.iter().all(|&b| b == 0xa5));
        let image = Image::parse(FIXTURE).unwrap();
        let mut out = [0xa5; 128];
        assert_eq!(image.stage_into(&mut out), Err(Error::DestinationSize));
        assert_eq!(out, [0xa5; 128]);
    }
    #[test]
    fn deterministic_mutations_do_not_panic_or_escape_staging_bounds() {
        for i in 0..4096usize {
            let mut b = FIXTURE.to_vec();
            let at = (i * 313 + 17) % b.len();
            b[at] ^= 1 << (i % 8);
            if let Ok(image) = Image::parse(&b) {
                if image.image_size() <= 65536 {
                    let mut out = vec![0xa5; image.image_size()];
                    let _ = image.stage_into(&mut out);
                }
            }
        }
    }
}
