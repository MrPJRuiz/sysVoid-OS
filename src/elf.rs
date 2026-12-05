use crate::memory::PAGE_SIZE;

pub use crate::load_layout::{APERTURE_PAGES, BASE};
const IMAGE_END: usize = crate::load_layout::IMAGE_END;
const HEADER_SIZE: usize = 64;
const PROGRAM_HEADER_SIZE: usize = 56;
const MAX_HEADERS: usize = 16;
const LOAD: u32 = 1;
const READ: u32 = 4;
const WRITE: u32 = 2;
const EXECUTE: u32 = 1;

#[derive(Clone, Copy)]
pub struct Segment<'a> {
    pub address: usize,
    pub memory_size: usize,
    pub file: &'a [u8],
    flags: u32,
}

impl Segment<'_> {
    pub fn executable(self) -> bool {
        self.flags & EXECUTE != 0
    }

    pub fn writable(self) -> bool {
        self.flags & WRITE != 0
    }

    pub fn page_count(self) -> usize {
        self.memory_size.div_ceil(PAGE_SIZE)
    }
}

pub struct Executable<'a> {
    pub entry: usize,
    segments: [Option<Segment<'a>>; MAX_HEADERS],
}

impl<'a> Executable<'a> {
    pub fn parse(image: &'a [u8]) -> Option<Self> {
        let header = image.get(..HEADER_SIZE)?;
        if &header[..7] != b"\x7fELF\x02\x01\x01"
            || field::<2>(header, 16)? != 2 // ET_EXEC
            || field::<2>(header, 18)? != 62 // EM_X86_64
            || field::<4>(header, 20)? != 1
            || field::<2>(header, 52)? != HEADER_SIZE
            || field::<2>(header, 54)? != PROGRAM_HEADER_SIZE
        {
            return None;
        }

        let entry = field::<8>(header, 24)?;
        let offset = field::<8>(header, 32)?;
        let count = field::<2>(header, 56)?;
        if !(1..=MAX_HEADERS).contains(&count) || offset < HEADER_SIZE {
            return None;
        }
        let headers = image.get(offset..offset.checked_add(count * PROGRAM_HEADER_SIZE)?)?;

        let mut segments = [None; MAX_HEADERS];
        let mut pages_in_use = [false; APERTURE_PAGES];
        let mut entry_is_executable = false;
        for (index, program) in headers.chunks_exact(PROGRAM_HEADER_SIZE).enumerate() {
            match field::<4>(program, 0)? as u32 {
                0 => continue, // PT_NULL
                LOAD => {}
                _ => return None, // Includes dynamic and interpreter headers.
            }
            let segment = parse_segment(image, program)?;
            let first_page = (segment.address - BASE) / PAGE_SIZE;
            let pages = &mut pages_in_use[first_page..first_page + segment.page_count()];
            if pages.iter().any(|&occupied| occupied) {
                return None;
            }
            pages.fill(true);
            entry_is_executable |= segment.executable()
                && (segment.address..segment.address + segment.file.len()).contains(&entry);
            segments[index] = Some(segment);
        }
        entry_is_executable.then_some(Self { entry, segments })
    }

    pub fn layout(&self) -> Option<crate::load_layout::Layout<'a>> {
        crate::load_layout::Layout::checked(
            self.entry,
            self.segments().map(|s| crate::load_layout::Mapping {
                address: s.address,
                memory_size: s.memory_size,
                file: s.file,
                writable: s.writable(),
                executable: s.executable(),
            }),
        )
    }
    pub fn segments(&self) -> impl Iterator<Item = Segment<'a>> + '_ {
        self.segments.iter().flatten().copied()
    }
}

fn parse_segment<'a>(image: &'a [u8], header: &[u8]) -> Option<Segment<'a>> {
    let flags = field::<4>(header, 4)? as u32;
    if flags != READ && flags != (READ | EXECUTE) && flags != (READ | WRITE) {
        return None;
    }
    let offset = field::<8>(header, 8)?;
    let address = field::<8>(header, 16)?;
    let file_size = field::<8>(header, 32)?;
    let memory_size = field::<8>(header, 40)?;
    let alignment = field::<8>(header, 48)?;
    if address < BASE
        || address.checked_add(memory_size)? > IMAGE_END
        || memory_size == 0
        || file_size > memory_size
        || !address.is_multiple_of(PAGE_SIZE)
        || !offset.is_multiple_of(PAGE_SIZE)
        || (alignment > 1
            && (!alignment.is_power_of_two() || address % alignment != offset % alignment))
    {
        return None;
    }
    let file = image.get(offset..offset.checked_add(file_size)?)?;
    Some(Segment {
        address,
        memory_size,
        file,
        flags,
    })
}

fn field<const WIDTH: usize>(bytes: &[u8], offset: usize) -> Option<usize> {
    let mut value = [0; size_of::<usize>()];
    value[..WIDTH].copy_from_slice(bytes.get(offset..offset + WIDTH)?);
    Some(usize::from_le_bytes(value))
}
