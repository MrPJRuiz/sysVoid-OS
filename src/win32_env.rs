//! Minimal independently authored x64 Windows-compatible environment prefix.
//! Only the named fields below are supported; the remaining bytes are zero.
//! Guest-writable metadata is never a kernel authority.
use crate::load_layout::{self, Layout, Mapping, PAGE_SIZE};

pub const TEB: usize = load_layout::BASE + 0x80000;
pub const PEB: usize = TEB + PAGE_SIZE;
pub const COMMAND_LINE: usize = PEB + PAGE_SIZE;
#[path = "win32_launch.rs"]
pub mod launch;
pub const LAST_ERROR: u64 = TEB as u64 + 0x68;
pub const STACK_TOP: u64 = (load_layout::BASE + load_layout::APERTURE_PAGES * PAGE_SIZE) as u64;

pub struct Blocks {
    teb: [u8; 0x70],
    peb: [u8; 0x20],
    command: [u8;512],
    command_len:usize,
}

fn put64(out: &mut [u8], at: usize, value: u64) {
    out[at..at + 8].copy_from_slice(&value.to_le_bytes());
}

impl Blocks {
    pub fn new(process_id: u64, image_base: u64) -> Option<Self> {
        let thread_id = process_id.checked_add(0x10000)?;
        if process_id == 0 || thread_id > u64::from(u32::MAX)
            || image_base < load_layout::BASE as u64
            || image_base >= load_layout::IMAGE_END as u64
        {
            return None;
        }
        let mut blocks = Self { teb: [0; 0x70], peb: [0; 0x20], command:[0;512],command_len:0 };
        put64(&mut blocks.teb, 0x08, STACK_TOP);
        put64(&mut blocks.teb, 0x10, STACK_TOP - PAGE_SIZE as u64);
        put64(&mut blocks.teb, 0x30, TEB as u64);
        put64(&mut blocks.teb, 0x40, process_id);
        put64(&mut blocks.teb, 0x48, thread_id);
        put64(&mut blocks.teb, 0x60, PEB as u64);
        // LastErrorValue (0x68) starts at zero; BeingDebugged (0x02) is false.
        put64(&mut blocks.peb, 0x10, image_base);
        Some(blocks)
    }

    pub fn with_command_line(mut self,command:&[u8])->Option<Self>{
        if command.is_empty() || command.len()>=256 || !command.is_ascii() || command.contains(&0){return None;}
        self.command.fill(0);
        for (i,&b) in command.iter().enumerate(){self.command[i*2]=b;}
        self.command_len=(command.len()+1)*2;
        Some(self)
    }
    pub fn layout<'a>(&'a self, program: &'a Layout<'_>) -> Option<Layout<'a>> {
        Layout::checked(program.entry(), program.segments().chain([
            Mapping { address: TEB, memory_size: PAGE_SIZE, file: &self.teb,
                writable: true, executable: false },
            Mapping { address: PEB, memory_size: PAGE_SIZE, file: &self.peb,
                writable: true, executable: false },
        ]).chain((self.command_len!=0).then(||Mapping{address:COMMAND_LINE,memory_size:PAGE_SIZE,
            file:&self.command[..self.command_len],writable:false,executable:false})))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn environment_has_private_layout_and_refuses_collisions() {
        let base = load_layout::BASE + 0x10000;
        let blocks = Blocks::new(41, base as u64).unwrap();
        let u64_at = |b: &[u8], at: usize| u64::from_le_bytes(b[at..at+8].try_into().unwrap());
        assert_eq!(u64_at(&blocks.teb, 0x30), TEB as u64);
        assert_eq!(u64_at(&blocks.teb, 0x40), 41);
        assert_eq!(u64_at(&blocks.teb, 0x48), 0x10029);
        assert_eq!(u64_at(&blocks.teb, 0x60), PEB as u64);
        assert_eq!(u64_at(&blocks.peb, 0x10), base as u64);
        assert!(Blocks::new(0, base as u64).is_none());
        assert!(Blocks::new(u64::MAX, base as u64).is_none());
        let code = |address| Mapping { address, memory_size: PAGE_SIZE, file: &[0xc3],
            writable: false, executable: true };
        let normal = Layout::checked(base, [code(base)]).unwrap();
        let combined = blocks.layout(&normal).unwrap();
        assert_eq!(combined.segments().count(), 3);
        assert!(combined.segments().filter(|m| m.address == TEB || m.address == PEB)
            .all(|m| m.writable && !m.executable));
        let launch=Blocks::new(41,base as u64).unwrap().with_command_line(b"env.exe --test").unwrap();
        let layout=launch.layout(&normal).unwrap();
        let line=layout.segments().find(|m|m.address==COMMAND_LINE).unwrap();
        assert!(!line.writable && !line.executable);
        assert_eq!(line.file.len(),(b"env.exe --test".len()+1)*2);
        let collision=Layout::checked(COMMAND_LINE,[code(COMMAND_LINE)]).unwrap();
        assert!(launch.layout(&collision).is_none());
        assert!(Blocks::new(41,base as u64).unwrap().with_command_line(b"bad\0").is_none());
        let collision = Layout::checked(TEB, [code(TEB)]).unwrap();
        assert!(blocks.layout(&collision).is_none());
    }
}
