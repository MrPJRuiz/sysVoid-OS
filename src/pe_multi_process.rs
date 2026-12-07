//! Restricted three-image fixed-base loader: original EXE, Kernel32, NTDLL.
use crate::{load_layout::Layout, pe, pe_binding::{self, Library}, pe_exports, pe_imports,
    pe_pair_process::{mappings, trampoline_mapping}, pe_process::{exit_trampoline, TRAMPOLINE}};
use pe_binding::Error;

pub struct Plan<'a> {
    images: [pe::Image<'a>; 3],
    bases: [usize; 3],
    staged: [&'a [u8]; 3],
    trampoline: [u8; 48],
}

impl<'a> Plan<'a> {
    pub fn fixed(exe: &'a [u8], kernel: &'a [u8], nt: &'a [u8],
        out: &'a mut [u8], k_out: &'a mut [u8], n_out: &'a mut [u8]) -> Result<Self, Error> {
        Self::fixed_selected(Library::Ntdll, exe, kernel, nt, out, k_out, n_out)
    }

    pub fn fixed_selected(second: Library, exe: &'a [u8], kernel: &'a [u8], nt: &'a [u8],
        out: &'a mut [u8], k_out: &'a mut [u8], n_out: &'a mut [u8]) -> Result<Self, Error> {
        if !matches!(second, Library::Ntdll | Library::Advapi32 | Library::User32 | Library::Gdi32 | Library::Dxgi | Library::D3d12 | Library::SvRender) { return Err(Error::Unsupported); }
        let images = [pe::Image::parse(exe).map_err(Error::Image)?,
            pe::Image::inspect_dll(kernel).map_err(Error::Image)?,
            pe::Image::inspect_dll(nt).map_err(Error::Image)?];
        let libraries = [Library::Kernel32, second];
        if images[0].subsystem() != pe::Subsystem::Console
            || (0..16).any(|i| ![1,12].contains(&i) && images[0].directory(i).is_some_and(|d| d.size != 0))
            || images[1..].iter().any(|m| m.entry_rva() != 0 ||
                (1..16).any(|i| m.directory(i).is_some_and(|d| d.size != 0))) {
            return Err(Error::Unsupported);
        }
        let mut bases = [0; 3];
        let mut ends = [0; 3];
        for (i, length) in [out.len(), k_out.len(), n_out.len()].into_iter().enumerate() {
            bases[i] = usize::try_from(images[i].preferred_base()).map_err(|_| Error::Address)?;
            ends[i] = pe_binding::image_end(&images[i], bases[i])?;
            if ends[i] > TRAMPOLINE || length != images[i].image_size() {
                return Err(Error::Address);
            }
            for j in 0..i {
                if bases[i] < ends[j] && bases[j] < ends[i] { return Err(Error::Address); }
            }
        }
        let iat = images[0].directory(12).filter(|d| d.size != 0).ok_or(Error::Address)?;
        let end = iat.address.checked_add(iat.size).ok_or(Error::Address)?;
        if !images[0].sections().any(|s| s.readable() && !s.writable() && !s.executable()
            && iat.address >= s.rva && s.rva.checked_add(s.raw_size).is_some_and(|e| end <= e)) {
            return Err(Error::Address);
        }
        let trampoline = exit_trampoline(bases[0].checked_add(images[0].entry_rva() as usize).ok_or(Error::Address)?);
        Layout::checked(TRAMPOLINE, mappings(&images[0], bases[0], None)
            .chain(mappings(&images[1], bases[1], None))
            .chain(mappings(&images[2], bases[2], None))
            .chain(core::iter::once(trampoline_mapping(&trampoline)))).ok_or(Error::Address)?;
        let imports = pe_imports::Plan::parse(&images[0]).map_err(Error::Imports)?;
        let exports = [pe_exports::Plan::parse(&images[1]).map_err(Error::Exports)?,
            pe_exports::Plan::parse(&images[2]).map_err(Error::Exports)?];
        for i in 0..2 {
            if !exports[i].dll_name().eq_ignore_ascii_case(libraries[i].name()) { return Err(Error::Identity); }
        }
        let mut module_map = [0; 2];
        let mut seen = [false; 2];
        let mut modules = 0;
        for module in imports.modules() {
            if modules == 2 { return Err(Error::Unsupported); }
            let index = libraries.iter().position(|lib| module.name.eq_ignore_ascii_case(lib.name())).ok_or(Error::Identity)?;
            if seen[index] { return Err(Error::Identity); }
            seen[index] = true;
            module_map[modules] = index;
            modules += 1;
        }
        if modules != 2 { return Err(Error::Unsupported); }
        let mut patches = [(0usize, 0u64); 256];
        let mut count = 0;
        for import in imports.imports() {
            let index = *module_map.get(import.module).ok_or(Error::Identity)?;
            if !libraries[index].permits(import.symbol) { return Err(Error::Symbol); }
            let pe_imports::Symbol::Name { name, .. } = import.symbol else { return Err(Error::Symbol); };
            let export = exports[index].by_name(name).ok_or(Error::Symbol)?;
            let pe_exports::Target::Code(rva) = export.target else { return Err(Error::Target); };
            let address = bases[index+1].checked_add(rva as usize).filter(|&a| a < ends[index+1]).ok_or(Error::Address)?;
            let offset = import.iat_rva as usize;
            let limit = offset.checked_add(8).filter(|&e| e <= out.len()).ok_or(Error::Address)?;
            if count == patches.len() || patches[..count].iter().any(|p| offset < p.0+8 && p.0 < limit) {
                return Err(Error::Limit);
            }
            patches[count] = (offset, address as u64);
            count += 1;
        }
        // All buffers, identities, permissions, layout and symbols preflighted.
        images[0].stage_into(out).map_err(Error::Image)?;
        images[1].stage_into(k_out).map_err(Error::Image)?;
        images[2].stage_into(n_out).map_err(Error::Image)?;
        for &(offset, address) in &patches[..count] {
            out[offset..offset+8].copy_from_slice(&address.to_le_bytes());
        }
        Ok(Self { images, bases, staged: [out, k_out, n_out], trampoline })
    }

    pub fn layout(&self) -> Result<Layout<'_>, Error> {
        Layout::checked(TRAMPOLINE,
            mappings(&self.images[0], self.bases[0], Some(self.staged[0]))
            .chain(mappings(&self.images[1], self.bases[1], Some(self.staged[1])))
            .chain(mappings(&self.images[2], self.bases[2], Some(self.staged[2])))
            .chain(core::iter::once(trampoline_mapping(&self.trampoline))))
            .ok_or(Error::Address)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(name: &str) -> Vec<u8> {
        std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/pe-fixture/win32").join(name)).unwrap()
    }
    // Exercise the exact native loader before QEMU, including the enlarged
    // footprint executable. Parser-only checks cannot catch a staging-size
    // mismatch or an unsupported import in a real three-image plan.
    #[test]
    fn all_d3d12_fixtures_bind_with_native_staging_limits() {
        let kernel=fixture("Kernel32.dll");
        let dll=fixture("d3d12.dll");
        assert_eq!(pe::Image::inspect_dll(&kernel).unwrap().image_size(),12288);
        assert_eq!(pe::Image::inspect_dll(&dll).unwrap().image_size(),12288);
        for name in ["d3d12.exe","d3dobjects.exe","d3dqueue.exe","d3dresource.exe",
            "d3dcopy.exe","d3dview.exe","d3droot.exe","d3ddraw.exe","d3dframes.exe",
            "d3dindexed.exe","d3drtv.exe","d3dviewport.exe","d3ddepth.exe",
            "d3dstencil.exe","d3dblend.exe","d3dtexturecopy.exe","d3dfootprint.exe",
            "d3dlayout.exe","d3dmap.exe"] {
            let exe=fixture(name);
            let size=pe::Image::parse(&exe).unwrap().image_size();
            assert!(size==12288||(name=="d3dfootprint.exe"&&size==16384),"{name}: size {size}");
            let mut e=vec![0xa5;size];let mut k=vec![0x5a;12288];let mut d=vec![0x55;12288];
            // Rejection with a wrong-size span must not mutate any image.
            assert!(matches!(Plan::fixed_selected(Library::D3d12,&exe,&kernel,&dll,
                &mut e[..size-1],&mut k,&mut d),Err(Error::Address)));
            assert!(e.iter().all(|&b|b==0xa5)&&k.iter().all(|&b|b==0x5a)&&d.iter().all(|&b|b==0x55));
            let plan=Plan::fixed_selected(Library::D3d12,&exe,&kernel,&dll,&mut e,&mut k,&mut d)
                .unwrap_or_else(|err|panic!("{name}: {err:?}"));
            assert!(plan.layout().is_ok(),"{name}: native layout rejected");
        }
    }

    #[test]
    fn binds_both_libraries_and_rejects_wrong_identity_without_writes() {
        let exe = fixture("multi.exe");
        let kernel = fixture("Kernel32.dll");
        let nt = fixture("ntdll.dll");
        let image = pe::Image::parse(&exe).unwrap();
        let k = pe::Image::inspect_dll(&kernel).unwrap();
        let n = pe::Image::inspect_dll(&nt).unwrap();
        let mut a = vec![0xa5; image.image_size()];
        let mut b = vec![0x5a; k.image_size()];
        let mut c = vec![0x55; n.image_size()];
        let prior = (a.clone(), b.clone(), c.clone());
        assert!(Plan::fixed(&exe, &nt, &kernel, &mut a, &mut b, &mut c).is_err());
        assert_eq!((a.clone(), b.clone(), c.clone()), prior);
        let mut bad = exe.clone();
        let pos = bad.windows(b"RtlGetLastWin32Error".len()).position(|w| w == b"RtlGetLastWin32Error").unwrap();
        bad[pos] = b'X';
        assert!(matches!(Plan::fixed(&bad, &kernel, &nt, &mut a, &mut b, &mut c), Err(Error::Symbol)));
        assert_eq!((a.clone(), b.clone(), c.clone()), prior);
        let plan = Plan::fixed(&exe, &kernel, &nt, &mut a, &mut b, &mut c).unwrap();
        let layout = plan.layout().unwrap();
        let imports = pe_imports::Plan::parse(&image).unwrap();
        let modules: Vec<_> = imports.modules().collect();
        assert_eq!(modules.len(), 2);
        for import in imports.imports() {
            let target = if modules[import.module].name.eq_ignore_ascii_case(b"ntdll.dll") { &n } else { &k };
            let pe_imports::Symbol::Name { name, .. } = import.symbol else { panic!() };
            let exp = pe_exports::Plan::parse(target).unwrap();
            let pe_exports::Target::Code(rva) = exp.by_name(name).unwrap().target else { panic!() };
            let at = image.preferred_base() as usize + import.iat_rva as usize;
            let segment = layout.segments().find(|m| at >= m.address && at+8 <= m.address+m.file.len()).unwrap();
            assert!(!segment.writable && !segment.executable);
            let offset = at-segment.address;
            assert_eq!(&segment.file[offset..offset+8], &(target.preferred_base()+u64::from(rva)).to_le_bytes());
        }
    }
}
