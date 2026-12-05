//! Trusted host-only scenario driver; task IDs/credentials are not a syscall ABI.
use super::*;
use access::{Access, Credentials, Mount, OpenMode, Seek};
pub fn run<D: Device>(fs: &mut Filesystem<'_, D>, script: &str, read_only: bool) -> Result<()> {
    let script = std::fs::read_to_string(script).map_err(|_| &b"test script read failed"[..])?;
    let mut mount = Mount::new(fs, read_only);
    let mut descriptors = BTreeMap::new();
    let mut task = 1;
    let mut credentials = Credentials::new(1000, 1000, &[], 0o077)?;
    for line in script
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
    {
        let mut args: Vec<_> = line.split_whitespace().collect();
        if args[0] == "who" {
            task = args[1].parse().map_err(|_| &b"invalid task"[..])?;
            let uid = args[2].parse().map_err(|_| &b"invalid uid"[..])?;
            let gid = args[3].parse().map_err(|_| &b"invalid gid"[..])?;
            credentials = Credentials::new(uid, gid, &[], 0o077)?;
            continue;
        }
        if args[0] == "powercut" {
            core::mem::forget(mount); // Deliberately lose volatile leases, without close.
            return Ok(());
        }
        let denied = args[0] == "deny";
        if denied {
            args.remove(0);
        }
        let result = (|| {
            let mut session = mount.task_access(task, &credentials)?;
            command(&mut session, &mut descriptors, &args)
        })();
        if denied && result != Err(b"injected power loss" as &[u8]) {
            if result.is_ok() {
                return Err(b"test operation unexpectedly succeeded");
            }
        } else {
            result?;
        }
    }
    Ok(())
}
fn command<D: Device>(
    fs: &mut Access<'_, '_, '_, D>,
    names: &mut BTreeMap<String, u64>,
    args: &[&str],
) -> Result<()> {
    let number = |value: &str| {
        value
            .parse::<u64>()
            .map_err(|_| &b"invalid test number"[..])
    };
    let descriptor = |name: &str| {
        names
            .get(name)
            .copied()
            .ok_or(&b"unknown test descriptor"[..])
    };
    let now = 1_796_342_400;
    match args[0] {
        "open" => {
            let mode = match args[3] {
                "r" => OpenMode::Read,
                "w" => OpenMode::Write,
                "rw" => OpenMode::ReadWrite,
                "a" => OpenMode::Append,
                "ra" => OpenMode::ReadAppend,
                _ => return Err(b"invalid open mode"),
            };
            let fd = fs.open(args[2].as_bytes(), mode)?;
            names.insert(args[1].into(), fd);
        }
        "raw" => {
            names.insert(args[1].into(), number(args[2])?);
        }
        "read" => {
            let count = number(args[2])? as usize;
            if count > 1024 * 1024 {
                return Err(b"test read is too large");
            }
            let mut out = vec![0xcc; count];
            let result = fs.read_file(descriptor(args[1])?, &mut out);
            if let Err(error) = result {
                if error != b"injected power loss" && out.iter().any(|&b| b != 0xcc) {
                    return Err(b"denied file read changed output");
                }
                return Err(error);
            }
            std::fs::write(args[3], &out[..result.unwrap()])
                .map_err(|_| &b"test read output failed"[..])?;
        }
        "write" => {
            let bytes = std::fs::read(args[2]).map_err(|_| &b"test payload read failed"[..])?;
            fs.write_file(descriptor(args[1])?, &bytes, now)?;
        }
        "seek" => {
            let position = match args[2] {
                "start" => Seek::Start(number(args[3])?),
                "current" => Seek::Current(args[3].parse().map_err(|_| &b"invalid seek"[..])?),
                "end" => Seek::End(args[3].parse().map_err(|_| &b"invalid seek"[..])?),
                _ => return Err(b"invalid seek origin"),
            };
            println!("offset={}", fs.seek_file(descriptor(args[1])?, position)?);
        }
        "truncate" => fs.truncate_file(descriptor(args[1])?, number(args[2])?, now)?,
        "close" => fs.close_file(descriptor(args[1])?)?,
        "stat" => {
            let m = fs.file_metadata(descriptor(args[1])?)?;
            if m.size != number(args[2])? || u64::from(m.links) != number(args[3])? {
                return Err(b"handle metadata mismatch");
            }
        }
        "sync" => fs.sync_file(descriptor(args[1])?)?,
        "close-task" => fs.close_task()?,
        "trim" => {
            fs.trim_if_due(u64::from(now))?;
        }
        "unlink" => fs.remove(args[1].as_bytes(), now)?,
        "rename" => fs.rename(args[1].as_bytes(), args[2].as_bytes(), now)?,
        "link" => fs.link(args[1].as_bytes(), args[2].as_bytes(), now)?,
        "chmod" => fs.chmod(
            args[1].as_bytes(),
            u16::from_str_radix(args[2], 8).map_err(|_| &b"invalid mode"[..])?,
            now,
        )?,
        "create" => fs.create(args[1].as_bytes(), false, 0o600, now)?,
        _ => return Err(b"unknown handle test operation"),
    }
    Ok(())
}
