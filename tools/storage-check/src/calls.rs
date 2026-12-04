//! Host checks of the production dispatcher with a permission-aware memory model.
use super::*;
use file_calls::{Files, Reply, Request, Service, Status, UserMemory};
use std::cell::Cell;
const BASE: u64 = 0x10000;
struct Memory {
    bytes: Vec<u8>,
    pages: [u8; 4],
    touches: Cell<usize>,
}
impl Memory {
    fn new() -> Self {
        Self {
            bytes: vec![0xcc; 4 * 4096],
            pages: [3, 1, 3, 0],
            touches: Cell::new(0),
        }
    }
    fn put(&mut self, address: u64, bytes: &[u8]) {
        let start = (address - BASE) as usize;
        self.bytes[start..start + bytes.len()].copy_from_slice(bytes);
    }
}
impl UserMemory for Memory {
    fn validate(&self, address: u64, length: usize, write: bool) -> bool {
        self.touches.set(self.touches.get() + 1);
        if length == 0 {
            return true;
        }
        let Some(end) = address.checked_add(length as u64) else {
            return false;
        };
        if length > 4096 || address < BASE || end > BASE + self.bytes.len() as u64 {
            return false;
        }
        let first = (address - BASE) as usize / 4096;
        let last = (end - 1 - BASE) as usize / 4096;
        self.pages[first..=last]
            .iter()
            .all(|&p| p & 1 != 0 && (!write || p & 2 != 0))
    }
    fn copy_in(&self, address: u64, out: &mut [u8]) -> bool {
        if !self.validate(address, out.len(), false) {
            return false;
        }
        if out.is_empty() {
            return true;
        }
        let start = (address - BASE) as usize;
        out.copy_from_slice(&self.bytes[start..start + out.len()]);
        true
    }
    fn copy_out(&mut self, address: u64, bytes: &[u8]) -> bool {
        if !self.validate(address, bytes.len(), true) {
            return false;
        }
        if bytes.is_empty() {
            return true;
        }
        self.put(address, bytes);
        true
    }
}
fn call(
    service: &mut impl Service,
    memory: &mut Memory,
    task: u64,
    operation: u64,
    args: [u64; 4],
) -> Reply {
    service.call(task, memory, Request { operation, args })
}
pub fn run(fs: &mut Filesystem<'_, Disk>) -> Result<()> {
    let mut memory = Memory::new();
    let mut mount = access::Mount::new(fs, false);
    let identities = [
        (1, access::Credentials::new(1000, 1000, &[], 0o077)?),
        (2, access::Credentials::new(1001, 1001, &[], 0o077)?),
    ];
    let duplicate = [
        (1, access::Credentials::new(1000, 1000, &[], 0o077)?),
        (1, access::Credentials::new(1001, 1001, &[], 0o077)?),
    ];
    assert!(Files::new(&mut mount, &duplicate, 1).is_err());
    {
        let mut empty = Files::new(&mut mount, &[], 1)?;
        assert!(!empty.enabled());
        let before = memory.touches.get();
        assert_eq!(
            call(&mut empty, &mut memory, 1, 10, [u64::MAX; 4]).status,
            Status::Unavailable
        );
        assert_eq!(memory.touches.get(), before);
    }
    let mut service = Files::new(&mut mount, &identities, 1_796_342_400)?;
    memory.put(BASE, b"public/live.dat");
    memory.put(BASE + 100, b"public/other.dat");
    memory.put(BASE + 200, b"public/moved.dat");
    memory.put(BASE + 4096, b"guestfile");
    let before = memory.touches.get();
    for (task, operation, args, status) in [
        (1, u64::MAX, [u64::MAX; 4], Status::Invalid),
        (999, 10, [BASE, 15, 2, 0], Status::Operation),
        (1, 10, [u64::MAX, 15, 99, 0], Status::Invalid),
        (1, 10, [BASE, 0, 2, 0], Status::Invalid),
    ] {
        assert_eq!(
            call(&mut service, &mut memory, task, operation, args).status,
            status
        );
    }
    assert_eq!(memory.touches.get(), before);
    let result = call(&mut service, &mut memory, 1, 10, [BASE, 15, 2, 0]);
    assert_eq!(result.status, Status::Ok);
    let fd = result.value;
    let result = call(&mut service, &mut memory, 2, 10, [BASE + 100, 16, 2, 0]);
    assert_eq!(result.status, Status::Ok);
    let other = result.value;
    let before = memory.bytes.clone();
    for (task, args) in [
        (1, [fd, BASE + 4096, 1, 0]),
        (1, [fd, BASE + 4095, 2, 0]),
        (1, [fd, u64::MAX, 2, 0]),
    ] {
        assert_eq!(
            call(&mut service, &mut memory, task, 11, args).status,
            Status::Fault
        );
    }
    assert_eq!(memory.bytes, before);
    assert_eq!(
        call(&mut service, &mut memory, 1, 13, [fd, 0, 1, 0]).value,
        0
    );
    assert_eq!(
        call(&mut service, &mut memory, 2, 11, [fd, BASE + 8192, 1, 0]).status,
        Status::Operation
    );
    assert_eq!(
        call(&mut service, &mut memory, 1, 11, [other, BASE + 8192, 1, 0]).status,
        Status::Operation
    );
    assert_eq!(
        call(&mut service, &mut memory, 1, 12, [fd, BASE + 12288, 1, 0]).status,
        Status::Fault
    );
    assert_eq!(
        call(&mut service, &mut memory, 1, 12, [fd, BASE, 4097, 0]).status,
        Status::Invalid
    );
    assert_eq!(
        call(&mut service, &mut memory, 1, 13, [fd, 0, 1, 0]).value,
        0
    );
    assert_eq!(
        call(&mut service, &mut memory, 1, 18, [fd, BASE + 8192, 31, 0]).status,
        Status::Invalid
    );
    assert_eq!(
        call(&mut service, &mut memory, 1, 18, [fd, BASE + 4096, 32, 0]).status,
        Status::Fault
    );
    let reply = call(&mut service, &mut memory, 1, 18, [fd, BASE + 8192, 32, 0]);
    assert_eq!(reply.status, Status::Ok);
    assert_eq!(reply.value, 32);
    assert_eq!(&memory.bytes[8192..8196], &1000_u32.to_le_bytes());
    assert_eq!(&memory.bytes[8204..8208], &[0; 4]);
    assert_eq!(&memory.bytes[8208..8216], &8193_u64.to_le_bytes());
    assert_eq!(&memory.bytes[8216..8224], &[1, 0, 0, 0, 1, 0, 0, 0]);
    // A short read copies only its actual bytes, preserving the rest of the buffer.
    let reply = call(&mut service, &mut memory, 1, 13, [fd, 8190, 0, 0]);
    assert_eq!(reply.status, Status::Ok);
    memory.put(BASE + 8192, &[0xcc; 16]);
    let reply = call(&mut service, &mut memory, 1, 11, [fd, BASE + 8192, 16, 0]);
    assert_eq!(reply.value, 3);
    assert_eq!(reply.status, Status::Ok);
    assert_eq!(&memory.bytes[8195..8208], &[0xcc; 13]);
    assert_eq!(
        call(&mut service, &mut memory, 1, 13, [fd, 0, 0, 0]).status,
        Status::Ok
    );
    assert_eq!(
        call(&mut service, &mut memory, 1, 12, [fd, BASE + 4096, 9, 0]).value,
        9
    );
    assert_eq!(
        call(&mut service, &mut memory, 1, 17, [BASE, 15, u64::MAX, 15]).status,
        Status::Fault
    );
    assert_eq!(
        call(&mut service, &mut memory, 1, 17, [BASE, 15, BASE + 200, 16]).status,
        Status::Ok
    );
    assert_eq!(
        call(&mut service, &mut memory, 1, 16, [BASE + 200, 16, 0, 0]).status,
        Status::Ok
    );
    assert_eq!(
        call(&mut service, &mut memory, 1, 15, [fd, 3, 0, 0]).status,
        Status::Ok
    );
    assert_eq!(
        call(&mut service, &mut memory, 1, 18, [fd, BASE + 8192, 32, 0]).status,
        Status::Ok
    );
    assert_eq!(&memory.bytes[8202..8204], &[0; 2]);
    assert_eq!(&memory.bytes[8208..8216], &3_u64.to_le_bytes());
    assert_eq!(
        call(&mut service, &mut memory, 1, 19, [fd, 0, 0, 0]).status,
        Status::Ok
    );
    service.close_task(1)?;
    assert_eq!(
        call(&mut service, &mut memory, 1, 14, [fd, 0, 0, 0]).status,
        Status::Operation
    );
    assert_eq!(
        call(&mut service, &mut memory, 2, 14, [other, 0, 0, 0]).status,
        Status::Ok
    );
    service.close_task(2)?;
    assert_eq!(service.handles_remaining(), 0);
    let before = memory.touches.get();
    let reply = call(
        &mut file_calls::Unavailable,
        &mut memory,
        1,
        10,
        [u64::MAX; 4],
    );
    assert_eq!(reply.status, Status::Unavailable);
    assert_eq!(memory.touches.get(), before);
    println!("PASS: file dispatcher pointer, size, task, metadata, EOF, and teardown guards");
    Ok(())
}
