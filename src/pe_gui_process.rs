//! Restricted four-image GUI loader: EXE, Kernel32, User32 and Gdi32.
use crate::{load_layout::Layout, pe, pe_binding::{self, Library}, pe_exports, pe_imports,
    pe_pair_process::{mappings, trampoline_mapping}, pe_process::{exit_trampoline, TRAMPOLINE}};
use pe_binding::Error;

pub struct Plan<'a> {
    images: [pe::Image<'a>; 4],
    bases: [usize; 4],
    staged: [&'a [u8]; 4],
    trampoline: [u8; 48],
}

impl<'a> Plan<'a> {
    pub fn fixed(exe:&'a [u8],kernel:&'a [u8],user:&'a [u8],gdi:&'a [u8],
        out:&'a mut [u8],k_out:&'a mut [u8],u_out:&'a mut [u8],g_out:&'a mut [u8])->Result<Self,Error>{
        let images=[pe::Image::parse(exe).map_err(Error::Image)?,
            pe::Image::inspect_dll(kernel).map_err(Error::Image)?,
            pe::Image::inspect_dll(user).map_err(Error::Image)?,
            pe::Image::inspect_dll(gdi).map_err(Error::Image)?];
        let libraries=[Library::Kernel32,Library::User32,Library::Gdi32];
        if images[0].subsystem() != pe::Subsystem::Gui
            || (0..16).any(|i| ![1,12].contains(&i) && images[0].directory(i).is_some_and(|d| d.size != 0))
            || images[1..].iter().any(|m| m.entry_rva() != 0 ||
                (1..16).any(|i| m.directory(i).is_some_and(|d| d.size != 0))) {
            return Err(Error::Unsupported);
        }
        let mut bases = [0; 4];
        let mut ends = [0; 4];
        for (i, length) in [out.len(), k_out.len(), u_out.len(), g_out.len()].into_iter().enumerate() {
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
            .chain(mappings(&images[3], bases[3], None))
            .chain(core::iter::once(trampoline_mapping(&trampoline)))).ok_or(Error::Address)?;
        let imports = pe_imports::Plan::parse(&images[0]).map_err(Error::Imports)?;
        let exports = [pe_exports::Plan::parse(&images[1]).map_err(Error::Exports)?,
            pe_exports::Plan::parse(&images[2]).map_err(Error::Exports)?,pe_exports::Plan::parse(&images[3]).map_err(Error::Exports)?];
        for i in 0..3 {
            if !exports[i].dll_name().eq_ignore_ascii_case(libraries[i].name()) { return Err(Error::Identity); }
        }
        let mut module_map = [0; 3];
        let mut seen = [false; 3];
        let mut modules = 0;
        for module in imports.modules() {
            if modules == 3 { return Err(Error::Unsupported); }
            let index = libraries.iter().position(|lib| module.name.eq_ignore_ascii_case(lib.name())).ok_or(Error::Identity)?;
            if seen[index] { return Err(Error::Identity); }
            seen[index] = true;
            module_map[modules] = index;
            modules += 1;
        }
        if modules != 3 { return Err(Error::Unsupported); }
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
        images[2].stage_into(u_out).map_err(Error::Image)?;
        images[3].stage_into(g_out).map_err(Error::Image)?;
        for &(offset, address) in &patches[..count] {
            out[offset..offset+8].copy_from_slice(&address.to_le_bytes());
        }
        Ok(Self { images, bases, staged: [out, k_out, u_out, g_out], trampoline })
    }

    pub fn code_range(&self)->Option<(u64,u64)>{
        let mut sections=self.images[0].sections().filter(|s|s.executable()&&!s.writable());
        let section=sections.next()?;
        if sections.next().is_some(){return None;}
        let start=(self.bases[0]as u64).checked_add(u64::from(section.rva))?;
        let end=start.checked_add(u64::from(section.raw_size.min(section.virtual_size)))?;
        (end>start).then_some((start,end))
    }
    pub fn layout(&self) -> Result<Layout<'_>, Error> {
        Layout::checked(TRAMPOLINE,
            mappings(&self.images[0], self.bases[0], Some(self.staged[0]))
            .chain(mappings(&self.images[1], self.bases[1], Some(self.staged[1])))
            .chain(mappings(&self.images[2], self.bases[2], Some(self.staged[2])))
            .chain(mappings(&self.images[3], self.bases[3], Some(self.staged[3])))
            .chain(core::iter::once(trampoline_mapping(&self.trampoline))))
            .ok_or(Error::Address)
    }
}

