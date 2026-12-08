//! Read-only, bounded PE32+ import inspection. No DLL search, binding or execution.
use crate::pe;
const MAX_MODULES: usize = 32;
const MAX_IMPORTS: usize = 256;
const MAX_DIRECTORY: u32 = 4096;
const MAX_DLL: usize = 128;
const MAX_SYMBOL: usize = 256;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Image(pe::Error),
    Unsupported,
    Directory,
    Terminator,
    Limit,
    Name,
    Thunk,
    Bound,
    Overlap,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Symbol<'a> {
    Name { hint: u16, name: &'a [u8] },
    Ordinal(u16),
}
#[derive(Debug, Clone, Copy)]
pub struct Module<'a> {
    pub name: &'a [u8],
    pub first: usize,
    pub count: usize,
    lookup: u32,
    iat: u32,
    name_rva: u32,
}
#[derive(Debug, Clone, Copy)]
pub struct Import<'a> {
    pub module: usize,
    pub iat_rva: u32,
    pub symbol: Symbol<'a>,
    hint_rva: u32,
}
pub struct Plan<'a> {
    modules: [Option<Module<'a>>; MAX_MODULES],
    imports: [Option<Import<'a>>; MAX_IMPORTS],
    module_count: usize,
    import_count: usize,
}
fn dword(b: &[u8]) -> u32 {
    u32::from_le_bytes(b.try_into().unwrap())
}
fn overlap(a: u32, n: u32, b: u32, m: u32) -> bool {
    u64::from(a) < u64::from(b) + u64::from(m) && u64::from(b) < u64::from(a) + u64::from(n)
}
fn backed<'a>(image: &pe::Image<'a>, rva: u32, n: u32) -> Result<&'a [u8], Error> {
    let end = rva.checked_add(n).ok_or(Error::Directory)?;
    if !image.sections().any(|s| {
        s.readable()
            && !s.executable()
            && rva >= s.rva
            && s.rva
                .checked_add(s.raw_size)
                .is_some_and(|last| end <= last)
    }) {
        return Err(Error::Directory);
    }
    image.rva_bytes(rva, n).map_err(Error::Image)
}
fn string<'a>(image: &pe::Image<'a>, rva: u32, max: usize) -> Result<&'a [u8], Error> {
    let section = image
        .sections()
        .find(|s| {
            s.readable()
                && !s.executable()
                && rva >= s.rva
                && s.rva.checked_add(s.raw_size).is_some_and(|last| rva < last)
        })
        .ok_or(Error::Name)?;
    let available = (section.rva + section.raw_size - rva) as usize;
    let bytes = backed(image, rva, available.min(max + 1) as u32)?;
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
/// Inspect the names of RVA-based delayed dependencies. No IAT writes,
/// module loading, executable admission, or delay-helper emulation.
#[cfg(not(target_os="uefi"))]
pub fn delayed_modules<'a>(image:&pe::Image<'a>)->Result<([Option<&'a[u8]>;64],usize),Error>{
    let mut modules=[None;64];let mut count=0;
    let Some(dir)=image.directory(13).filter(|d|d.size!=0)else{return Ok((modules,0))};
    if dir.size<32||dir.size>2080||dir.size%32!=0||dir.address%4!=0{return Err(Error::Directory)}
    let data=backed(image,dir.address,dir.size)?;
    for (i,desc) in data.chunks_exact(32).enumerate(){
        if desc.iter().all(|&b|b==0){
            if data[(i+1)*32..].iter().any(|&b|b!=0){return Err(Error::Directory)}
            return Ok((modules,count))
        }
        if count==64{return Err(Error::Limit)}
        if dword(&desc[..4])!=1{return Err(Error::Unsupported)}
        let name=string(image,dword(&desc[4..8]),MAX_DLL)?;
        if name.len()<5||!name[name.len()-4..].eq_ignore_ascii_case(b".dll")||
            !name.iter().all(|b|b.is_ascii_alphanumeric()||b"_.-".contains(b))||
            name.windows(2).any(|w|w==b".."){return Err(Error::Name)}
        if modules[..count].iter().flatten().any(|m:&&[u8]|m.eq_ignore_ascii_case(name)){return Err(Error::Name)}
        for field in [8,12,16]{
            let rva=dword(&desc[field..field+4]);
            if rva==0||rva%8!=0||u64::from(rva)+8>image.image_size()as u64{return Err(Error::Thunk)}
        }
        modules[count]=Some(name);count+=1;
    }
    Err(Error::Terminator)
}
impl<'a> Plan<'a> {
    pub fn parse(image: &pe::Image<'a>) -> Result<Self, Error> {
        if [11, 13]
            .into_iter()
            .any(|i| image.directory(i).is_some_and(|d| d.size != 0))
        {
            return Err(Error::Unsupported);
        }
        let mut plan = Self {
            modules: [None; MAX_MODULES],
            imports: [None; MAX_IMPORTS],
            module_count: 0,
            import_count: 0,
        };
        let Some(directory) = image.directory(1).filter(|d| d.size != 0) else {
            if image.directory(12).is_some_and(|d| d.size != 0) {
                return Err(Error::Directory);
            }
            return Ok(plan);
        };
        if directory.size < 20 || directory.size > MAX_DIRECTORY || directory.address % 4 != 0 {
            return Err(Error::Directory);
        }
        let descriptors = backed(image, directory.address, directory.size)?;
        let mut offset = 0;
        loop {
            let d = descriptors
                .get(offset..offset + 20)
                .ok_or(Error::Terminator)?;
            offset += 20;
            if d.iter().all(|&b| b == 0) {
                if descriptors[offset..].iter().any(|&b| b != 0) {
                    return Err(Error::Directory);
                }
                break;
            }
            if plan.module_count == MAX_MODULES {
                return Err(Error::Limit);
            }
            if dword(&d[4..8]) != 0 || dword(&d[8..12]) != 0 {
                return Err(Error::Bound);
            }
            let name_rva = dword(&d[12..16]);
            let name = string(image, name_rva, MAX_DLL)?;
            if name.len() < 5
                || !name[name.len() - 4..].eq_ignore_ascii_case(b".dll")
                || !name
                    .iter()
                    .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(b))
                || name.windows(2).any(|b| b == b"..")
            {
                return Err(Error::Name);
            }
            if plan.modules().any(|m| m.name.eq_ignore_ascii_case(name)) {
                return Err(Error::Name);
            }
            let iat = dword(&d[16..20]);
            let lookup = match dword(&d[..4]) {
                0 => iat,
                n => n,
            };
            if iat == 0 || lookup % 8 != 0 || iat % 8 != 0 {
                return Err(Error::Thunk);
            }
            let first = plan.import_count;
            let mut count = 0usize;
            loop {
                let at = lookup.checked_add((count * 8) as u32).ok_or(Error::Thunk)?;
                let slot = iat.checked_add((count * 8) as u32).ok_or(Error::Thunk)?;
                let word = u64::from_le_bytes(backed(image, at, 8)?.try_into().unwrap());
                let iat_word = u64::from_le_bytes(backed(image, slot, 8)?.try_into().unwrap());
                if word != iat_word {
                    return Err(Error::Bound);
                }
                if word == 0 {
                    break;
                }
                if plan.import_count == MAX_IMPORTS {
                    return Err(Error::Limit);
                }
                let (symbol, hint_rva) = if word >> 63 != 0 {
                    if word & 0x7fff_ffff_ffff_0000 != 0 {
                        return Err(Error::Thunk);
                    }
                    (Symbol::Ordinal(word as u16), 0)
                } else {
                    if word > 0x7fff_ffff || word % 2 != 0 {
                        return Err(Error::Thunk);
                    }
                    let rva = word as u32;
                    let hint = u16::from_le_bytes(backed(image, rva, 2)?.try_into().unwrap());
                    let name = string(image, rva.checked_add(2).ok_or(Error::Name)?, MAX_SYMBOL)?;
                    // Hint and complete name must share one file-backed range.
                    backed(image, rva, (name.len() + 3) as u32)?;
                    (Symbol::Name { hint, name }, rva)
                };
                plan.imports[plan.import_count] = Some(Import {
                    module: plan.module_count,
                    iat_rva: slot,
                    symbol,
                    hint_rva,
                });
                plan.import_count += 1;
                count += 1;
            }
            if count == 0 {
                return Err(Error::Thunk);
            }
            plan.modules[plan.module_count] = Some(Module {
                name,
                first,
                count,
                lookup,
                iat,
                name_rva,
            });
            plan.module_count += 1;
        }
        for (index, m) in plan.modules().enumerate() {
            let size = ((m.count + 1) * 8) as u32;
            if overlap(m.iat, size, directory.address, directory.size) {
                return Err(Error::Overlap);
            }
            if let Some(d) = image.directory(12).filter(|d| d.size != 0) {
                backed(image, d.address, d.size)?;
                if m.iat < d.address
                    || u64::from(m.iat) + u64::from(size) > u64::from(d.address) + u64::from(d.size)
                {
                    return Err(Error::Directory);
                }
            }
            for (other, n) in plan.modules().enumerate() {
                let nsize = ((n.count + 1) * 8) as u32;
                if (index != other && overlap(m.iat, size, n.iat, nsize))
                    || (overlap(m.iat, size, n.lookup, nsize)
                        && !(index == other && m.iat == n.lookup))
                    || overlap(m.iat, size, n.name_rva, (n.name.len() + 1) as u32)
                {
                    return Err(Error::Overlap);
                }
            }
            for import in plan.imports() {
                if let Symbol::Name { name, .. } = import.symbol {
                    if overlap(m.iat, size, import.hint_rva, (name.len() + 3) as u32) {
                        return Err(Error::Overlap);
                    }
                }
            }
        }
        Ok(plan)
    }
    pub fn modules(&self) -> impl Iterator<Item = &Module<'a>> {
        self.modules[..self.module_count].iter().flatten()
    }
    pub fn imports(&self) -> impl Iterator<Item = &Import<'a>> {
        self.imports[..self.import_count].iter().flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SAMPLE: &[u8] = include_bytes!("../assets/pe/imports.exe");
    fn offset(b: &[u8], rva: u32) -> usize {
        let image = pe::Image::parse(b).unwrap();
        let s = image
            .sections()
            .find(|s| rva >= s.rva && rva < s.rva + s.raw_size)
            .unwrap();
        (s.raw_offset + rva - s.rva) as usize
    }
    fn optional(b: &[u8]) -> usize {
        dword(&b[60..64]) as usize + 24
    }
    fn put32(b: &mut [u8], at: usize, n: u32) {
        b[at..at + 4].copy_from_slice(&n.to_le_bytes());
    }
    fn put64(b: &mut [u8], at: usize, n: u64) {
        b[at..at + 8].copy_from_slice(&n.to_le_bytes());
    }
    fn result(b: &[u8]) -> Result<Plan<'_>, Error> {
        let image = pe::Image::parse(b).unwrap();
        Plan::parse(&image)
    }
    #[test]
    fn original_linker_fixture_named_ordinal_and_unbound_iat_fallback() {
        let plan = result(SAMPLE).unwrap();
        let m = plan.modules().next().unwrap();
        assert_eq!(plan.modules().count(), 1);
        assert_eq!(m.name, b"SysVoidFixture.dll");
        assert_eq!(m.first, 0);
        assert_eq!(m.count, 2);
        let imports: Vec<_> = plan.imports().collect();
        assert_eq!(imports[0].module, 0);
        assert_eq!(imports[0].iat_rva, m.iat);
        assert_eq!(
            imports[0].symbol,
            Symbol::Name {
                hint: 1,
                name: b"AddOne"
            }
        );
        assert_eq!(imports[1].symbol, Symbol::Ordinal(7));
        let image = pe::Image::parse(SAMPLE).unwrap();
        let raw = offset(SAMPLE, image.directory(1).unwrap().address);
        let mut b = SAMPLE.to_vec();
        put32(&mut b, raw, 0);
        assert_eq!(result(&b).unwrap().imports().count(), 2);
        assert_eq!(
            result(include_bytes!("../assets/pe/return42.exe"))
                .unwrap()
                .imports()
                .count(),
            0
        );
    }
    #[test]
    fn rejects_malformed_descriptors_thunks_names_and_bound_or_delayed_imports() {
        let image = pe::Image::parse(SAMPLE).unwrap();
        let descriptor = offset(SAMPLE, image.directory(1).unwrap().address);
        let lookup = offset(SAMPLE, dword(&SAMPLE[descriptor..descriptor + 4]));
        let iat = offset(SAMPLE, dword(&SAMPLE[descriptor + 16..descriptor + 20]));
        let o = optional(SAMPLE);
        for (at, value) in [
            (descriptor + 4, 1),
            (descriptor + 8, 1),
            (descriptor, dword(&SAMPLE[descriptor..descriptor + 4]) + 1),
            (descriptor + 16, 0),
            (o + 124, 20),
        ] {
            let mut b = SAMPLE.to_vec();
            put32(&mut b, at, value);
            assert!(result(&b).is_err());
        }
        for word in [0x8000000100000007u64, 0x100000000, 0x2059] {
            let mut b = SAMPLE.to_vec();
            put64(&mut b, lookup, word);
            put64(&mut b, iat, word);
            assert!(result(&b).is_err());
        }
        let mut b = SAMPLE.to_vec();
        put64(&mut b, iat, 99);
        assert!(matches!(result(&b), Err(Error::Bound)));
        let name = offset(SAMPLE, dword(&SAMPLE[descriptor + 12..descriptor + 16]));
        let mut b = SAMPLE.to_vec();
        b[name] = b'/';
        assert!(matches!(result(&b), Err(Error::Name)));
        let mut b = SAMPLE.to_vec();
        b[name..].fill(b'A');
        assert!(matches!(result(&b), Err(Error::Name)));
        for index in [11, 13] {
            let mut b = SAMPLE.to_vec();
            put32(&mut b, o + 112 + index * 8, 0x2000);
            put32(&mut b, o + 116 + index * 8, 1);
            assert!(matches!(result(&b), Err(Error::Unsupported)));
        }
        let mut b = SAMPLE.to_vec();
        put32(&mut b, o + 112 + 12 * 8, 0x2040);
        put32(&mut b, o + 116 + 12 * 8, 8);
        assert!(result(&b).is_err());
        let mut b = SAMPLE.to_vec();
        put32(&mut b, o + 120, 0);
        put32(&mut b, o + 124, 0);
        assert!(matches!(result(&b), Err(Error::Directory)));
    }
    fn expanded() -> Vec<u8> {
        let mut b = SAMPLE.to_vec();
        let o = optional(&b);
        let p = o - 24;
        let table = o + u16::from_le_bytes(b[p + 20..p + 22].try_into().unwrap()) as usize;
        let raw = dword(&b[table + 60..table + 64]) as usize;
        b.resize(raw + 8192, 0);
        b[raw..].fill(0);
        put32(&mut b, table + 48, 8192);
        put32(&mut b, table + 56, 8192);
        put32(&mut b, o + 56, 0x4000);
        b
    }
    fn ordinal_fixture(modules: usize, each: usize) -> Vec<u8> {
        let mut b = expanded();
        let o = optional(&b);
        let raw = offset(&b, 0x2000);
        put32(&mut b, o + 120, 0x2000);
        put32(&mut b, o + 124, ((modules + 1) * 20) as u32);
        let lookup_base = if modules == 1 { 0x2100 } else { 0x2400 };
        let iat_base = 0x2a00;
        put32(&mut b, o + 112 + 12 * 8, iat_base);
        put32(&mut b, o + 116 + 12 * 8, (modules * (each + 1) * 8) as u32);
        for i in 0..modules {
            let lookup = lookup_base + (i * (each + 1) * 8) as u32;
            let iat = iat_base + (i * (each + 1) * 8) as u32;
            let name = 0x3600 + (i * 16) as u32;
            put32(&mut b, raw + i * 20, lookup);
            put32(&mut b, raw + i * 20 + 12, name);
            put32(&mut b, raw + i * 20 + 16, iat);
            let at = offset(&b, name);
            let text = format!("M{i:02}.dll");
            b[at..at + text.len()].copy_from_slice(text.as_bytes());
            for j in 0..each {
                let a = offset(&b, lookup) + j * 8;
                let z = offset(&b, iat) + j * 8;
                put64(&mut b, a, 0x8000000000000007);
                put64(&mut b, z, 0x8000000000000007);
            }
        }
        b
    }
    #[test]
    fn module_import_budgets_and_cross_module_iat_overlap() {
        assert_eq!(
            result(&ordinal_fixture(32, 1)).unwrap().modules().count(),
            32
        );
        assert!(matches!(result(&ordinal_fixture(33, 1)), Err(Error::Limit)));
        assert_eq!(
            result(&ordinal_fixture(1, 256)).unwrap().imports().count(),
            256
        );
        assert!(matches!(
            result(&ordinal_fixture(1, 257)),
            Err(Error::Limit)
        ));
        let mut b = ordinal_fixture(2, 1);
        let raw = offset(&b, 0x2000);
        put32(&mut b, raw + 36, 0x2a00);
        assert!(matches!(result(&b), Err(Error::Overlap)));
        let mut b = ordinal_fixture(1, 1);
        let o = optional(&b);
        put32(&mut b, o + 124, 4097);
        assert!(matches!(result(&b), Err(Error::Directory)));
    }
    #[test]
    fn truncations_and_bounded_mutations_do_not_panic_or_modify_source() {
        for n in 0..SAMPLE.len() {
            if let Ok(image) = pe::Image::parse(&SAMPLE[..n]) {
                let _ = Plan::parse(&image);
            }
        }
        for i in 0..4096usize {
            let mut b = SAMPLE.to_vec();
            let at = (i * 811 + 13) % b.len();
            b[at] ^= (i as u8).wrapping_mul(37) | 1;
            let before = b.clone();
            if let Ok(image) = pe::Image::parse(&b) {
                let _ = Plan::parse(&image);
            }
            assert_eq!(b, before);
        }
    }
}
