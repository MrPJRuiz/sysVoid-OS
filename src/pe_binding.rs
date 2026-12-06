//! Hosted-only experiment: bind a single explicitly selected fixture DLL into
//! a fresh EXE data buffer. Addresses are hypothetical, never executable mappings.
use crate::{load_layout, pe, pe_exports, pe_imports};

const MAX_IMPORTS: usize = 256;
const FIXTURE: &[u8] = b"SysVoidFixture.dll";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Image(pe::Error),
    Imports(pe_imports::Error),
    Exports(pe_exports::Error),
    Unsupported,
    Identity,
    Address,
    Symbol,
    Target,
    Limit,
}

#[derive(Clone, Copy)]
struct Patch {
    offset: usize,
    value: u64,
}

fn image_end(image: &pe::Image<'_>, base: usize) -> Result<usize, Error> {
    if base % 65536 != 0 || base < load_layout::BASE
        || image.sections().any(|s| !s.readable() || (s.writable() && s.executable()))
    {
        return Err(Error::Address);
    }
    base.checked_add(image.image_size())
        .filter(|&end| end <= load_layout::IMAGE_END - load_layout::PAGE_SIZE)
        .ok_or(Error::Address)
}

/// Only the original fixture module is supported. The caller selects its bytes;
/// the embedded DLL name is not a trust credential. No mapping, relocation,
/// DLL initialization, filesystem search, or execution is performed.
pub fn stage_single(
    exe_bytes: &[u8],
    dll_bytes: &[u8],
    exe_base: usize,
    dll_base: usize,
    output: &mut [u8],
) -> Result<usize, Error> {
    let exe = pe::Image::parse(exe_bytes).map_err(Error::Image)?;
    let dll = pe::Image::inspect_dll(dll_bytes).map_err(Error::Image)?;
    if exe.subsystem() != pe::Subsystem::Console
        || (0..16).any(|i| ![1, 12].contains(&i)
            && exe.directory(i).is_some_and(|d| d.size != 0))
        || dll.entry_rva() != 0
        || (0..16).any(|i| i != 0
            && dll.directory(i).is_some_and(|d| d.size != 0))
    {
        return Err(Error::Unsupported);
    }
    let exe_end = image_end(&exe, exe_base)?;
    let dll_end = image_end(&dll, dll_base)?;
    if exe_base < dll_end && dll_base < exe_end {
        return Err(Error::Address);
    }
    if output.len() != exe.image_size() {
        return Err(Error::Address);
    }

    let imports = pe_imports::Plan::parse(&exe).map_err(Error::Imports)?;
    let exports = pe_exports::Plan::parse(&dll).map_err(Error::Exports)?;
    let mut modules = imports.modules();
    let module = modules.next().ok_or(Error::Unsupported)?;
    if modules.next().is_some() {
        return Err(Error::Unsupported);
    }
    if !module.name.eq_ignore_ascii_case(FIXTURE)
        || !exports.dll_name().eq_ignore_ascii_case(FIXTURE)
    {
        return Err(Error::Identity);
    }

    let mut patches = [Patch { offset: 0, value: 0 }; MAX_IMPORTS];
    let mut count = 0;
    for import in imports.imports() {
        if count == MAX_IMPORTS {
            return Err(Error::Limit);
        }
        let export = match import.symbol {
            pe_imports::Symbol::Name { name, .. } => exports.by_name(name),
            pe_imports::Symbol::Ordinal(n) => exports.by_ordinal(u32::from(n)),
        }.ok_or(Error::Symbol)?;
        let pe_exports::Target::Code(rva) = export.target else {
            return Err(Error::Target);
        };
        let address = dll_base.checked_add(rva as usize)
            .filter(|&addr| addr < dll_end).ok_or(Error::Address)?;
        let offset = import.iat_rva as usize;
        let end = offset.checked_add(8).filter(|&end| end <= output.len())
            .ok_or(Error::Address)?;
        if patches[..count].iter().any(|p| offset < p.offset + 8 && p.offset < end) {
            return Err(Error::Address);
        }
        patches[count] = Patch { offset, value: address as u64 };
        count += 1;
    }
    if count == 0 {
        return Err(Error::Unsupported);
    }
    // Stage only after all checks succeed. stage_into checks destination size
    // and W^X before touching output. No mapping is produced by this module.
    exe.stage_into(output).map_err(Error::Image)?;
    for patch in &patches[..count] {
        output[patch.offset..patch.offset + 8].copy_from_slice(&patch.value.to_le_bytes());
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    const EXE: &[u8] = include_bytes!("../assets/pe/imports.exe");
    const DLL: &[u8] = include_bytes!("../assets/pe/exports.dll");
    const EXE_BASE: usize = load_layout::BASE + 0x10000;
    const DLL_BASE: usize = load_layout::BASE + 0x20000;

    #[test]
    fn stages_original_named_and_ordinal_imports() {
        let image = pe::Image::parse(EXE).unwrap();
        let imports = pe_imports::Plan::parse(&image).unwrap();
        let mut output = vec![0xa5; image.image_size()];
        assert_eq!(stage_single(EXE, DLL, EXE_BASE, DLL_BASE, &mut output), Ok(2));
        for import in imports.imports() {
            let offset = import.iat_rva as usize;
            assert_eq!(&output[offset..offset + 8], &((DLL_BASE + 0x1000) as u64).to_le_bytes());
        }
        assert!(crate::pe_process::Plan::parse(EXE).is_err());
    }

    #[test]
    fn rejects_overlap_and_invalid_module_without_touching_output() {
        let image = pe::Image::parse(EXE).unwrap();
        let mut output = vec![0xa5; image.image_size()];
        let before = output.clone();
        assert_eq!(stage_single(EXE, DLL, EXE_BASE, EXE_BASE, &mut output), Err(Error::Address));
        assert_eq!(output, before);
        assert!(stage_single(EXE, EXE, EXE_BASE, DLL_BASE, &mut output).is_err());
        assert_eq!(output, before);
        assert!(stage_single(EXE, DLL, EXE_BASE, DLL_BASE + 1, &mut output).is_err());
        assert_eq!(output, before);
    }
}
