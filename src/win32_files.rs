//! Restricted synchronous file bridge. No host filesystem or unrestricted drive access.
use crate::file_calls::{Reply, Request, Service, Status, UserMemory};

const INVALID: u32 = 87;
const NOACCESS: u32 = 998;
const BAD_HANDLE: u32 = 6;
const GENERAL: u32 = 31;
const PREFIX: &[u8] = b"win32/";
pub const MAX_PATH: usize = 260;
type Result<T> = core::result::Result<T, u32>;

/// Translate only absolute C:\ paths with conservative ASCII components.
/// No device paths, traversal, alternate streams, relative paths, or aliases.
pub fn translate(path: &[u16], out: &mut [u8; 266]) -> Result<usize> {
    if path.len() < 4 || path.len() >= MAX_PATH || !matches!(path[0], 67 | 99)
        || path[1] != 58 || path[2] != 92 { return Err(123); }
    let mut n = PREFIX.len();
    out[..n].copy_from_slice(PREFIX);
    for component in path[3..].split(|&c| c == 92) {
        if component.is_empty() || component.len() > 255 || matches!(component[0], 32 | 46)
            || matches!(component.last(), Some(32 | 46)) { return Err(123); }
        let start = n;
        for &c in component {
            let b = u8::try_from(c).map_err(|_| 123u32)?;
            if !(b.is_ascii_alphanumeric() || b"_.- ".contains(&b)) { return Err(123); }
            out[n] = b.to_ascii_lowercase();
            n += 1;
        }
        let stem = out[start..n].split(|&b| b == b'.').next().unwrap();
        if stem.last() == Some(&b' ') || matches!(stem, b"con" | b"prn" | b"aux" | b"nul")
            || (stem.len() == 4 && matches!(&stem[..3], b"com" | b"lpt")
                && stem[3].is_ascii_digit()) { return Err(123); }
        out[n] = b'/';
        n += 1;
    }
    Ok(n-1)
}

fn read_path(memory: &impl UserMemory, address: u64, out: &mut [u8; 266]) -> Result<usize> {
    let mut path = [0u16; MAX_PATH];
    for i in 0..MAX_PATH {
        let at = address.checked_add((i*2) as u64).ok_or(NOACCESS)?;
        let mut bytes = [0; 2];
        if !memory.copy_in(at, &mut bytes) { return Err(NOACCESS); }
        path[i] = u16::from_le_bytes(bytes);
        if path[i] == 0 { return translate(&path[..i], out); }
    }
    Err(123)
}

// The native open service receives a kernel-validated translated path through
// a narrow read-only adapter. It cannot read any other kernel or guest bytes.
struct PathMemory<'a>(&'a [u8]);
impl UserMemory for PathMemory<'_> {
    fn validate(&self, address: u64, len: usize, write: bool) -> bool {
        !write && address == 0 && len == self.0.len()
    }
    fn copy_in(&self, address: u64, out: &mut [u8]) -> bool {
        if !self.validate(address, out.len(), false) { return false; }
        out.copy_from_slice(self.0); true
    }
    fn copy_out(&mut self, _: u64, _: &[u8]) -> bool { false }
}
fn backend(reply: Reply) -> Result<u64> {
    match reply.status {
        Status::Ok => Ok(reply.value),
        Status::Fault => Err(NOACCESS),
        Status::Invalid => Err(INVALID),
        Status::Unavailable => Err(50),
        _ => Err(GENERAL),
    }
}

pub struct Handles([Option<u64>; 4], bool, [bool; 4]);
impl Handles {
    pub const fn new() -> Self { Self([None; 4], false, [false; 4]) }
    #[cfg(feature = "win32-write-self-test")]
    pub fn allow_write(&mut self) { self.1 = true; }
    #[cfg(feature = "win32-write-self-test")]
    fn writable_path(&self, task: u64, path: &[u8]) -> bool {
        self.1 && match task {
            0x4701 => path.starts_with(b"win32/users/user1/"),
            0x4702 => path.starts_with(b"win32/users/user2/"),
            _ => false,
        }
    }
    pub fn open(&mut self, task: u64, memory: &mut impl UserMemory, service: &mut impl Service,
        args: [u64; 5]) -> Result<u64> {
        let [path, access, share, security, tail] = args;
        // Remaining three Win64 arguments are in checked guest stack memory.
        let mut bytes = [0; 24];
        if !memory.copy_in(tail, &mut bytes) { return Err(NOACCESS); }
        let q = |i: usize| u64::from_le_bytes(bytes[i..i+8].try_into().unwrap());
        // DWORD stack arguments have unspecified upper bits.
        let read_only = access as u32 == 0x80000000 && share as u32 == 1 && q(0) as u32 == 3;
        let create = cfg!(feature = "win32-write-self-test") && self.1
            && access as u32 == 0xc0000000 && share as u32 == 0 && q(0) as u32 == 1;
        if !(read_only || create) || security != 0
            || !matches!(q(8) as u32, 0 | 128) || q(16) != 0 {
            return Err(INVALID);
        }
        let slot = self.0.iter().position(Option::is_none).ok_or(4u32)?;
        let mut normalized = [0; 266];
        let n = read_path(memory, path, &mut normalized)?;
        let h = if create {
            #[cfg(feature = "win32-write-self-test")]
            {
                if !self.writable_path(task, &normalized[..n]) { return Err(5); }
                let reply = service.create_new(task, &normalized[..n]);
                if reply.status == Status::Operation && reply.value == 80 { return Err(80); }
                backend(reply)?
            }
            #[cfg(not(feature = "win32-write-self-test"))]
            return Err(INVALID);
        } else {
            backend(service.call(task, &mut PathMemory(&normalized[..n]),
                Request { operation: 10, args: [0,n as u64,0,0] }))?
        };
        if h == 0 || h == u64::MAX { return Err(GENERAL); }
        self.0[slot] = Some(h);
        self.2[slot] = create;
        Ok(h)
    }
    pub fn read(&self, task: u64, memory: &mut impl UserMemory, service: &mut impl Service,
        args: [u64; 5]) -> Result<u64> {
        let [handle, buffer, size, count, overlapped] = args;
        let n = size as u32 as usize;
        if overlapped != 0 || n > 4096 { return Err(INVALID); }
        if !self.0.contains(&Some(handle)) { return Err(BAD_HANDLE); }
        let end = buffer.checked_add(n as u64).ok_or(NOACCESS)?;
        let count_end = count.checked_add(4).ok_or(NOACCESS)?;
        if count == 0 || !memory.validate(count, 4, true)
            || !memory.validate(buffer, n, true)
            || (n != 0 && buffer < count_end && count < end) { return Err(NOACCESS); }
        if !memory.copy_out(count, &[0;4]) { return Err(NOACCESS); }
        let read = backend(service.call(task, memory, Request { operation: 11, args: [handle, buffer, n as u64, 0] }))?;
        if read > n as u64 || !memory.copy_out(count, &(read as u32).to_le_bytes()) {
            return Err(GENERAL);
        }
        Ok(1)
    }
    #[cfg(feature = "win32-write-self-test")]
    pub fn write(&self, task: u64, memory: &mut impl UserMemory, service: &mut impl Service,
        args: [u64; 5]) -> Result<u64> {
        let [handle, buffer, size, count, overlapped] = args;
        let n = size as u32 as usize;
        if !self.1 { return Err(5); }
        if overlapped != 0 || n > 4096 { return Err(INVALID); }
        let slot = self.0.iter().position(|&h| h == Some(handle)).ok_or(BAD_HANDLE)?;
        if !self.2[slot] { return Err(5); }
        let end = buffer.checked_add(n as u64).ok_or(NOACCESS)?;
        let count_end = count.checked_add(4).ok_or(NOACCESS)?;
        if count == 0 || !memory.validate(count,4,true) || !memory.validate(buffer,n,false)
            || (n != 0 && buffer < count_end && count < end) { return Err(NOACCESS); }
        if !memory.copy_out(count,&[0;4]) { return Err(NOACCESS); }
        let written = backend(service.call(task,memory,Request {
            operation: 12, args: [handle,buffer,n as u64,0]
        }))?;
        if written > n as u64 || !memory.copy_out(count,&(written as u32).to_le_bytes()) {
            return Err(GENERAL);
        }
        Ok(1)
    }

    #[cfg(feature = "win32-write-self-test")]
    pub fn mkdir(&self, task: u64, memory: &mut impl UserMemory, service: &mut impl Service,
        path: u64, security: u64) -> Result<u64> {
        if !self.1 { return Err(5); }
        if security != 0 { return Err(INVALID); }
        let mut normalized = [0;266];
        let n = read_path(memory,path,&mut normalized)?;
        if !self.writable_path(task,&normalized[..n]) { return Err(5); }
        backend(service.call(task,&mut PathMemory(&normalized[..n]),Request {
            operation: 21, args: [0,n as u64,0o700,0]
        }))?;
        Ok(1)
    }

    #[cfg(feature = "win32-write-self-test")]
    pub fn seek(&self, task: u64, memory: &mut impl UserMemory, service: &mut impl Service,
        handle: u64, distance: u64, output: u64, origin: u64) -> Result<u64> {
        if !self.0.contains(&Some(handle)) { return Err(BAD_HANDLE); }
        let origin = origin as u32;
        if origin > 2 { return Err(INVALID); }
        // For FILE_BEGIN the native subset accepts only positions within its
        // bounded file size. Validate the complete output before cursor mutation.
        if origin == 0 && distance > u64::from(u32::MAX) * 4096 { return Err(INVALID); }
        if output != 0 && !memory.validate(output,8,true) { return Err(NOACCESS); }
        let position = backend(service.call(task,memory,Request {
            operation: 13, args: [handle,distance,u64::from(origin),0]
        }))?;
        if output != 0 && !memory.copy_out(output,&position.to_le_bytes()) { return Err(NOACCESS); }
        Ok(1)
    }

    #[cfg(feature = "win32-write-self-test")]
    pub fn flush(&self, task: u64, memory: &mut impl UserMemory, service: &mut impl Service,
        handle: u64) -> Result<u64> {
        let slot = self.0.iter().position(|&h| h == Some(handle)).ok_or(BAD_HANDLE)?;
        if !self.2[slot] { return Err(5); }
        backend(service.call(task,memory,Request { operation: 19,args:[handle,0,0,0] }))?;
        Ok(1)
    }

    #[cfg(feature = "win32-write-self-test")]
    pub fn mutate_file(&self, task: u64, memory: &impl UserMemory, service: &mut impl Service,
        old: u64, new: Option<u64>) -> Result<u64> {
        if !self.1 { return Err(5); }
        let mut source = [0;266];
        let n = read_path(memory,old,&mut source)?;
        if !self.writable_path(task,&source[..n]) { return Err(5); }
        let mut destination = [0;266];
        let target = if let Some(address) = new {
            let len = read_path(memory,address,&mut destination)?;
            if !self.writable_path(task,&destination[..len]) { return Err(5); }
            Some(&destination[..len])
        } else { None };
        service.mutate_closed_file(task,&source[..n],target)?;
        Ok(1)
    }

    pub fn close(&mut self, task: u64, memory: &mut impl UserMemory, service: &mut impl Service, handle: u64) -> Result<u64> {
        let slot = self.0.iter().position(|h| *h == Some(handle)).ok_or(BAD_HANDLE)?;
        // Native close invalidates the descriptor even on a deferred I/O error.
        self.0[slot] = None;
        self.2[slot] = false;
        backend(service.call(task, memory, Request { operation: 14, args: [handle,0,0,0] }))?;
        Ok(1)
    }
}

/// Deterministic VM-only read-only backend for exercising the same Service ABI
/// as ext4. It never accesses a disk. Task ownership and cursors are checked.
#[cfg(feature = "win32-files-self-test")]
pub struct Fixture {
    files: [Option<(u64,u64,usize)>; 8],
    next: u64,
    pub closed_tasks: usize,
}
#[cfg(feature = "win32-files-self-test")]
impl Fixture {
    pub const fn new() -> Self { Self { files: [None;8], next: 0x100000003, closed_tasks: 0 } }
    pub fn empty(&self) -> bool { self.files.iter().all(Option::is_none) }
}
#[cfg(feature = "win32-files-self-test")]
impl Service for Fixture {
    fn enabled(&self) -> bool { true }
    fn call(&mut self, task: u64, mem: &mut impl UserMemory, req: Request) -> Reply {
        let [a,b,c,_] = req.args;
        let fail = Reply { value: 0, status: Status::Operation };
        let value = match req.operation {
            10 => {
                let mut path = [0; 16];
                if b != 16 || c != 0 || !mem.copy_in(a,&mut path) || &path != b"win32/readme.txt" { return fail; }
                let Some(slot) = self.files.iter_mut().find(|s| s.is_none()) else { return fail; };
                let h = self.next; self.next += 1;
                *slot = Some((task,h,0)); h
            }
            11 | 14 => {
                let Some(slot) = self.files.iter_mut().find(|s| s.is_some_and(|(t,h,_)| t == task && h == a)) else { return fail; };
                if req.operation == 14 { *slot = None; 0 } else {
                    let (_,_,offset) = slot.as_mut().unwrap();
                    let data = b"sysVoid file\n";
                    let n = (data.len()-*offset).min(c as usize);
                    if c > 4096 || !mem.copy_out(b,&data[*offset..*offset+n]) { return fail; }
                    *offset += n; n as u64
                }
            }
            _ => return fail,
        };
        Reply { value, status: Status::Ok }
    }
    fn close_task(&mut self, task: u64) -> core::result::Result<(), &'static [u8]> {
        for slot in &mut self.files {
            if slot.is_some_and(|(t,_,_)| t == task) { *slot = None; }
        }
        self.closed_tasks += 1;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restricted_drive_paths() {
        let mut out = [0;266];
        let p: Vec<u16> = r"C:\Windows\ReadMe.TXT".encode_utf16().collect();
        let n = translate(&p,&mut out).unwrap();
        assert_eq!(&out[..n],b"win32/windows/readme.txt");
        let p: Vec<u16> = r"C:\Program Files\sysVoid.exe".encode_utf16().collect();
        let n = translate(&p,&mut out).unwrap();
        assert_eq!(&out[..n],b"win32/program files/sysvoid.exe");
        for bad in [r"C:\..\secret",r"C:\CON.txt",r"C:\a:stream",r"C:\a.",r"C:\a\\b",r"D:\file",r"C:file",r"\\server\file",r"C:\a/b"] {
            assert!(translate(&bad.encode_utf16().collect::<Vec<_>>(), &mut out).is_err(),"{bad}");
        }
    }
}
