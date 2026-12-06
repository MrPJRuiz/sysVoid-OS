//! Hosted qualification of a fixed-address EXE/DLL pair. Never maps or runs code.
use crate::{
    load_layout::{Layout, Mapping, PAGE_SIZE},
    pe, pe_binding, pe_process::{exit_trampoline, TRAMPOLINE},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Image(pe::Error),
    Binding(pe_binding::Error),
    Address,
    Layout,
}

pub struct Plan<'a> {
    exe: pe::Image<'a>,
    dll: pe::Image<'a>,
    exe_base: usize,
    dll_base: usize,
    exe_data: &'a [u8],
    dll_data: &'a [u8],
    trampoline: [u8; 48],
}

pub(crate) fn mappings<'a>(
    image: &'a pe::Image<'_>,
    base: usize,
    staged: Option<&'a [u8]>,
) -> impl Iterator<Item = Mapping<'a>> + 'a {
    let headers = image.headers_size();
    let header = Mapping {
        address: base,
        memory_size: headers,
        file: staged.map_or_else(
            || image.rva_bytes(0, headers as u32).expect("validated headers"),
            |data| &data[..headers],
        ),
        writable: false,
        executable: false,
    };
    core::iter::once(header).chain(image.sections().map(move |s| {
        let start = s.rva as usize;
        let size = s.mapped_size() as usize;
        let file = if let Some(data) = staged {
            &data[start..start + size]
        } else if s.raw_size == 0 {
            &[]
        } else {
            image.rva_bytes(s.rva, s.raw_size).expect("validated section")
        };
        Mapping {
            address: base + start,
            memory_size: size,
            file,
            writable: s.writable(),
            executable: s.executable(),
        }
    }))
}

pub(crate) fn trampoline_mapping(bytes: &[u8; 48]) -> Mapping<'_> {
    Mapping {
        address: TRAMPOLINE,
        memory_size: PAGE_SIZE,
        file: bytes,
        writable: false,
        executable: true,
    }
}

impl<'a> Plan<'a> {
    /// Only fixed preferred bases are permitted; no implicit rebasing.
    /// The caller owns both staging buffers. Layout is preflighted before writes.
    pub fn fixed(
        exe_bytes: &'a [u8],
        dll_bytes: &'a [u8],
        exe_data: &'a mut [u8],
        dll_data: &'a mut [u8],
    ) -> Result<Self, Error> {
        Self::fixed_selected(pe_binding::Library::Fixture, exe_bytes, dll_bytes, exe_data, dll_data)
    }

    pub fn fixed_selected(
        library: pe_binding::Library,
        exe_bytes: &'a [u8],
        dll_bytes: &'a [u8],
        exe_data: &'a mut [u8],
        dll_data: &'a mut [u8],
    ) -> Result<Self, Error> {
        let exe = pe::Image::parse(exe_bytes).map_err(Error::Image)?;
        let dll = pe::Image::inspect_dll(dll_bytes).map_err(Error::Image)?;
        let exe_base = usize::try_from(exe.preferred_base()).map_err(|_| Error::Address)?;
        let dll_base = usize::try_from(dll.preferred_base()).map_err(|_| Error::Address)?;
        for (image, base) in [(&exe, exe_base), (&dll, dll_base)] {
            if base < crate::load_layout::BASE || base % 65536 != 0
                || base.checked_add(image.image_size()).is_none_or(|end| end > TRAMPOLINE)
            {
                return Err(Error::Address);
            }
        }
        let entry = exe_base.checked_add(exe.entry_rva() as usize).ok_or(Error::Address)?;
        let trampoline = exit_trampoline(entry);
        // Require a read-only, non-executable IAT section. Binding takes place
        // in the private data buffer, never through a writable code mapping.
        let iat = exe.directory(12).filter(|d| d.size != 0).ok_or(Error::Layout)?;
        let end = iat.address.checked_add(iat.size).ok_or(Error::Layout)?;
        if !exe.sections().any(|s| s.readable() && !s.writable() && !s.executable()
            && iat.address >= s.rva
            && s.rva.checked_add(s.raw_size).is_some_and(|last| end <= last))
        {
            return Err(Error::Layout);
        }
        Layout::checked(TRAMPOLINE,
            mappings(&exe, exe_base, None)
                .chain(mappings(&dll, dll_base, None))
                .chain(core::iter::once(trampoline_mapping(&trampoline))))
            .ok_or(Error::Layout)?;
        pe_binding::stage_selected(library, exe_bytes, dll_bytes, exe_base, dll_base, exe_data, dll_data)
            .map_err(Error::Binding)?;
        Ok(Self { exe, dll, exe_base, dll_base, exe_data, dll_data, trampoline })
    }

    pub fn layout(&self) -> Result<Layout<'_>, Error> {
        Layout::checked(TRAMPOLINE,
            mappings(&self.exe, self.exe_base, Some(self.exe_data))
                .chain(mappings(&self.dll, self.dll_base, Some(self.dll_data)))
                .chain(core::iter::once(trampoline_mapping(&self.trampoline))))
            .ok_or(Error::Layout)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(name: &str) -> Vec<u8> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/pe-fixture/paired");
        std::fs::read(root.join(name)).expect("run scripts/build_pe_fixture.py first")
    }
    fn buffers(exe: &[u8], dll: &[u8]) -> (Vec<u8>, Vec<u8>) {
        (vec![0xa5; pe::Image::parse(exe).unwrap().image_size()],
         vec![0x5a; pe::Image::inspect_dll(dll).unwrap().image_size()])
    }
    #[test]
    fn combined_layout_contains_bound_iat_and_distinct_permissions() {
        let exe = fixture("imports.exe");
        let dll = fixture("SysVoidFixture.dll");
        let (mut a, mut b) = buffers(&exe, &dll);
        let plan = Plan::fixed(&exe, &dll, &mut a, &mut b).unwrap();
        let layout = plan.layout().unwrap();
        assert_eq!(layout.entry(), TRAMPOLINE);
        let segments: Vec<_> = layout.segments().collect();
        assert_eq!(segments.len(), 8);
        assert!(segments.iter().all(|m| !m.writable() || !m.executable()));
        let base = crate::load_layout::BASE;
        let iat = segments.iter().find(|m| m.address == base + 0x12000).unwrap();
        assert!(!iat.writable() && !iat.executable());
        let image = pe::Image::parse(&exe).unwrap();
        let imports = crate::pe_imports::Plan::parse(&image).unwrap();
        for import in imports.imports() {
            let offset = import.iat_rva as usize - 0x2000;
            assert_eq!(&iat.file[offset..offset + 8], &((base + 0x21000) as u64).to_le_bytes());
        }
        let code = segments.iter().find(|m| m.address == base + 0x21000).unwrap();
        assert!(code.executable() && !code.writable());
        let data = segments.iter().find(|m| m.address == base + 0x23000).unwrap();
        assert!(!data.executable() && data.writable());
        assert!(crate::pe_process::Plan::parse(&exe).is_err());
    }

    #[test]
    fn old_bases_and_colliding_images_are_refused_without_buffer_mutation() {
        let exe = fixture("imports.exe");
        let mut dll = fixture("SysVoidFixture.dll");
        let (mut a, mut b) = buffers(&exe, &dll);
        let before = (a.clone(), b.clone());
        let old = include_bytes!("../assets/pe/imports.exe");
        assert!(matches!(Plan::fixed(old, &dll, &mut a, &mut b), Err(Error::Address)));
        let opt = u32::from_le_bytes(dll[60..64].try_into().unwrap()) as usize + 24;
        let preferred = pe::Image::parse(&exe).unwrap().preferred_base();
        dll[opt + 24..opt + 32].copy_from_slice(&preferred.to_le_bytes());
        assert!(matches!(Plan::fixed(&exe, &dll, &mut a, &mut b), Err(Error::Layout)));
        assert_eq!((a, b), before);
    }
    #[test]
    fn kernel32_requires_explicit_selection_and_only_documented_named_subset() {
        let exe = fixture("../win32/process.exe");
        let dll = fixture("../win32/Kernel32.dll");
        let (mut a, mut b) = buffers(&exe, &dll);
        let before = (a.clone(), b.clone());
        assert!(matches!(Plan::fixed(&exe, &dll, &mut a, &mut b),
            Err(Error::Binding(pe_binding::Error::Identity))));
        assert_eq!((a.clone(), b.clone()), before);
        let image = pe::Image::parse(&exe).unwrap();
        let library = pe::Image::inspect_dll(&dll).unwrap();
        let imports = crate::pe_imports::Plan::parse(&image).unwrap();
        let exports = crate::pe_exports::Plan::parse(&library).unwrap();
        assert_eq!(imports.imports().count(), 3);
        let mut bad = exe.clone();
        let at = bad.windows(b"GetCurrentProcessId".len())
            .position(|s| s == b"GetCurrentProcessId").unwrap();
        bad[at] = b'X';
        assert!(matches!(Plan::fixed_selected(pe_binding::Library::Kernel32, &bad, &dll, &mut a, &mut b),
            Err(Error::Binding(pe_binding::Error::Symbol))));
        assert_eq!((a.clone(), b.clone()), before);
        let plan = Plan::fixed_selected(pe_binding::Library::Kernel32, &exe, &dll, &mut a, &mut b).unwrap();
        let layout = plan.layout().unwrap();
        for import in imports.imports() {
            let crate::pe_imports::Symbol::Name { name, .. } = import.symbol else { panic!("unexpected ordinal") };
            let crate::pe_exports::Target::Code(rva) = exports.by_name(name).unwrap().target else { panic!("unexpected export") };
            let address = image.preferred_base() as usize + import.iat_rva as usize;
            let mapping = layout.segments().find(|m| m.address <= address && address + 8 <= m.address + m.file.len()).unwrap();
            assert!(!mapping.writable() && !mapping.executable());
            let offset = address - mapping.address;
            assert_eq!(&mapping.file[offset..offset+8], &(library.preferred_base() + u64::from(rva)).to_le_bytes());
        }
    }

}
