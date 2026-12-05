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
pub fn run<D: Device>(fs: &mut Filesystem<'_, D>) -> Result<()> {
    let mut memory = Memory::new();
    let mut mount = access::Mount::new(fs, false);
    crate::storage_setup::prepare(&mut mount, 1_796_342_400)?;
    let identities = [
        (1, access::Credentials::new(1000, 1000, &[], 0o077)?),
        (2, access::Credentials::new(1001, 1001, &[], 0o077)?),
        (3, access::Credentials::new(0, 0, &[], 0o077)?),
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
    // The account-facing namespace ABI: exclusive creation, ownership, pages,
    // stale cursors, access denial, and initialized name records.
    memory.put(BASE + 300, b"public/created");
    memory.put(BASE + 400, b"public/created/file");
    assert_eq!(
        call(&mut service, &mut memory, 1, 21, [BASE + 300, 14, 0o777, 0]).status,
        Status::Ok
    );
    assert_eq!(
        call(&mut service, &mut memory, 1, 20, [BASE + 400, 19, 0o666, 0]).status,
        Status::Ok
    );
    assert_eq!(
        call(&mut service, &mut memory, 1, 20, [BASE + 400, 19, 0o600, 0]).status,
        Status::Operation
    );
    assert_eq!(
        call(
            &mut service,
            &mut memory,
            1,
            25,
            [BASE + 400, 19, BASE + 8192, 32]
        )
        .status,
        Status::Ok
    );
    assert_eq!(&memory.bytes[8200..8202], &0o600_u16.to_le_bytes());
    let touches = memory.touches.get();
    assert_eq!(
        call(&mut service, &mut memory, 1, 20, [u64::MAX, 19, 0o4755, 0]).status,
        Status::Invalid
    );
    assert_eq!(
        call(
            &mut service,
            &mut memory,
            1,
            24,
            [u64::MAX, 19, u64::MAX, 0]
        )
        .status,
        Status::Invalid
    );
    assert_eq!(memory.touches.get(), touches);
    memory.put(BASE + 8192, &[0; 16]);
    assert_eq!(
        call(
            &mut service,
            &mut memory,
            1,
            22,
            [BASE + 300, 14, BASE + 8192, 296]
        )
        .status,
        Status::Ok
    );
    assert_eq!(
        u32::from_le_bytes(memory.bytes[8212..8216].try_into().unwrap()),
        1
    );
    memory.put(BASE + 500, b"public/created/later");
    assert_eq!(
        call(&mut service, &mut memory, 1, 20, [BASE + 500, 20, 0o600, 0]).status,
        Status::Ok
    );
    let snapshot = memory.bytes.clone();
    assert_eq!(
        call(
            &mut service,
            &mut memory,
            1,
            22,
            [BASE + 300, 14, BASE + 8192, 296]
        )
        .status,
        Status::Stale
    );
    assert_eq!(memory.bytes, snapshot);
    for i in 0..17 {
        let path = std::format!("public/created/item-{i:02}");
        memory.put(BASE + 500, path.as_bytes());
        assert_eq!(
            call(
                &mut service,
                &mut memory,
                1,
                20,
                [BASE + 500, path.len() as u64, 0o600, 0]
            )
            .status,
            Status::Ok
        );
    }
    memory.put(BASE + 8192, &[0; 16]);
    let snapshot = memory.bytes.clone();
    assert_eq!(
        call(
            &mut service,
            &mut memory,
            2,
            22,
            [BASE + 300, 14, BASE + 8192, 4096]
        )
        .status,
        Status::Operation
    );
    assert_eq!(memory.bytes, snapshot);
    let mut names = Vec::new();
    let mut cookie = 0_u64;
    let mut epoch = 0_u64;
    loop {
        memory.put(BASE + 8192, &[0xcc; 4096]);
        memory.put(BASE + 8192, &cookie.to_le_bytes());
        memory.put(BASE + 8200, &epoch.to_le_bytes());
        let reply = call(
            &mut service,
            &mut memory,
            1,
            22,
            [BASE + 300, 14, BASE + 8192, 4096],
        );
        assert_eq!(reply.status, Status::Ok);
        let next = u64::from_le_bytes(memory.bytes[8192..8200].try_into().unwrap());
        epoch = u64::from_le_bytes(memory.bytes[8200..8208].try_into().unwrap());
        let used = u32::from_le_bytes(memory.bytes[8208..8212].try_into().unwrap()) as usize;
        let count = u32::from_le_bytes(memory.bytes[8212..8216].try_into().unwrap()) as usize;
        assert_eq!(used, 32 + count * 264);
        assert_eq!(reply.value, used as u64);
        assert!(next >= cookie);
        assert!(epoch != 0);
        for record in memory.bytes[8224..8192 + used].chunks_exact(264) {
            let n = u16::from_le_bytes(record[6..8].try_into().unwrap()) as usize;
            assert!(n <= 255);
            assert_eq!(record[5], 0);
            assert!(record[8 + n..].iter().all(|&b| b == 0));
            names.push(record[8..8 + n].to_vec());
        }
        assert!(memory.bytes[8192 + used..12288].iter().all(|&b| b == 0xcc));
        cookie = next;
        if memory.bytes[8216] == 1 {
            break;
        }
    }
    names.sort();
    assert_eq!(names.len(), 21);
    assert!(names.contains(&b"file".to_vec()));
    assert!(names.contains(&b"item-16".to_vec()));
    assert_eq!(
        call(&mut service, &mut memory, 1, 23, [BASE + 400, 19, 0o640, 0]).status,
        Status::Ok
    );
    assert_eq!(
        call(&mut service, &mut memory, 1, 24, [BASE + 400, 19, 0, 0]).status,
        Status::Operation
    );
    assert_eq!(
        call(
            &mut service,
            &mut memory,
            3,
            24,
            [BASE + 400, 19, 70000, 80000]
        )
        .status,
        Status::Ok
    );
    assert_eq!(
        call(
            &mut service,
            &mut memory,
            3,
            25,
            [BASE + 400, 19, BASE + 8192, 32]
        )
        .status,
        Status::Ok
    );
    assert_eq!(&memory.bytes[8192..8196], &70000_u32.to_le_bytes());
    assert_eq!(&memory.bytes[8196..8200], &80000_u32.to_le_bytes());
    assert_eq!(
        call(&mut service, &mut memory, 1, 26, [0; 4]).status,
        Status::Operation
    );
    assert_eq!(
        call(&mut service, &mut memory, 3, 26, [u64::MAX; 4]).status,
        Status::Ok
    );
    memory.put(BASE + 600, b"system/accounts/storage-ready");
    assert_eq!(
        call(&mut service, &mut memory, 1, 10, [BASE + 600, 29, 0, 0]).status,
        Status::Operation
    );
    assert_eq!(
        call(
            &mut service,
            &mut memory,
            1,
            25,
            [u64::MAX, 0, BASE + 8192, 32]
        )
        .status,
        Status::Ok
    );
    assert_eq!(memory.bytes[8216], 2);
    assert_eq!(
        call(&mut service, &mut memory, 1, 27, [BASE + 8192, 16, 0, 0]).status,
        Status::Ok
    );
    assert_eq!(&memory.bytes[8192..8196], &1000_u32.to_le_bytes());
    assert_eq!(&memory.bytes[8202..8204], &[0, 0]);
    assert_eq!(&memory.bytes[8204..8208], &1_u32.to_le_bytes());
    let before = memory.bytes.clone();
    assert_eq!(
        call(&mut service, &mut memory, 1, 27, [BASE + 4096, 16, 0, 0]).status,
        Status::Fault
    );
    assert_eq!(
        call(&mut service, &mut memory, 1, 27, [BASE + 8192, 17, 0, 0]).status,
        Status::Invalid
    );
    assert_eq!(
        call(&mut service, &mut memory, 1, 27, [BASE + 8192, 16, 1, 0]).status,
        Status::Invalid
    );
    assert_eq!(
        call(&mut service, &mut memory, 99, 27, [BASE + 8192, 16, 0, 0]).status,
        Status::Operation
    );
    assert_eq!(memory.bytes, before);
    assert!(service.successes.iter().all(|&n| n > 0));
    service.update_time(1_796_342_400 + 3600);
    service.idle()?;
    assert_eq!(service.maintenance_checks, 1);
    println!(
        "PASS: creation, directory pages, stale cursors, ownership, and privileged maintenance"
    );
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
