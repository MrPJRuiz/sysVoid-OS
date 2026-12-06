//! Provisional int-0x80 file calls. RAX is the value; RDX is a separate status.
//! The scheduler, not the caller's registers, supplies the task identity.
pub const FIRST: u64 = 10;
pub const LAST: u64 = 27;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u64)]
pub enum Status {
    Ok = 0,
    Invalid = 1,
    Fault = 2,
    Operation = 3,
    Unavailable = 4,
    Stale = 5,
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
    #[cfg(feature = "win32-write-self-test")]
    fn create_new(&mut self, _task: u64, _path: &[u8]) -> Reply {
        Reply { value: 0, status: Status::Unavailable }
    }
    #[cfg(feature = "win32-write-self-test")]
    fn mutate_closed_file(&mut self, _task: u64, _old: &[u8], _new: Option<&[u8]>)
        -> core::result::Result<(),u32> { Err(50) }
    #[cfg(feature = "win32-registry-self-test")]
    fn registry_call(&mut self, _task: u64, _memory: &mut impl UserMemory,
        _operation: u64, _args: [u64;5]) -> u32 { 50 }
    #[cfg(feature = "win32-spawn-self-test")]
    fn process_call(&mut self,_task:u64,_memory:&mut impl UserMemory,_op:u64,_args:[u64;5])
        -> Option<core::result::Result<u64,u32>> {None}
    fn close_task(&mut self, task: u64) -> core::result::Result<(), &'static [u8]>;
    /// Called only by the scheduler when no task remains runnable.
    fn idle(&mut self) -> core::result::Result<(), &'static [u8]> {
        Ok(())
    }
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
        maintenance: crate::storage_setup::Maintenance,
        pub maintenance_checks: u32,
        pub successes: [u32; 18],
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
            if !identities.is_empty() {
                crate::storage_setup::verify(mount)?;
            }
            Ok(Self {
                mount,
                identities,
                now,
                maintenance: crate::storage_setup::Maintenance::new(),
                maintenance_checks: 0,
                successes: [0; 18],
                faults: 0,
                rejected: 0,
                closed_tasks: 0,
            })
        }
        /// Trusted clock/event-loop integration; never populated from user arguments.
        pub fn update_time(&mut self, now: u32) {
            self.now = now;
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
                    let bytes = metadata_bytes(&m);
                    if !memory.copy_out(b, &bytes) {
                        return Err(Status::Fault);
                    }
                    Ok(32)
                }
                19 => session
                    .sync_file(a)
                    .map(|_| 0)
                    .map_err(|_| Status::Operation),
                20 | 21 => {
                    if d != 0
                        || c > u64::from(u16::MAX)
                        || c & !0o1777 != 0
                        || (request.operation == 20 && c & 0o1000 != 0)
                    {
                        return Err(Status::Invalid);
                    }
                    let mut path = [0; 1024];
                    let n = path_in(memory, a, b, &mut path)?;
                    session
                        .create(&path[..n], request.operation == 21, c as u16, self.now)
                        .map(|_| 0)
                        .map_err(|_| Status::Operation)
                }
                22 => {
                    let capacity = length(d, 4096)?;
                    if capacity < 296 {
                        return Err(Status::Invalid);
                    }
                    if !memory.validate(c, capacity, true) {
                        return Err(Status::Fault);
                    }
                    let mut header = [0; 16];
                    if !memory.copy_in(c, &mut header) {
                        return Err(Status::Fault);
                    }
                    let cookie = u64::from_le_bytes(header[..8].try_into().unwrap());
                    let epoch = u64::from_le_bytes(header[8..16].try_into().unwrap());
                    let current = session.namespace_epoch();
                    if !(cookie == 0 && epoch == 0) && epoch != current {
                        return Err(Status::Stale);
                    }
                    let mut path = [0; 1024];
                    let n = path_in_root(memory, a, b, &mut path)?;
                    let mut bytes = [0; 4096];
                    let mut used = 32;
                    let mut count = 0_u32;
                    let mut eof = true;
                    let next = session
                        .read_dir(&path[..n], cookie, |entry| {
                            if used + 264 > capacity {
                                eof = false;
                                return false;
                            }
                            bytes[used..used + 4].copy_from_slice(&entry.inode.to_le_bytes());
                            bytes[used + 4] = entry.file_type;
                            bytes[used + 6..used + 8]
                                .copy_from_slice(&(entry.name.len() as u16).to_le_bytes());
                            bytes[used + 8..used + 8 + entry.name.len()]
                                .copy_from_slice(entry.name);
                            used += 264;
                            count += 1;
                            true
                        })
                        .map_err(|_| Status::Operation)?;
                    if next < cookie {
                        return Err(Status::Invalid);
                    }
                    bytes[..8].copy_from_slice(&next.to_le_bytes());
                    bytes[8..16].copy_from_slice(&current.to_le_bytes());
                    bytes[16..20].copy_from_slice(&(used as u32).to_le_bytes());
                    bytes[20..24].copy_from_slice(&count.to_le_bytes());
                    bytes[24..28].copy_from_slice(&u32::from(eof).to_le_bytes());
                    bytes[28..32].copy_from_slice(&1_u32.to_le_bytes());
                    if !memory.copy_out(c, &bytes[..used]) {
                        return Err(Status::Fault);
                    }
                    Ok(used as u64)
                }
                23 | 24 => {
                    if request.operation == 23
                        && (d != 0 || c > u64::from(u16::MAX) || c & !0o1777 != 0)
                    {
                        return Err(Status::Invalid);
                    }
                    if request.operation == 24
                        && (c > u64::from(u32::MAX) || d > u64::from(u32::MAX))
                    {
                        return Err(Status::Invalid);
                    }
                    let mut path = [0; 1024];
                    let n = path_in(memory, a, b, &mut path)?;
                    let result = if request.operation == 23 {
                        session.chmod(&path[..n], c as u16, self.now)
                    } else {
                        session.chown(&path[..n], c as u32, d as u32, self.now)
                    };
                    result.map(|_| 0).map_err(|_| Status::Operation)
                }
                25 => {
                    if d != 32 {
                        return Err(Status::Invalid);
                    }
                    if !memory.validate(c, 32, true) {
                        return Err(Status::Fault);
                    }
                    let mut path = [0; 1024];
                    let n = path_in_root(memory, a, b, &mut path)?;
                    let m = session
                        .metadata(&path[..n])
                        .map_err(|_| Status::Operation)?;
                    if !memory.copy_out(c, &metadata_bytes(&m)) {
                        return Err(Status::Fault);
                    }
                    Ok(32)
                }
                27 => {
                    if b != 16 || c != 0 || d != 0 {
                        return Err(Status::Invalid);
                    }
                    if !memory.validate(a, 16, true) {
                        return Err(Status::Fault);
                    }
                    let (uid, gid, mask) = session.identity();
                    let mut bytes = [0; 16];
                    bytes[..4].copy_from_slice(&uid.to_le_bytes());
                    bytes[4..8].copy_from_slice(&gid.to_le_bytes());
                    bytes[8..10].copy_from_slice(&mask.to_le_bytes());
                    bytes[12..16].copy_from_slice(&1_u32.to_le_bytes());
                    if !memory.copy_out(a, &bytes) {
                        return Err(Status::Fault);
                    }
                    Ok(16)
                }
                26 => session
                    .trim_if_due(u64::from(self.now))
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
        #[cfg(feature = "win32-write-self-test")]
        fn create_new(&mut self, task: u64, path: &[u8]) -> Reply {
            let result: Result<core::result::Result<u64, &'static [u8]>> = (|| {
                let credentials = &self.identities.iter().find(|(id, _)| *id == task)
                    .ok_or(Status::Operation)?.1;
                let mut session = self.mount.task_access(task, credentials).map_err(|_| Status::Operation)?;
                Ok(session.create_new_file(path, self.now))
            })();
            match result {
                Ok(Ok(handle)) => Reply::result(Ok(handle)),
                Ok(Err(e)) if e == b"create-new target exists" => Reply { value: 80, status: Status::Operation },
                _ => Reply::result(Err(Status::Operation)),
            }
        }
        #[cfg(feature = "win32-write-self-test")]
        fn mutate_closed_file(&mut self, task: u64, old: &[u8], new: Option<&[u8]>)
            -> core::result::Result<(),u32> {
            let credentials = &self.identities.iter().find(|(id, _)| *id == task)
                .ok_or(5u32)?.1;
            let mut session = self.mount.task_access(task,credentials).map_err(|_| 5u32)?;
            session.mutate_closed_file(old,new,self.now)
        }
        fn idle(&mut self) -> core::result::Result<(), &'static [u8]> {
            if self.identities.is_empty() {
                return Ok(());
            }
            self.maintenance
                .run(self.mount, u64::from(self.now), true)?;
            self.maintenance_checks = self.maintenance_checks.saturating_add(1);
            Ok(())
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
    fn metadata_bytes(m: &crate::ext4::write::Metadata) -> [u8; 32] {
        let mut bytes = [0; 32];
        bytes[..4].copy_from_slice(&m.uid.to_le_bytes());
        bytes[4..8].copy_from_slice(&m.gid.to_le_bytes());
        bytes[8..10].copy_from_slice(&m.mode.to_le_bytes());
        bytes[10..12].copy_from_slice(&m.links.to_le_bytes());
        bytes[16..24].copy_from_slice(&m.size.to_le_bytes());
        bytes[24..28].copy_from_slice(&(if m.directory { 2_u32 } else { 1_u32 }).to_le_bytes());
        bytes[28..32].copy_from_slice(&1_u32.to_le_bytes());
        bytes
    }
    fn path_in_root(
        memory: &impl UserMemory,
        address: u64,
        count: u64,
        out: &mut [u8; 1024],
    ) -> Result<usize> {
        if count == 0 {
            return Ok(0);
        }
        path_in(memory, address, count, out)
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
