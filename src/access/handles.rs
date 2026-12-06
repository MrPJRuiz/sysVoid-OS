//! Bounded opaque descriptors, owned by a trusted task identity within one mount.
use super::*;
use crate::ext4::write::Pin;
pub(super) struct File {
    pub(super) pin: Pin,
    task: u64,
    uid: u32,
    mode: OpenMode,
    offset: u64,
}
pub(super) struct Slot {
    generation: u32,
    pub(super) file: Option<File>,
}
pub(super) struct Table {
    pub(super) slots: [Slot; 32],
}
impl Table {
    pub(super) const fn new() -> Self {
        Self {
            slots: [const {
                Slot {
                    generation: 0,
                    file: None,
                }
            }; 32],
        }
    }
}
#[derive(Clone, Copy)]
pub enum OpenMode {
    Read,
    Write,
    ReadWrite,
    Append,
    ReadAppend,
}
impl OpenMode {
    fn read(self) -> bool {
        matches!(self, Self::Read | Self::ReadWrite | Self::ReadAppend)
    }
    fn write(self) -> bool {
        !matches!(self, Self::Read)
    }
    fn append(self) -> bool {
        matches!(self, Self::Append | Self::ReadAppend)
    }
}
pub enum Seek {
    Start(u64),
    Current(i64),
    End(i64),
}
impl<D: Device> Access<'_, '_, '_, D> {
    fn task(&self) -> Result<u64> {
        self.task
            .ok_or(b"file handles require a task session" as &[u8])
    }
    fn descriptor(&self, descriptor: u64) -> Result<usize> {
        let task = self.task()?;
        let index = (descriptor as u32)
            .checked_sub(3)
            .ok_or(b"invalid file handle" as &[u8])? as usize;
        let slot = self
            .handles
            .slots
            .get(index)
            .ok_or(b"invalid file handle" as &[u8])?;
        if u64::from(slot.generation) != descriptor >> 32 {
            return Err(b"stale file handle");
        }
        let file = slot.file.as_ref().ok_or(b"closed file handle" as &[u8])?;
        if file.task != task || file.uid != self.credentials.uid {
            return Err(DENIED);
        }
        Ok(index)
    }
    pub fn open(&mut self, path: &[u8], mode: OpenMode) -> Result<u64> {
        let task = self.task()?;
        if mode.write() {
            self.writable()?;
        }
        let metadata = self.entry(path)?;
        if metadata.directory {
            return Err(b"only regular files can be opened");
        }
        self.credentials.allow(
            &metadata,
            if mode.read() { 4 } else { 0 } | if mode.write() { 2 } else { 0 },
        )?;
        let index = self
            .handles
            .slots
            .iter()
            .position(|s| s.file.is_none() && s.generation != u32::MAX)
            .ok_or(b"mount file handle limit reached" as &[u8])?;
        let pin = self.fs.pin_file(path)?;
        let slot = &mut self.handles.slots[index];
        slot.generation += 1;
        slot.file = Some(File {
            pin,
            task,
            uid: self.credentials.uid,
            mode,
            offset: 0,
        });
        Ok(u64::from(slot.generation) << 32 | (index as u64 + 3))
    }
    /// Exclusive create/open under one mount borrow. Reserve descriptor capacity
    /// first; never truncate or replace an existing entry.
    #[cfg(feature = "win32-write-self-test")]
    pub fn create_new_file(&mut self, path: &[u8], now: u32) -> Result<u64> {
        self.task()?;
        self.writable()?;
        if !self.handles.slots.iter().any(|s| s.file.is_none() && s.generation != u32::MAX) {
            return Err(b"mount file handle limit reached");
        }
        match self.metadata(path) {
            Ok(_) => return Err(b"create-new target exists"),
            Err(e) if e == MISSING => {},
            Err(e) => return Err(e),
        }
        self.create(path, false, 0o600, now)?;
        match self.open(path, OpenMode::ReadWrite) {
            Ok(handle) => Ok(handle),
            Err(error) => {
                self.remove(path, now)?;
                Err(error)
            }
        }
    }
    /// Narrow Win32 closed-file mutation contract. The mutable mount borrow
    /// serializes preflight, destination checks and the native operation.
    #[cfg(feature = "win32-write-self-test")]
    pub fn mutate_closed_file(&mut self, old: &[u8], new: Option<&[u8]>,
        now: u32) -> core::result::Result<(), u32> {
        let map = |e: &'static [u8]| if e == MISSING { 2u32 }
            else if e == DENIED { 5 } else { 31 };
        self.task().map_err(map)?;
        self.mutation_parent(old).map_err(map)?;
        let metadata = self.entry(old).map_err(map)?;
        if metadata.directory || metadata.uid != self.credentials.uid
            || metadata.mode & 0o200 == 0 { return Err(5); }
        self.credentials.allow(&metadata, 2).map_err(map)?;
        if self.fs.path_is_pinned(old).map_err(map)? { return Err(32); }
        if let Some(new) = new {
            self.mutation_parent(new).map_err(map)?;
            match self.entry(new) {
                Ok(_) => return Err(183),
                Err(e) if e == MISSING => {},
                Err(e) => return Err(map(e)),
            }
            self.rename(old,new,now).map_err(map)
        } else {
            self.remove(old,now).map_err(map)
        }
    }
    /// Access rights are captured at open, while inode data/size remain live.
    pub fn read_file(&mut self, descriptor: u64, out: &mut [u8]) -> Result<usize> {
        let index = self.descriptor(descriptor)?;
        let file = self.handles.slots[index].file.as_mut().unwrap();
        if !file.mode.read() {
            return Err(DENIED);
        }
        let count = self.fs.read_pin(&file.pin, file.offset, out)?;
        file.offset += count as u64;
        Ok(count)
    }
    pub fn write_file(&mut self, descriptor: u64, bytes: &[u8], now: u32) -> Result<usize> {
        self.writable()?;
        let index = self.descriptor(descriptor)?;
        let file = self.handles.slots[index].file.as_mut().unwrap();
        if !file.mode.write() {
            return Err(DENIED);
        }
        let offset = if file.mode.append() {
            self.fs.len_pin(&file.pin)?
        } else {
            file.offset
        };
        let count = self.fs.allocation_policy(self.credentials.uid == 0, |fs| {
            fs.write_pin(&file.pin, offset, bytes, now)
        })?;
        file.offset = offset + count as u64;
        Ok(count)
    }
    pub fn seek_file(&mut self, descriptor: u64, position: Seek) -> Result<u64> {
        let index = self.descriptor(descriptor)?;
        let file = self.handles.slots[index].file.as_mut().unwrap();
        let offset = match position {
            Seek::Start(offset) => Some(offset),
            Seek::Current(delta) => file.offset.checked_add_signed(delta),
            Seek::End(delta) => self.fs.len_pin(&file.pin)?.checked_add_signed(delta),
        }
        .filter(|&offset| offset <= u64::from(u32::MAX) * 4096)
        .ok_or(b"invalid file seek" as &[u8])?;
        file.offset = offset;
        Ok(offset)
    }
    pub fn truncate_file(&mut self, descriptor: u64, size: u64, now: u32) -> Result<()> {
        self.writable()?;
        let index = self.descriptor(descriptor)?;
        let file = self.handles.slots[index].file.as_ref().unwrap();
        if !file.mode.write() {
            return Err(DENIED);
        }
        self.fs.truncate_pin(&file.pin, size, now)
    }
    /// Metadata follows the inode even after its last filename is removed.
    pub fn file_metadata(&mut self, descriptor: u64) -> Result<Metadata> {
        let index = self.descriptor(descriptor)?;
        self.fs
            .metadata_pin(&self.handles.slots[index].file.as_ref().unwrap().pin)
    }
    pub fn sync_file(&mut self, descriptor: u64) -> Result<()> {
        self.descriptor(descriptor)?;
        if self.read_only {
            return Ok(());
        }
        self.fs.sync()
    }
    /// Close invalidates the descriptor even when deferred reclamation reports I/O failure.
    pub fn close_file(&mut self, descriptor: u64) -> Result<()> {
        let index = self.descriptor(descriptor)?;
        let file = self.handles.slots[index].file.take().unwrap();
        self.fs.unpin_file(file.pin)
    }
    /// Scheduler teardown must call this before reusing a task identity.
    pub fn close_task(&mut self) -> Result<()> {
        let task = self.task()?;
        let mut result = Ok(());
        for slot in &mut self.handles.slots {
            if slot
                .file
                .as_ref()
                .is_some_and(|f| f.task == task && f.uid == self.credentials.uid)
            {
                let file = slot.file.take().unwrap();
                if let Err(error) = self.fs.unpin_file(file.pin) {
                    result = Err(error);
                }
            }
        }
        result
    }
}
