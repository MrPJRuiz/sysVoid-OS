//! Format-neutral, checked page layout shared by ELF and the PE prototype.
pub const PAGE_SIZE: usize = 4096;
pub const USER_SLOT: usize = 255;
pub const BASE: usize = USER_SLOT << 39;
#[cfg(not(feature="wide-user-self-test"))]
pub const APERTURE_PAGES: usize = 512;
#[cfg(feature="wide-user-self-test")]
pub const APERTURE_PAGES: usize = 131072; // 512 MiB, sparse leaf tables
pub const IMAGE_END: usize = BASE + (APERTURE_PAGES - 2) * PAGE_SIZE;
const MAX_MAPPINGS: usize = 98;
#[derive(Clone, Copy)]
pub struct Mapping<'a> {
    pub address: usize,
    pub memory_size: usize,
    pub file: &'a [u8],
    pub writable: bool,
    pub executable: bool,
}
impl Mapping<'_> {
    pub fn writable(self) -> bool {
        self.writable
    }
    pub fn executable(self) -> bool {
        self.executable
    }
    pub fn page_count(self) -> usize {
        self.memory_size.div_ceil(PAGE_SIZE)
    }
}
pub struct Layout<'a> {
    entry: usize,
    mappings: [Option<Mapping<'a>>; MAX_MAPPINGS],
    count: usize,
}
impl<'a> Layout<'a> {
    pub fn checked(entry: usize, mappings: impl IntoIterator<Item = Mapping<'a>>) -> Option<Self> {
        let mut layout = Self {
            entry,
            mappings: [None; MAX_MAPPINGS],
            count: 0,
        };
        let mut executable_entry = false;
        for m in mappings {
            if layout.count == MAX_MAPPINGS
                || m.address < BASE
                || m.address % PAGE_SIZE != 0
                || m.memory_size == 0
                || m.file.len() > m.memory_size
                || m.writable && m.executable
                || m.address.checked_add(m.memory_size)? > IMAGE_END
            {
                return None;
            }
            // Compare page-rounded intervals instead of allocating a bitmap
            // proportional to the virtual address aperture on the kernel stack.
            let end=m.address.checked_add(m.page_count().checked_mul(PAGE_SIZE)?)?;
            if end>IMAGE_END || layout.segments().any(|old|{
                let old_end=old.address+old.page_count()*PAGE_SIZE;
                m.address<old_end && old.address<end
            }) { return None; }
            executable_entry |=
                m.executable && (m.address..m.address.checked_add(m.file.len())?).contains(&entry);
            layout.mappings[layout.count] = Some(m);
            layout.count += 1;
        }
        executable_entry.then_some(layout)
    }
    pub fn entry(&self) -> usize {
        self.entry
    }
    pub fn segments(&self) -> impl Iterator<Item = Mapping<'a>> + '_ {
        self.mappings[..self.count].iter().flatten().copied()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn code() -> Mapping<'static> {
        Mapping {
            address: BASE,
            memory_size: PAGE_SIZE,
            file: b"\xc3",
            writable: false,
            executable: true,
        }
    }
    #[test]
    fn mapping_guards_reject_wx_overlap_outside_and_zero_fill_entry() {
        assert!(Layout::checked(BASE, [code()]).is_some());
        assert!(Layout::checked(BASE + 1, [code()]).is_none());
        assert!(Layout::checked(BASE, [code(), code()]).is_none());
        for m in [
            Mapping {
                writable: true,
                ..code()
            },
            Mapping {
                address: IMAGE_END,
                ..code()
            },
            Mapping {
                address: BASE - 1,
                ..code()
            },
            Mapping {
                memory_size: 0,
                ..code()
            },
            Mapping {
                memory_size: usize::MAX,
                ..code()
            },
        ] {
            assert!(Layout::checked(m.address, [m]).is_none());
        }
    }
    #[test]
    fn distinct_permissions_and_bss_preserve_stack_guard_reservation() {
        let data = Mapping {
            address: BASE + PAGE_SIZE,
            memory_size: PAGE_SIZE,
            file: &[],
            writable: true,
            executable: false,
        };
        let layout = Layout::checked(BASE, [code(), data]).unwrap();
        assert_eq!(layout.segments().count(), 2);
        assert!(
            Layout::checked(
                BASE,
                [
                    code(),
                    Mapping {
                        address: IMAGE_END - PAGE_SIZE,
                        memory_size: PAGE_SIZE + 1,
                        ..data
                    }
                ]
            )
            .is_none()
        );
    }
}
