//! Read-only DLL export metadata; RVAs are not callable addresses.
use crate::pe;
const MAX_FUNCTIONS: usize = 256;
const MAX_NAMES: usize = 256;
const MAX_DIRECTORY: u32 = 65536;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Image(pe::Error),
    Kind,
    Missing,
    Directory,
    Limit,
    Name,
    Ordinal,
    Target,
    Forwarder,
    Overlap,
    Unsorted,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target<'a> {
    Code(u32),
    Data(u32),
    Forwarder(&'a [u8]),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Export<'a> {
    pub ordinal: u32,
    pub target: Target<'a>,
}
#[derive(Debug, Clone, Copy)]
pub struct Name<'a> {
    pub name: &'a [u8],
    pub ordinal: u32,
}
pub struct Plan<'a> {
    dll_name: &'a [u8],
    base: u32,
    functions: [Option<Target<'a>>; MAX_FUNCTIONS],
    names: [Option<Name<'a>>; MAX_NAMES],
    function_count: usize,
    name_count: usize,
}
fn dword(b: &[u8]) -> u32 {
    u32::from_le_bytes(b.try_into().unwrap())
}
fn metadata<'a>(
    image: &pe::Image<'a>,
    directory: pe::Directory,
    rva: u32,
    size: u32,
) -> Result<&'a [u8], Error> {
    let end = rva.checked_add(size).ok_or(Error::Directory)?;
    if rva < directory.address
        || end
            > directory
                .address
                .checked_add(directory.size)
                .ok_or(Error::Directory)?
        || !image.sections().any(|s| {
            s.readable()
                && !s.executable()
                && rva >= s.rva
                && s.rva
                    .checked_add(s.raw_size)
                    .is_some_and(|last| end <= last)
        })
    {
        return Err(Error::Directory);
    }
    image.rva_bytes(rva, size).map_err(Error::Image)
}
fn string<'a>(
    image: &pe::Image<'a>,
    d: pe::Directory,
    rva: u32,
    max: usize,
) -> Result<&'a [u8], Error> {
    let end = d.address.checked_add(d.size).ok_or(Error::Directory)?;
    let available = end.checked_sub(rva).filter(|&n| n > 0).ok_or(Error::Name)?;
    let bytes = metadata(image, d, rva, available.min((max + 1) as u32))?;
    let n = bytes
        .iter()
        .position(|&b| b == 0)
        .filter(|&n| n > 0 && n <= max)
        .ok_or(Error::Name)?;
    if !bytes[..n].iter().all(|b| (33..=126).contains(b)) {
        return Err(Error::Name);
    }
    Ok(&bytes[..n])
}
fn overlaps(a: u32, n: u32, b: u32, m: u32) -> bool {
    n != 0
        && m != 0
        && u64::from(a) < u64::from(b) + u64::from(m)
        && u64::from(b) < u64::from(a) + u64::from(n)
}
fn forwarder(bytes: &[u8]) -> bool {
    let Some(dot) = bytes.iter().rposition(|&b| b == b'.') else {
        return false;
    };
    let (module, symbol) = (&bytes[..dot], &bytes[dot + 1..]);
    if module.is_empty()
        || module.len() > 128
        || symbol.is_empty()
        || symbol.len() > 256
        || !module
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(b))
        || module.windows(2).any(|b| b == b"..")
    {
        return false;
    }
    if symbol[0] == b'#' {
        if symbol.len() == 1 {
            return false;
        }
        let mut ordinal = 0u16;
        for b in &symbol[1..] {
            if !b.is_ascii_digit() {
                return false;
            }
            let Some(n) = ordinal
                .checked_mul(10)
                .and_then(|n| n.checked_add(u16::from(b - b'0')))
            else {
                return false;
            };
            ordinal = n;
        }
    }
    true
}
impl<'a> Plan<'a> {
    pub fn parse(image: &pe::Image<'a>) -> Result<Self, Error> {
        if !image.is_library() {
            return Err(Error::Kind);
        }
        let d = image
            .directory(0)
            .filter(|d| d.size != 0)
            .ok_or(Error::Missing)?;
        if d.address % 4 != 0 || d.size < 40 || d.size > MAX_DIRECTORY {
            return Err(Error::Directory);
        }
        let header = metadata(image, d, d.address, 40)?;
        if dword(&header[..4]) != 0 {
            return Err(Error::Directory);
        }
        let base = dword(&header[16..20]);
        let count = dword(&header[20..24]) as usize;
        let name_count = dword(&header[24..28]) as usize;
        if count == 0 || count > MAX_FUNCTIONS || name_count > MAX_NAMES {
            return Err(Error::Limit);
        }
        base.checked_add(count as u32 - 1).ok_or(Error::Ordinal)?;
        let eat = dword(&header[28..32]);
        let pointers = dword(&header[32..36]);
        let ordinals = dword(&header[36..40]);
        // Linker-produced export arrays can be unaligned; decode byte slices.
        let spans = [
            (d.address, 40),
            (eat, (count * 4) as u32),
            (pointers, (name_count * 4) as u32),
            (ordinals, (name_count * 2) as u32),
        ];
        for (i, (rva, n)) in spans.iter().copied().enumerate() {
            if n == 0 {
                continue;
            }
            metadata(image, d, rva, n)?;
            if spans[..i]
                .iter()
                .any(|&(old, size)| overlaps(rva, n, old, size))
            {
                return Err(Error::Overlap);
            }
        }
        let check_string = |rva: u32, max: usize| {
            let value = string(image, d, rva, max)?;
            if spans
                .iter()
                .any(|&(at, size)| overlaps(rva, (value.len() + 1) as u32, at, size))
            {
                return Err(Error::Overlap);
            }
            Ok(value)
        };
        let dll_name = check_string(dword(&header[12..16]), 128)?;
        if dll_name.len() < 5
            || !dll_name[dll_name.len() - 4..].eq_ignore_ascii_case(b".dll")
            || !dll_name
                .iter()
                .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(b))
            || dll_name.windows(2).any(|b| b == b"..")
        {
            return Err(Error::Name);
        }
        let mut plan = Self {
            dll_name,
            base,
            functions: [None; MAX_FUNCTIONS],
            names: [None; MAX_NAMES],
            function_count: count,
            name_count,
        };
        let table = metadata(image, d, eat, (count * 4) as u32)?;
        let directory_end = d.address + d.size;
        for i in 0..count {
            let rva = dword(&table[i * 4..i * 4 + 4]);
            if rva == 0 {
                continue;
            }
            let target = if rva >= d.address && rva < directory_end {
                let text = check_string(rva, 385)?;
                if !forwarder(text) {
                    return Err(Error::Forwarder);
                }
                Target::Forwarder(text)
            } else {
                let s = image
                    .sections()
                    .find(|s| {
                        s.readable()
                            && rva >= s.rva
                            && s.rva.checked_add(s.raw_size).is_some_and(|end| rva < end)
                    })
                    .ok_or(Error::Target)?;
                image.rva_bytes(rva, 1).map_err(Error::Image)?;
                if s.executable() {
                    if s.writable() {
                        return Err(Error::Target);
                    }
                    Target::Code(rva)
                } else {
                    Target::Data(rva)
                }
            };
            plan.functions[i] = Some(target);
        }
        if name_count != 0 {
            let names = metadata(image, d, pointers, (name_count * 4) as u32)?;
            let indices = metadata(image, d, ordinals, (name_count * 2) as u32)?;
            let mut previous: Option<&[u8]> = None;
            for i in 0..name_count {
                let name = check_string(dword(&names[i * 4..i * 4 + 4]), 256)?;
                if previous.is_some_and(|last| last >= name) {
                    return Err(Error::Unsorted);
                }
                previous = Some(name);
                let index =
                    u16::from_le_bytes(indices[i * 2..i * 2 + 2].try_into().unwrap()) as usize;
                if index >= count || plan.functions[index].is_none() {
                    return Err(Error::Ordinal);
                }
                plan.names[i] = Some(Name {
                    name,
                    ordinal: base + index as u32,
                });
            }
        }
        Ok(plan)
    }
    pub fn dll_name(&self) -> &'a [u8] {
        self.dll_name
    }
    pub fn names(&self) -> impl Iterator<Item = &Name<'a>> {
        self.names[..self.name_count].iter().flatten()
    }
    pub fn exports(&self) -> impl Iterator<Item = Export<'a>> + '_ {
        self.functions[..self.function_count]
            .iter()
            .enumerate()
            .filter_map(|(i, target)| {
                target.map(|target| Export {
                    ordinal: self.base + i as u32,
                    target,
                })
            })
    }
    pub fn by_ordinal(&self, ordinal: u32) -> Option<Export<'a>> {
        let i = ordinal.checked_sub(self.base)? as usize;
        let target = self.functions.get(i).copied().flatten()?;
        Some(Export { ordinal, target })
    }
    pub fn by_name(&self, name: &[u8]) -> Option<Export<'a>> {
        let ordinal = self.names().find(|n| n.name == name)?.ordinal;
        self.by_ordinal(ordinal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SAMPLE: &[u8] = include_bytes!("../assets/pe/exports.dll");
    fn offset(b: &[u8], rva: u32) -> usize {
        let image = pe::Image::inspect_dll(b).unwrap();
        let s = image
            .sections()
            .find(|s| rva >= s.rva && rva < s.rva + s.raw_size)
            .unwrap();
        (s.raw_offset + rva - s.rva) as usize
    }
    fn put32(b: &mut [u8], at: usize, n: u32) {
        b[at..at + 4].copy_from_slice(&n.to_le_bytes());
    }
    fn result(b: &[u8]) -> Result<Plan<'_>, Error> {
        let image = pe::Image::inspect_dll(b).unwrap();
        Plan::parse(&image)
    }
    #[test]
    fn independent_dll_classifies_code_data_forwarders_holes_and_biased_ordinals() {
        let plan = result(SAMPLE).unwrap();
        assert_eq!(plan.dll_name(), b"SysVoidFixture.dll");
        assert_eq!(plan.exports().count(), 4);
        assert_eq!(plan.names().count(), 3);
        assert_eq!(
            plan.by_name(b"AddOne"),
            Some(Export {
                ordinal: 1,
                target: Target::Code(0x1000)
            })
        );
        assert_eq!(plan.by_ordinal(7).unwrap().target, Target::Code(0x1000));
        assert_eq!(
            plan.by_name(b"FixtureValue").unwrap().target,
            Target::Data(0x3000)
        );
        assert_eq!(
            plan.by_name(b"Forwarded").unwrap().target,
            Target::Forwarder(b"OtherFixture.AddOne")
        );
        for ordinal in [0, 2, 4, 5, 6, 8, 10, u32::MAX] {
            assert!(plan.by_ordinal(ordinal).is_none());
        }
        assert!(plan.by_name(b"addone").is_none());
        let image = pe::Image::inspect_dll(SAMPLE).unwrap();
        let at = offset(SAMPLE, image.directory(0).unwrap().address);
        let mut b = SAMPLE.to_vec();
        put32(&mut b, at + 16, 15);
        let plan = result(&b).unwrap();
        assert_eq!(plan.by_name(b"AddOne").unwrap().ordinal, 15);
        assert_eq!(plan.by_ordinal(21).unwrap().target, Target::Code(0x1000));
    }
    #[test]
    fn dll_inspection_never_weakens_application_type_and_entry_checks() {
        assert!(matches!(
            pe::Image::parse(SAMPLE),
            Err(pe::Error::NotApplication)
        ));
        assert!(matches!(
            pe::Image::inspect_dll(include_bytes!("../assets/pe/return42.exe")),
            Err(pe::Error::NotLibrary)
        ));
        let image = pe::Image::parse(include_bytes!("../assets/pe/return42.exe")).unwrap();
        assert!(matches!(Plan::parse(&image), Err(Error::Kind)));
        assert!(crate::pe_process::Plan::parse(SAMPLE).is_err());
        let mut b = SAMPLE.to_vec();
        let p = dword(&b[60..64]) as usize;
        let o = p + 24;
        put32(&mut b, o + 16, 0x2000);
        assert!(matches!(pe::Image::inspect_dll(&b), Err(pe::Error::Entry)));
        let mut b = SAMPLE.to_vec();
        b[p + 23] &= !0x20;
        assert!(matches!(pe::Image::parse(&b), Err(pe::Error::Entry)));
    }
    #[test]
    fn malformed_counts_targets_tables_and_names_are_refused() {
        let image = pe::Image::inspect_dll(SAMPLE).unwrap();
        let d = image.directory(0).unwrap();
        let at = offset(SAMPLE, d.address);
        let eat = dword(&SAMPLE[at + 28..at + 32]);
        let pointers = dword(&SAMPLE[at + 32..at + 36]);
        let ordinals = dword(&SAMPLE[at + 36..at + 40]);
        for (field, value) in [
            (0, 1),
            (20, 257),
            (24, 257),
            (16, u32::MAX),
            (28, d.address),
            (32, eat),
            (36, pointers),
            (28, 0xfffffff0),
        ] {
            let mut b = SAMPLE.to_vec();
            put32(&mut b, at + field, value);
            assert!(result(&b).is_err());
        }
        let target = offset(SAMPLE, eat);
        for value in [0, 64, 0x5000] {
            let mut b = SAMPLE.to_vec();
            put32(&mut b, target, value);
            assert!(result(&b).is_err());
        }
        let names = offset(SAMPLE, pointers);
        let indices = offset(SAMPLE, ordinals);
        let mut b = SAMPLE.to_vec();
        let first = dword(&b[names..names + 4]);
        put32(&mut b, names + 4, first);
        assert!(matches!(result(&b), Err(Error::Unsorted)));
        let mut b = SAMPLE.to_vec();
        b[indices..indices + 2].copy_from_slice(&9u16.to_le_bytes());
        assert!(matches!(result(&b), Err(Error::Ordinal)));
        let mut b = SAMPLE.to_vec();
        b[indices..indices + 2].copy_from_slice(&1u16.to_le_bytes());
        assert!(matches!(result(&b), Err(Error::Ordinal)));
        let mut b = SAMPLE.to_vec();
        b[indices + 2..indices + 4].copy_from_slice(&0u16.to_le_bytes());
        assert_eq!(
            result(&b).unwrap().by_name(b"FixtureValue").unwrap().target,
            Target::Code(0x1000)
        );
        let name = offset(SAMPLE, dword(&SAMPLE[at + 12..at + 16]));
        let mut b = SAMPLE.to_vec();
        b[name] = b'/';
        assert!(matches!(result(&b), Err(Error::Name)));
        let name = offset(SAMPLE, first);
        let mut b = SAMPLE.to_vec();
        b[name] = 0x1b;
        assert!(matches!(result(&b), Err(Error::Name)));
    }
    #[test]
    fn forwarders_are_classified_without_following_or_treating_them_as_code() {
        let image = pe::Image::inspect_dll(SAMPLE).unwrap();
        let d = image.directory(0).unwrap();
        let at = offset(SAMPLE, d.address);
        let eat = offset(SAMPLE, dword(&SAMPLE[at + 28..at + 32]));
        let text = offset(SAMPLE, dword(&SAMPLE[eat + 32..eat + 36]));
        for value in [b"Other.#65536".as_slice(), b"Other.#x", b"NoSeparator"] {
            let mut b = SAMPLE.to_vec();
            b[text..text + 20].fill(0);
            b[text..text + value.len()].copy_from_slice(value);
            assert!(matches!(result(&b), Err(Error::Forwarder)));
        }
        let mut b = SAMPLE.to_vec();
        b[text..text + 20].fill(0);
        b[text..text + 12].copy_from_slice(b"Other.#65535");
        assert_eq!(
            result(&b).unwrap().by_ordinal(9).unwrap().target,
            Target::Forwarder(b"Other.#65535")
        );
        let mut b = SAMPLE.to_vec();
        put32(&mut b, eat + 32, d.address + d.size - 1);
        assert!(result(&b).is_err());
    }
    #[test]
    fn deterministic_mutations_and_all_prefixes_are_safe_and_read_only() {
        for n in 0..SAMPLE.len() {
            if let Ok(image) = pe::Image::inspect_dll(&SAMPLE[..n]) {
                let _ = Plan::parse(&image);
            }
        }
        for i in 0..4096usize {
            let mut b = SAMPLE.to_vec();
            let at = (i * 811 + 17) % b.len();
            b[at] ^= (i as u8).wrapping_mul(37) | 1;
            let before = b.clone();
            if let Ok(image) = pe::Image::inspect_dll(&b) {
                let _ = Plan::parse(&image);
            }
            assert_eq!(b, before);
        }
    }
}
