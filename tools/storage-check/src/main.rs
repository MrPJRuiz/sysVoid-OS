//! Hosted adapter for the exact no_std filesystem code used by the kernel.
#![allow(dead_code)]
#[path = "../../../src/access.rs"]
mod access;
#[path = "../../../src/account_admin.rs"]
mod account_admin;
#[path = "accounts.rs"]
mod account_checks;
#[path = "../../../src/account_form.rs"]
mod account_form;
#[path = "../../../src/account_lock.rs"]
mod account_lock;
#[path = "../../../src/account_picker.rs"]
mod account_picker;
#[path = "../../../src/account_screen.rs"]
mod account_screen;
#[path = "../../../src/account_settings.rs"]
mod account_settings;
#[path = "../../../src/accounts.rs"]
mod accounts;
mod admin;
#[path = "../../../src/block_cache.rs"]
mod block_cache;
#[path = "calls.rs"]
mod calls;
mod cross_folder;
#[path = "../../../src/desktop.rs"]
mod desktop;
#[path = "../../../src/explorer.rs"]
mod explorer;
mod explorer_checks;
#[path = "../../../src/ext4.rs"]
mod ext4;
#[path = "../../../src/file_calls.rs"]
mod file_calls;
#[path = "../../../src/gpt.rs"]
mod gpt;
#[path = "handles.rs"]
mod handles;
#[path = "../../../src/jbd2.rs"]
mod jbd2;
#[path = "../../../src/keyboard.rs"]
mod keyboard;
#[path = "../../../src/launcher.rs"]
mod launcher;
#[path = "../../../src/pointer.rs"]
mod pointer;
mod recycle_checks;
#[path = "../../../src/splash.rs"]
mod splash;
#[path = "../../../src/ui.rs"]
mod ui;
#[path = "../../../src/wall_clock.rs"]
mod wall_clock;
#[path = "../../../src/storage_setup.rs"]
mod storage_setup;
mod tree_transfers;
#[path = "../../../src/usb/hid.rs"]
mod usb_hid;
#[path = "../../../src/usb/ring.rs"]
mod usb_ring;
#[path = "../../../src/user_buffer.rs"]
mod user_buffer;
use ext4::write::{Device, Filesystem};
use std::{
    collections::BTreeMap,
    fs::OpenOptions,
    io::{Read, Seek, SeekFrom, Write},
};
type Result<T> = std::result::Result<T, &'static [u8]>;
struct Disk {
    file: std::fs::File,
    sectors: u64,
    pending: BTreeMap<u64, [u8; 4096]>,
    events: usize,
    fail: usize,
    through: bool,
    discard: bool,
}
impl Disk {
    fn event(&mut self) -> Result<()> {
        // Loss remains terminal even when a mount destructor tries cleanup.
        if self.fail != 0 && self.events >= self.fail {
            return Err(b"injected power loss");
        }
        self.events += 1;
        if self.events == self.fail {
            Err(b"injected power loss")
        } else {
            Ok(())
        }
    }
    fn persist(&mut self, block: u64, data: &[u8; 4096]) -> Result<()> {
        self.event()?;
        self.file
            .seek(SeekFrom::Start(block * 4096))
            .and_then(|_| self.file.write_all(data))
            .map_err(|_| &b"host write failed"[..])
    }
}
impl Device for Disk {
    fn sectors(&self) -> u64 {
        self.sectors
    }
    fn read_sector(&mut self, lba: u64, out: &mut [u8; 512]) -> Result<()> {
        if let Some(page) = self.pending.get(&(lba / 8)) {
            out.copy_from_slice(&page[(lba as usize % 8) * 512..(lba as usize % 8 + 1) * 512]);
            return Ok(());
        }
        self.file
            .seek(SeekFrom::Start(lba * 512))
            .and_then(|_| self.file.read_exact(out))
            .map_err(|_| &b"host read failed"[..])
    }
    fn write_page(&mut self, block: u64, data: &[u8; 4096]) -> Result<()> {
        if block >= self.sectors / 8 {
            return Err(b"host write outside device");
        }
        self.event()?;
        if self.through {
            self.persist(block, data)
        } else {
            self.pending.insert(block, *data);
            Ok(())
        }
    }
    fn flush(&mut self) -> Result<()> {
        self.event()?;
        let pending = std::mem::take(&mut self.pending);
        for (block, page) in pending {
            self.persist(block, &page)?;
        }
        self.file
            .sync_all()
            .map_err(|_| &b"host flush failed"[..])?;
        self.event()
    }
    fn supports_discard(&self) -> bool {
        self.discard
    }
    fn discard(&mut self, first: u64, count: u64) -> Result<()> {
        if first
            .checked_add(count)
            .is_none_or(|end| end > self.sectors / 8)
        {
            return Err(b"host discard outside device");
        }
        for block in first..first + count {
            self.write_page(block, &[0; 4096])?;
        }
        Ok(())
    }
}
fn operation(disk: &mut Disk, args: &[String]) -> Result<()> {
    let mut cached = block_cache::Cached::new(disk);
    let read_only = args.first().is_some_and(|s| s.ends_with("-ro"))
        || (args.first().is_some_and(|s| s == "as") && args.get(5).is_some_and(|s| s == "ro"));
    let mut fs = if read_only {
        Filesystem::open_read_only(&mut cached)?
    } else {
        Filesystem::open(&mut cached)?
    };
    if args.first().is_some_and(|s| s == "as") {
        return access_operation(&mut fs, &args[1..]);
    }
    if args
        .first()
        .is_some_and(|s| s == "handles" || s == "handles-ro")
    {
        return handles::run(&mut fs, &args[1], read_only);
    }
    let now = 1_796_342_400;
    let path = || args.get(1).map(|s| s.as_bytes()).unwrap_or(b"");
    match args.first().map(String::as_str).unwrap_or("check") {
        "explorer-fixture" => {
            for uid in [1000, 1001] {
                let home = format!("home/{uid}");
                for name in ["Documents", "Downloads"] {
                    if let Ok(m) = fs.metadata(format!("{home}/{name}").as_bytes()) {
                        assert!(m.directory && m.uid == uid && m.gid == uid && m.mode & 0o777 == 0o700);
                        continue;
                    }
                    fs.create(
                        format!("{home}/{name}").as_bytes(),
                        true,
                        uid,
                        uid,
                        0o700,
                        now,
                    )?;
                }
                for (name, owner, bytes) in [
                    (
                        "welcome.txt",
                        uid,
                        format!("Private welcome for user {uid}.\n").into_bytes(),
                    ),
                    (
                        "Documents/readme.txt",
                        uid,
                        format!("Private document for user {uid}.\n").into_bytes(),
                    ),
                    ("Denied.txt", 0, b"ROOT PRIVATE DO NOT DISCLOSE".to_vec()),
                    ("binary.bin", uid, vec![0, 255, 27, 1]),
                ] {
                    let path = format!("{home}/{name}");
                    fs.create(path.as_bytes(), false, owner, owner, 0o600, now)?;
                    fs.write_at(path.as_bytes(), 0, &bytes, now)?;
                }
                for index in 0..20 {
                    fs.create(
                        format!("{home}/entry-{index:02}.txt").as_bytes(),
                        false,
                        uid,
                        uid,
                        0o600,
                        now,
                    )?;
                }
            }
        }
        "tree-ui-fixture" | "tree-big-fixture" | "tree-ui-large-fixture" => {
            let (path, uid): (&[u8], u32) = if args[0] == "tree-ui-fixture" {
                fs.create(b"home/1001/CancelTree", true, 1001, 1001, 0o700, now)?;
                fs.create(b"home/1001/CancelTree/Nested", true, 1001, 1001, 0o700, now)?;
                (b"home/1001/CancelTree/Nested/progress.bin", 1001)
            } else if args[0] == "tree-ui-large-fixture" {
                (b"home/1001/Tree/Nested/progress.bin", 1001)
            } else {
                (b"home/1000/Tree/Nested/progress.bin", 1000)
            };
            fs.create(path, false, uid, uid, 0o600, now)?;
            let data: Vec<u8> = (0..4096).map(|i| ((i * 37 + 11) % 256) as u8).collect();
            for index in 0..1025 {
                let chunk = if index == 1024 {
                    &data[..123]
                } else {
                    &data[..]
                };
                fs.write_at(path, (index * 4096) as u64, chunk, now)?;
            }
        }
        "tree-transfer-fixture" => {
            for uid in [1000, 1001] {
                let home = format!("home/{uid}");
                for name in ["Tree", "Tree/Nested", "Tree/EmptyDir", "Unreadable", "Deep"] {
                    fs.create(
                        format!("{home}/{name}").as_bytes(),
                        true,
                        uid,
                        uid,
                        0o700,
                        now,
                    )?;
                }
                for (name, size, owner) in [
                    ("Tree/note.txt", 31, uid),
                    ("Tree/Nested/data.bin", 8209, uid),
                    ("Tree/Nested/empty", 0, uid),
                    ("Unreadable/private", 17, 0),
                ] {
                    let path = format!("{home}/{name}");
                    fs.create(path.as_bytes(), false, owner, owner, 0o600, now)?;
                    let data: Vec<u8> = (0..size)
                        .map(|i| ((i * 37 + uid as usize) % 256) as u8)
                        .collect();
                    for (index, chunk) in data.chunks(4096).enumerate() {
                        fs.write_at(path.as_bytes(), (index * 4096) as u64, chunk, now)?;
                    }
                }
                let mut deep = format!("{home}/Deep");
                for _ in 0..12 {
                    deep.push_str("/d");
                    fs.create(deep.as_bytes(), true, uid, uid, 0o700, now)?;
                }
                fs.create(
                    format!("{deep}/last").as_bytes(),
                    false,
                    uid,
                    uid,
                    0o600,
                    now,
                )?;
            }
        }
        "cross-folder-fixture" => {
            for uid in [1000, 1001] {
                let home = format!("home/{uid}");
                fs.create(
                    format!("{home}/NoAccess").as_bytes(),
                    true,
                    0,
                    0,
                    0o700,
                    now,
                )?;
                fs.create(
                    format!("{home}/Locked/keep.txt").as_bytes(),
                    false,
                    uid,
                    uid,
                    0o600,
                    now,
                )?;
                fs.write_at(
                    format!("{home}/Locked/keep.txt").as_bytes(),
                    0,
                    b"keep private",
                    now,
                )?;
                for index in 0..24 {
                    fs.create(
                        format!("{home}/Folder{index:02}").as_bytes(),
                        true,
                        uid,
                        uid,
                        0o700,
                        now,
                    )?;
                }
            }
        }
        "copy-ui-fixture" => {
            let path = b"home/1001/progress.bin";
            fs.create(path, false, 1001, 1001, 0o600, now)?;
            let data: Vec<u8> = (0..4096).map(|i| ((i * 37 + 11) % 256) as u8).collect();
            for index in 0..1025 {
                let chunk = if index == 1024 {
                    &data[..123]
                } else {
                    &data[..]
                };
                fs.write_at(path, (index * 4096) as u64, chunk, now)?;
            }
        }
        "large-copy-fixture" => {
            fs.rename(b"source.bin", b"home/1000/Huge.bin", now)?;
            fs.set_metadata(b"home/1000/Huge.bin", 1000, 1000, 0o600, now)?;
        }
        "explorer-mutation-fixture" => {
            for uid in [1000, 1001] {
                let home = format!("home/{uid}");
                fs.create(
                    format!("{home}/Locked").as_bytes(),
                    true,
                    uid,
                    uid,
                    0o500,
                    now,
                )?;
                for (name, size) in [("max.bin", 65536), ("large.bin", 65537)] {
                    let path = format!("{home}/{name}");
                    fs.create(path.as_bytes(), false, uid, uid, 0o600, now)?;
                    let bytes: Vec<u8> = (0..size).map(|i| ((i * 37 + 11) % 256) as u8).collect();
                    for (index, chunk) in bytes.chunks(4096).enumerate() {
                        fs.write_at(path.as_bytes(), (index * 4096) as u64, chunk, now)?;
                    }
                }
            }
        }
        "accounts-test" | "accounts-test-ro" => account_checks::run(&mut fs, &args[1..])?,
        "calls-test" => calls::run(&mut fs)?,
        "prepare-accounts" | "prepare-accounts-ro" => {
            let mut mount = access::Mount::new(&mut fs, false);
            storage_setup::prepare(&mut mount, now)?;
        }
        "reserve-test" => {
            let mut mount = access::Mount::new(&mut fs, false);
            storage_setup::prepare_home(&mut mount, 1000, 1000, now)?;
            let credentials = access::Credentials::new(1000, 1000, &[], 0o077)?;
            let mut user = mount.task_access(91, &credentials)?;
            if args[1] == "blocks" {
                user.create(b"home/1000/filler", false, 0o600, now)?;
                let mut offset = 0;
                loop {
                    match user.write_at(b"home/1000/filler", offset, &[0x56; 4096], now) {
                        Ok(4096) => offset += 4096,
                        Err(error) if error == b"filesystem system block reserve reached" => break,
                        _ => return Err(b"unexpected data reserve result"),
                    }
                }
                let descriptor = user.open(b"home/1000/filler", access::OpenMode::ReadWrite)?;
                user.seek_file(descriptor, access::Seek::Start(offset))?;
                if user.write_file(descriptor, &[0x56; 4096], now)
                    != Err(b"filesystem system block reserve reached" as &[u8])
                {
                    return Err(b"file handle bypassed system reserve");
                }
                user.seek_file(descriptor, access::Seek::Start(0))?;
                if user.write_file(descriptor, &[0x56; 4096], now)? != 4096 {
                    return Err(b"reserve blocked an allocated-block overwrite");
                }
                user.close_file(descriptor)?;
            } else {
                for index in 0..100000 {
                    let name = format!("home/1000/filler-{index}");
                    match user.create(name.as_bytes(), false, 0o600, now) {
                        Ok(()) => {}
                        Err(error) if error == b"filesystem system inode reserve reached" => break,
                        _ => return Err(b"unexpected inode reserve result"),
                    }
                    if index == 99999 {
                        return Err(b"inode reserve was never reached");
                    }
                }
            }
            storage_setup::replace_private(&mut mount, b"users.db", &[0x87; 65536], now)?;
            storage_setup::prepare_home(&mut mount, 1001, 1001, now)?;
            storage_setup::verify(&mut mount)?;
        }
        "prepare-home" => {
            let uid = args[1].parse().map_err(|_| &b"invalid home uid"[..])?;
            let gid = args[2].parse().map_err(|_| &b"invalid home gid"[..])?;
            let mut mount = access::Mount::new(&mut fs, false);
            storage_setup::prepare_home(&mut mount, uid, gid, now)?;
        }
        "maintain-accounts" => {
            let mut mount = access::Mount::new(&mut fs, false);
            let mut maintenance = storage_setup::Maintenance::new();
            let utc: u64 = args[1]
                .parse()
                .map_err(|_| &b"invalid maintenance time"[..])?;
            assert_eq!(
                maintenance.run(&mut mount, utc, false)?,
                storage_setup::MaintenanceResult::Busy
            );
            println!("{:?}", maintenance.run(&mut mount, utc, true)?);
            assert_eq!(
                maintenance.run(&mut mount, utc + 1, true)?,
                storage_setup::MaintenanceResult::Throttled
            );
            assert_eq!(
                maintenance.run(&mut mount, utc - 1, true)?,
                storage_setup::MaintenanceResult::ClockBackwards
            );
        }
        "verify-accounts" | "verify-accounts-ro" => {
            let mut mount = access::Mount::new(&mut fs, false);
            storage_setup::verify(&mut mount)?;
        }
        "replace-account" | "replace-account-ro" => {
            let data =
                std::fs::read(&args[2]).map_err(|_| &b"account test input read failed"[..])?;
            let mut mount = access::Mount::new(&mut fs, false);
            storage_setup::replace_private(&mut mount, args[1].as_bytes(), &data, now)?;
        }
        "read-account" | "read-account-ro" => {
            let mut mount = access::Mount::new(&mut fs, false);
            let mut data = vec![0; storage_setup::MAX_RECORD];
            let size = storage_setup::read_private(&mut mount, args[1].as_bytes(), &mut data)?;
            std::fs::write(&args[2], &data[..size])
                .map_err(|_| &b"account test output write failed"[..])?;
        }
        "check" => {}
        "check-ro" => {
            if !fs.is_read_only()
                || fs
                    .create(b"readonly-probe", false, 0, 0, 0o600, now)
                    .is_ok()
                || fs.trim().is_ok()
            {
                return Err(b"raw read-only filesystem accepted a mutation");
            }
            fs.sync()?;
            let credentials = access::Credentials::new(0, 0, &[], 0o077)?;
            let mut mount = access::Mount::new(&mut fs, false);
            if mount
                .access(&credentials)
                .create(b"readonly-probe", false, 0o600, now)
                .is_ok()
            {
                return Err(b"mount weakened a read-only filesystem");
            }
        }
        "fragment" => {
            let count: usize = args[3].parse().map_err(|_| &b"invalid count"[..])?;
            for _ in 0..count {
                let end = fs.len(path())?;
                fs.write_at(path(), end, &[0x51; 4096], now)?;
                let end = fs.len(args[2].as_bytes())?;
                fs.write_at(args[2].as_bytes(), end, &[0x82; 4096], now)?;
            }
        }
        "create-many" => {
            let count: usize = args[2].parse().map_err(|_| &b"invalid count"[..])?;
            for index in 0..count {
                let name = format!("{}/entry-{index}", args[1]);
                fs.create(name.as_bytes(), false, 1000, 1000, 0o600, now)?;
            }
        }
        "write-many" => {
            let count: usize = args[2].parse().map_err(|_| &b"invalid count"[..])?;
            for _ in 0..count {
                let end = fs.len(path())?;
                fs.write_at(path(), end, &[0x6d; 4096], now)?;
            }
        }
        "list" => {
            fs.read_dir(path(), 0, |entry| {
                println!(
                    "{} {} {}",
                    entry.inode,
                    entry.file_type,
                    String::from_utf8_lossy(entry.name)
                );
                true
            })?;
        }
        "stat" => {
            let metadata = fs.metadata(path())?;
            println!(
                "uid={} gid={} mode={:o} links={} size={} directory={}",
                metadata.uid,
                metadata.gid,
                metadata.mode,
                metadata.links,
                metadata.size,
                metadata.directory
            );
        }
        "attributes" => fs.set_metadata(path(), 70000, 80000, 0o640, now)?,
        "create" => fs.create(path(), false, 1000, 1000, 0o600, now)?,
        "mkdir" => fs.create(path(), true, 1000, 1000, 0o700, now)?,
        "write" => {
            let offset = args[2].parse().map_err(|_| &b"invalid offset"[..])?;
            let data = std::fs::read(&args[3]).map_err(|_| &b"payload read failed"[..])?;
            fs.write_at(path(), offset, &data, now)?;
        }
        "truncate" => fs.truncate(
            path(),
            args[2].parse().map_err(|_| &b"invalid length"[..])?,
            now,
        )?,
        "remove" => fs.remove(path(), now)?,
        "rename" => fs.rename(path(), args[2].as_bytes(), now)?,
        "link" => fs.link(path(), args[2].as_bytes(), now)?,
        "read-range" => {
            let offset: u64 = args[2].parse().map_err(|_| &b"invalid offset"[..])?;
            let count: usize = args[3].parse().map_err(|_| &b"invalid read length"[..])?;
            if count > 1024 * 1024 {
                return Err(b"host range read is too large");
            }
            let mut out = vec![0; count];
            let read = fs.read(path(), offset, &mut out)?;
            std::fs::write(&args[4], &out[..read]).map_err(|_| &b"range extraction failed"[..])?;
        }
        "read" => {
            let mut out = vec![0; fs.len(path())? as usize];
            let n = fs.read(path(), 0, &mut out)?;
            if n != out.len() {
                return Err(b"short read");
            }
            std::fs::write(&args[2], out).map_err(|_| &b"extract failed"[..])?;
        }
        "trim" => {
            println!("discarded {} blocks", fs.trim()?);
        }
        "trim-due" => {
            let now = args[1].parse().map_err(|_| &b"invalid timestamp"[..])?;
            println!("{:?}", fs.trim_if_due(now)?);
        }
        _ => return Err(b"unknown operation"),
    }
    Ok(())
}
fn access_operation<D: Device>(fs: &mut Filesystem<'_, D>, args: &[String]) -> Result<()> {
    let parse = |s: &str| s.parse::<u32>().map_err(|_| &b"invalid test identity"[..]);
    let uid = parse(&args[0])?;
    let gid = parse(&args[1])?;
    let groups = if args[2] == "-" {
        Vec::new()
    } else {
        args[2].split(',').map(parse).collect::<Result<Vec<_>>>()?
    };
    let mask = u16::from_str_radix(&args[3], 8).map_err(|_| &b"invalid test umask"[..])?;
    let credentials = access::Credentials::new(uid, gid, &groups, mask)?;
    let read_only = match args[4].as_str() {
        "ro" => true,
        "rw" => false,
        _ => return Err(b"invalid test mount mode"),
    };
    let mut mount = access::Mount::new(fs, read_only);
    let mut fs = mount.access(&credentials);
    let args = &args[5..];
    let path = args.get(1).map_or(&b""[..], |s| s.as_bytes());
    let mode = |s: &str| u16::from_str_radix(s, 8).map_err(|_| &b"invalid test mode"[..]);
    let now = 1_796_342_400;
    match args[0].as_str() {
        "stat" => {
            let m = fs.metadata(path)?;
            println!(
                "uid={} gid={} mode={:o} links={} size={} directory={}",
                m.uid, m.gid, m.mode, m.links, m.size, m.directory
            );
        }
        "read" => {
            let mut out = vec![0; fs.metadata(path)?.size as usize];
            let n = fs.read(path, 0, &mut out)?;
            std::fs::write(&args[2], &out[..n]).map_err(|_| &b"test output failed"[..])?;
        }
        "write" => {
            let data = std::fs::read(&args[3]).map_err(|_| &b"test payload failed"[..])?;
            fs.write_at(
                path,
                args[2].parse().map_err(|_| &b"invalid offset"[..])?,
                &data,
                now,
            )?;
        }
        "truncate" => fs.truncate(
            path,
            args[2].parse().map_err(|_| &b"invalid length"[..])?,
            now,
        )?,
        "create" | "mkdir" => fs.create(path, args[0] == "mkdir", mode(&args[2])?, now)?,
        "remove" => fs.remove(path, now)?,
        "rename" => fs.rename(path, args[2].as_bytes(), now)?,
        "link" => fs.link(path, args[2].as_bytes(), now)?,
        "chmod" => fs.chmod(path, mode(&args[2])?, now)?,
        "chown" => fs.chown(path, parse(&args[2])?, parse(&args[3])?, now)?,
        "list" => {
            fs.read_dir(path, 0, |e| {
                println!("{}", String::from_utf8_lossy(e.name));
                true
            })?;
        }
        "trim" => {
            println!("{:?}", fs.trim_if_due(u64::from(now))?);
        }
        _ => return Err(b"unknown test access operation"),
    }
    Ok(())
}
fn main() {
    let mut args: Vec<_> = std::env::args().skip(1).collect();
    let mut fail = 0;
    let mut through = false;
    let mut discard = true;
    while args.first().is_some_and(|s| s.starts_with("--")) {
        let flag = args.remove(0);
        match flag.as_str() {
            "--fail-at" => fail = args.remove(0).parse().unwrap(),
            "--write-through" => through = true,
            "--no-discard" => discard = false,
            _ => panic!("unknown flag"),
        }
    }
    let path = args.remove(0);
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .unwrap();
    let metadata = file.metadata().unwrap();
    assert!(
        metadata.file_type().is_file(),
        "storage-check accepts regular disposable image files only"
    );
    let sectors = metadata.len() / 512;
    let mut disk = Disk {
        file,
        sectors,
        pending: BTreeMap::new(),
        events: 0,
        fail,
        through,
        discard,
    };
    let result = operation(&mut disk, &args);
    eprintln!("events={}", disk.events);
    if let Err(error) = result {
        eprintln!("{}", String::from_utf8_lossy(error));
        std::process::exit(if error == b"injected power loss" {
            75
        } else {
            1
        });
    }
}
