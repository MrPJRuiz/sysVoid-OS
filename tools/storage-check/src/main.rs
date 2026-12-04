//! Hosted adapter for the exact no_std filesystem code used by the kernel.
#![allow(dead_code)]
#[path = "../../../src/ext4.rs"]
mod ext4;
#[path = "../../../src/gpt.rs"]
mod gpt;
#[path = "../../../src/jbd2.rs"]
mod jbd2;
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
    let mut fs = Filesystem::open(disk)?;
    let now = 1_796_342_400;
    let path = || args.get(1).map(|s| s.as_bytes()).unwrap_or(b"");
    match args.first().map(String::as_str).unwrap_or("check") {
        "check" => {}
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
