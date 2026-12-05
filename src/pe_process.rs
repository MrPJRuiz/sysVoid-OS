//! Restricted import-free PE process layout, not a Windows runtime.
use crate::{
    load_layout::{self, Layout, Mapping, PAGE_SIZE},
    pe,
};
pub const TRAMPOLINE: usize = load_layout::IMAGE_END - PAGE_SIZE;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Image(pe::Error),
    Address,
    Unsupported,
    Permissions,
    Layout,
}
pub struct Plan<'a> {
    image: pe::Image<'a>,
    trampoline: [u8; 48],
}
impl<'a> Plan<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self, Error> {
        let image = pe::Image::parse(bytes).map_err(Error::Image)?;
        if image.subsystem() != pe::Subsystem::Console
            || (0..16).any(|i| image.directory(i).is_some_and(|d| d.size != 0))
        {
            return Err(Error::Unsupported);
        }
        let base = usize::try_from(image.preferred_base()).map_err(|_| Error::Address)?;
        if base < load_layout::BASE
            || base
                .checked_add(image.image_size())
                .is_none_or(|last| last > TRAMPOLINE)
        {
            return Err(Error::Address);
        }
        if image
            .sections()
            .any(|s| !s.readable() || s.writable() && s.executable())
        {
            return Err(Error::Permissions);
        }
        let entry = base
            .checked_add(image.entry_rva() as usize)
            .ok_or(Error::Address)?;
        // Entry RSP is 16-byte aligned before CALL; reserve the four Win64 home slots.
        // On return, bridge EAX into sysVoid's own exit call. This is not ExitProcess.
        let mut trampoline = [0x90; 48];
        let prefix = b"\x48\x83\xec\x20\x48\xb8";
        trampoline[..prefix.len()].copy_from_slice(prefix);
        trampoline[6..14].copy_from_slice(&(entry as u64).to_le_bytes());
        let suffix=b"\x31\xc9\x31\xd2\x45\x31\xc0\x45\x31\xc9\xff\xd0\x48\x83\xc4\x20\x89\xc7\xb8\x01\0\0\0\xcd\x80\x0f\x0b";
        trampoline[14..14 + suffix.len()].copy_from_slice(suffix);
        let plan = Self { image, trampoline };
        plan.layout()?;
        Ok(plan)
    }
    pub fn image(&self) -> &pe::Image<'a> {
        &self.image
    }
    pub fn layout(&self) -> Result<Layout<'_>, Error> {
        let base = self.image.preferred_base() as usize;
        let headers = self
            .image
            .rva_bytes(0, self.image.headers_size() as u32)
            .map_err(Error::Image)?;
        let header = Mapping {
            address: base,
            memory_size: headers.len(),
            file: headers,
            writable: false,
            executable: false,
        };
        let mappings = core::iter::once(header)
            .chain(self.image.sections().map(|s| {
                let file = if s.raw_size == 0 {
                    &[][..]
                } else {
                    // Image::parse validated every raw section span and the immutable backing.
                    self.image
                        .rva_bytes(s.rva, s.raw_size)
                        .expect("validated PE section")
                };
                Mapping {
                    address: base + s.rva as usize,
                    memory_size: s.mapped_size() as usize,
                    file,
                    writable: s.writable(),
                    executable: s.executable(),
                }
            }))
            .chain(core::iter::once(Mapping {
                address: TRAMPOLINE,
                memory_size: PAGE_SIZE,
                file: &self.trampoline,
                writable: false,
                executable: true,
            }));
        Layout::checked(TRAMPOLINE, mappings).ok_or(Error::Layout)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const SAMPLE: &[u8] = include_bytes!("../assets/pe/return42-user.exe");
    #[test]
    fn preferred_mapping_permissions_and_reserved_pages() {
        let plan = Plan::parse(SAMPLE).unwrap();
        let layout = plan.layout().unwrap();
        assert_eq!(layout.entry(), TRAMPOLINE);
        let maps: Vec<_> = layout.segments().collect();
        assert!(!maps[0].writable && !maps[0].executable);
        assert!(maps.iter().any(|m| m.writable && !m.executable));
        assert!(maps.iter().any(|m| m.executable && m.address != TRAMPOLINE));
        assert!(
            maps.iter()
                .all(|m| m.address + m.memory_size <= load_layout::IMAGE_END)
        );
        assert_eq!(
            &maps.last().unwrap().file[6..14],
            &(plan.image().preferred_base() + u64::from(plan.image().entry_rva())).to_le_bytes()
        );
    }
    #[test]
    fn normal_windows_base_imports_tls_and_wx_are_not_silently_relocated_or_ignored() {
        assert_eq!(
            Plan::parse(include_bytes!("../assets/pe/return42.exe")).err(),
            Some(Error::Address)
        );
        let p = u32::from_le_bytes(SAMPLE[0x3c..0x40].try_into().unwrap()) as usize;
        let o = p + 24;
        for index in [1, 3, 5, 9, 13, 14] {
            let mut b = SAMPLE.to_vec();
            let entry = b[o + 16..o + 20].to_vec();
            b[o + 112 + index * 8..o + 116 + index * 8].copy_from_slice(&entry);
            b[o + 116 + index * 8..o + 120 + index * 8].copy_from_slice(&1u32.to_le_bytes());
            assert_eq!(Plan::parse(&b).err(), Some(Error::Unsupported));
        }
        let t = o + u16::from_le_bytes(SAMPLE[p + 20..p + 22].try_into().unwrap()) as usize;
        let mut b = SAMPLE.to_vec();
        let flags = u32::from_le_bytes(b[t + 36..t + 40].try_into().unwrap()) | 0x80000000;
        b[t + 36..t + 40].copy_from_slice(&flags.to_le_bytes());
        assert_eq!(Plan::parse(&b).err(), Some(Error::Permissions));
    }
}
