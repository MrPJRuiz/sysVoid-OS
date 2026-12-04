//! Provisional int-0x80 file calls. RAX is the value; RDX is a separate status.
//! The scheduler, not the caller's registers, supplies the task identity.
pub const FIRST: u64 = 10;
pub const LAST: u64 = 19;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u64)]
pub enum Status {
    Ok = 0,
    Invalid = 1,
    Fault = 2,
    Operation = 3,
    Unavailable = 4,
}
pub struct Request {
    pub operation: u64,
    pub args: [u64; 4],
}
pub struct Reply {
    pub value: u64,
    pub status: Status,
}
impl Reply {
    fn result(result: core::result::Result<u64, Status>) -> Self {
        match result {
            Ok(value) => Self {
                value,
                status: Status::Ok,
            },
            Err(status) => Self { value: 0, status },
        }
    }
}
pub trait UserMemory {
    fn validate(&self, address: u64, length: usize, write: bool) -> bool;
    fn copy_in(&self, address: u64, out: &mut [u8]) -> bool;
    fn copy_out(&mut self, address: u64, bytes: &[u8]) -> bool;
}
pub trait Service {
    fn enabled(&self) -> bool;
    fn call(&mut self, task: u64, memory: &mut impl UserMemory, request: Request) -> Reply;
    fn close_task(&mut self, task: u64) -> core::result::Result<(), &'static [u8]>;
}
pub struct Unavailable;
impl Service for Unavailable {
    fn enabled(&self) -> bool {
        false
    }
    fn call(&mut self, _: u64, _: &mut impl UserMemory, _: Request) -> Reply {
        Reply {
            value: 0,
            status: Status::Unavailable,
        }
    }
    fn close_task(&mut self, _: u64) -> core::result::Result<(), &'static [u8]> {
        Ok(())
    }
}

#[cfg(feature = "ext4-mutation")]
mod storage {
    use super::*;
    use crate::{
        access::{Credentials, Mount, OpenMode, Seek},
        ext4::write::Device,
    };
    type Result<T> = core::result::Result<T, Status>;
    pub struct Files<'a, 's, 'd, D: Device> {
        mount: &'a mut Mount<'s, 'd, D>,
        identities: &'a [(u64, Credentials)],
        now: u32,
        pub successes: [u32; 10],
        pub faults: u32,
        pub rejected: u32,
        pub closed_tasks: u32,
    }
    impl<'a, 's, 'd, D: Device> Files<'a, 's, 'd, D> {
        pub fn new(
            mount: &'a mut Mount<'s, 'd, D>,
            identities: &'a [(u64, Credentials)],
            now: u32,
        ) -> core::result::Result<Self, &'static [u8]> {
            if identities.len() > 32
                || identities.iter().enumerate().any(|(i, (task, _))| {
                    *task == 0 || identities[..i].iter().any(|(other, _)| other == task)
                })
            {
                return Err(b"invalid file service identities");
            }
            Ok(Self {
                mount,
                identities,
                now,
                successes: [0; 10],
                faults: 0,
                rejected: 0,
                closed_tasks: 0,
            })
        }
        pub fn handles_remaining(&self) -> usize {
            self.mount.open_handles()
        }
        fn dispatch(
            &mut self,
            task: u64,
            memory: &mut impl UserMemory,
            request: Request,
        ) -> Result<u64> {
            let index = request
                .operation
                .checked_sub(FIRST)
                .filter(|&n| n <= LAST - FIRST)
                .ok_or(Status::Invalid)? as usize;
            let credentials = &self
                .identities
                .iter()
                .find(|(id, _)| *id == task)
                .ok_or(Status::Operation)?
                .1;
            let mut session = self
                .mount
                .task_access(task, credentials)
                .map_err(|_| Status::Operation)?;
            let [a, b, c, d] = request.args;
            let op = |result: core::result::Result<u64, &'static [u8]>| {
                result.map_err(|_| Status::Operation)
            };
            let result = match request.operation {
                10 => {
                    let mode = match c {
                        0 => OpenMode::Read,
                        1 => OpenMode::Write,
                        2 => OpenMode::ReadWrite,
                        3 => OpenMode::Append,
                        4 => OpenMode::ReadAppend,
                        _ => return Err(Status::Invalid),
                    };
                    let mut path = [0; 1024];
                    let n = path_in(memory, a, b, &mut path)?;
                    op(session.open(&path[..n], mode))
                }
                11 => {
                    let n = length(c, 4096)?;
                    if !memory.validate(b, n, true) {
                        return Err(Status::Fault);
                    }
                    let mut bytes = [0; 4096];
                    let count = session
                        .read_file(a, &mut bytes[..n])
                        .map_err(|_| Status::Operation)?;
                    if !memory.copy_out(b, &bytes[..count]) {
                        return Err(Status::Fault);
                    }
                    Ok(count as u64)
                }
                12 => {
                    let n = length(c, 4096)?;
                    let mut bytes = [0; 4096];
                    if !memory.copy_in(b, &mut bytes[..n]) {
                        return Err(Status::Fault);
                    }
                    session
                        .write_file(a, &bytes[..n], self.now)
                        .map(|n| n as u64)
                        .map_err(|_| Status::Operation)
                }
                13 => {
                    let origin = match c {
                        0 => Seek::Start(b),
                        1 => Seek::Current(b as i64),
                        2 => Seek::End(b as i64),
                        _ => return Err(Status::Invalid),
                    };
                    op(session.seek_file(a, origin))
                }
                14 => session
                    .close_file(a)
                    .map(|_| 0)
                    .map_err(|_| Status::Operation),
                15 => session
                    .truncate_file(a, b, self.now)
                    .map(|_| 0)
                    .map_err(|_| Status::Operation),
                16 => {
                    let mut path = [0; 1024];
                    let n = path_in(memory, a, b, &mut path)?;
                    session
                        .remove(&path[..n], self.now)
                        .map(|_| 0)
                        .map_err(|_| Status::Operation)
                }
                17 => {
                    let mut old = [0; 1024];
                    let mut new = [0; 1024];
                    let n = path_in(memory, a, b, &mut old)?;
                    let m = path_in(memory, c, d, &mut new)?;
                    session
                        .rename(&old[..n], &new[..m], self.now)
                        .map(|_| 0)
                        .map_err(|_| Status::Operation)
                }
                18 => {
                    if c != 32 {
                        return Err(Status::Invalid);
                    }
                    if !memory.validate(b, 32, true) {
                        return Err(Status::Fault);
                    }
                    let m = session.file_metadata(a).map_err(|_| Status::Operation)?;
                    let mut bytes = [0; 32];
                    bytes[..4].copy_from_slice(&m.uid.to_le_bytes());
                    bytes[4..8].copy_from_slice(&m.gid.to_le_bytes());
                    bytes[8..10].copy_from_slice(&m.mode.to_le_bytes());
                    bytes[10..12].copy_from_slice(&m.links.to_le_bytes());
                    bytes[16..24].copy_from_slice(&m.size.to_le_bytes());
                    bytes[24..28]
                        .copy_from_slice(&(if m.directory { 2_u32 } else { 1_u32 }).to_le_bytes());
                    bytes[28..32].copy_from_slice(&1_u32.to_le_bytes());
                    if !memory.copy_out(b, &bytes) {
                        return Err(Status::Fault);
                    }
                    Ok(32)
                }
                19 => session
                    .sync_file(a)
                    .map(|_| 0)
                    .map_err(|_| Status::Operation),
                _ => Err(Status::Invalid),
            };
            if result.is_ok() {
                self.successes[index] = self.successes[index].saturating_add(1);
            }
            result
        }
    }
    impl<D: Device> Service for Files<'_, '_, '_, D> {
        fn enabled(&self) -> bool {
            !self.identities.is_empty()
        }
        fn call(&mut self, task: u64, memory: &mut impl UserMemory, request: Request) -> Reply {
            if self.identities.is_empty() {
                return Unavailable.call(task, memory, request);
            }
            let result = self.dispatch(task, memory, request);
            if result == Err(Status::Fault) {
                self.faults = self.faults.saturating_add(1);
            }
            if result == Err(Status::Operation) {
                self.rejected = self.rejected.saturating_add(1);
            }
            Reply::result(result)
        }
        fn close_task(&mut self, task: u64) -> core::result::Result<(), &'static [u8]> {
            let credentials = &self
                .identities
                .iter()
                .find(|(id, _)| *id == task)
                .ok_or(b"unknown file service task" as &[u8])?
                .1;
            self.mount.task_access(task, credentials)?.close_task()?;
            self.closed_tasks = self.closed_tasks.saturating_add(1);
            Ok(())
        }
    }
    fn length(value: u64, max: usize) -> Result<usize> {
        usize::try_from(value)
            .ok()
            .filter(|&n| n <= max)
            .ok_or(Status::Invalid)
    }
    fn path_in(
        memory: &impl UserMemory,
        address: u64,
        count: u64,
        out: &mut [u8; 1024],
    ) -> Result<usize> {
        let n = length(count, 1024)?;
        if n == 0 {
            return Err(Status::Invalid);
        }
        if !memory.copy_in(address, &mut out[..n]) {
            return Err(Status::Fault);
        }
        Ok(n)
    }
}
#[cfg(feature = "ext4-mutation")]
pub use storage::Files;
