//! Idempotent storage provisioning for the future local-account service.
//! This initializes no user identity, password, database, or login session.
use crate::access::{Access, Credentials, Mount};
use crate::ext4::write::{Device, Metadata};
type Result<T> = core::result::Result<T, &'static [u8]>;
const MISSING: &[u8] = b"ext4 path entry is missing";
const STATE: &[u8] = b"system/accounts/storage-ready";
const STAGE: &[u8] = b"system/accounts/.storage-ready.new";
const CONTENTS: &[u8] = b"SYSVOID ACCOUNT STORAGE V1\n";
fn checked(m: &Metadata, directory: bool, mode: u16) -> Result<()> {
    if m.uid != 0
        || m.gid != 0
        || m.directory != directory
        || m.mode != mode
        || m.has_attributes
        || (directory && m.links < 2)
        || (!directory && m.links != 1)
    {
        Err(b"unsafe account storage ownership, mode, type, or attributes")
    } else {
        Ok(())
    }
}
fn optional<D: Device>(root: &mut Access<'_, '_, '_, D>, path: &[u8]) -> Result<Option<Metadata>> {
    match root.metadata(path) {
        Ok(m) => Ok(Some(m)),
        Err(e) if e == MISSING => Ok(None),
        Err(e) => Err(e),
    }
}
pub fn prepare<D: Device>(mount: &mut Mount<'_, '_, D>, now: u32) -> Result<()> {
    if mount.is_read_only() {
        return Err(b"account storage requires a writable mount");
    }
    let credentials = Credentials::new(0, 0, &[], 0)?;
    let mut root = mount.access(&credentials);
    checked(&root.metadata(b"")?, true, 0o755)?;
    for (path, mode) in [
        (b"system" as &[u8], 0o755),
        (b"system/accounts", 0o700),
        (b"home", 0o755),
        (b"tmp", 0o1777),
        (b".sysvoid", 0o700),
    ] {
        if let Some(m) = optional(&mut root, path)? {
            checked(&m, true, mode)?;
        } else {
            root.create(path, true, mode, now)?;
        }
    }
    if let Some(m) = optional(&mut root, STATE)? {
        checked(&m, false, 0o600)?;
        let mut bytes = [0; CONTENTS.len()];
        if m.size != CONTENTS.len() as u64
            || root.read(STATE, 0, &mut bytes)? != CONTENTS.len()
            || &bytes != CONTENTS
        {
            return Err(b"invalid account storage readiness record");
        }
        return Ok(());
    }
    if let Some(m) = optional(&mut root, STAGE)? {
        checked(&m, false, 0o600)?;
        if m.size > 4096 {
            return Err(b"oversized account storage staging file");
        }
        root.remove(STAGE, now)?;
    }
    root.create(STAGE, false, 0o600, now)?;
    root.write_at(STAGE, 0, CONTENTS, now)?;
    root.rename(STAGE, STATE, now)?;
    Ok(())
}

const PREFIX: &[u8] = b"system/accounts/";
const UPDATE: &[u8] = b"system/accounts/.account-update";
pub const MAX_RECORD: usize = 64 * 1024;
fn record_path(name: &[u8], out: &mut [u8; 272]) -> Result<usize> {
    if name.is_empty()
        || name.len() > 255
        || name == b"."
        || name == b".."
        || name.contains(&0)
        || name.contains(&b'/')
        || matches!(
            name,
            b"storage-ready" | b".storage-ready.new" | b".account-update"
        )
    {
        return Err(b"invalid or reserved account storage record name");
    }
    out[..PREFIX.len()].copy_from_slice(PREFIX);
    out[PREFIX.len()..PREFIX.len() + name.len()].copy_from_slice(name);
    Ok(PREFIX.len() + name.len())
}
fn verify_root<D: Device>(root: &mut Access<'_, '_, '_, D>) -> Result<()> {
    checked(&root.metadata(b"")?, true, 0o755)?;
    for (path, mode) in [
        (b"system" as &[u8], 0o755),
        (b"system/accounts", 0o700),
        (b"home", 0o755),
        (b"tmp", 0o1777),
        (b".sysvoid", 0o700),
    ] {
        checked(&root.metadata(path)?, true, mode)?;
    }
    let m = root.metadata(STATE)?;
    checked(&m, false, 0o600)?;
    let mut bytes = [0; CONTENTS.len()];
    if m.size != CONTENTS.len() as u64
        || root.read(STATE, 0, &mut bytes)? != CONTENTS.len()
        || &bytes != CONTENTS
    {
        return Err(b"invalid account storage readiness record");
    }
    Ok(())
}
/// Verification never provisions or writes, including on a read-only filesystem.
pub fn verify<D: Device>(mount: &mut Mount<'_, '_, D>) -> Result<()> {
    let credentials = Credentials::new(0, 0, &[], 0)?;
    verify_root(&mut mount.access(&credentials))
}
/// Publish a complete private record by a final journaled rename. The account
/// service must serialize semantic updates; this function serializes disk I/O.
pub fn replace_private<D: Device>(
    mount: &mut Mount<'_, '_, D>,
    name: &[u8],
    bytes: &[u8],
    now: u32,
) -> Result<()> {
    if bytes.len() > MAX_RECORD {
        return Err(b"account storage record exceeds limit");
    }
    let mut path = [0; 272];
    let length = record_path(name, &mut path)?;
    prepare(mount, now)?;
    let credentials = Credentials::new(0, 0, &[], 0)?;
    let mut root = mount.access(&credentials);
    if let Some(m) = optional(&mut root, &path[..length])? {
        checked(&m, false, 0o600)?;
        if m.size > MAX_RECORD as u64 {
            return Err(b"oversized existing account storage record");
        }
    }
    if let Some(m) = optional(&mut root, UPDATE)? {
        checked(&m, false, 0o600)?;
        if m.size > MAX_RECORD as u64 {
            return Err(b"oversized account storage update");
        }
        root.remove(UPDATE, now)?;
    }
    root.create(UPDATE, false, 0o600, now)?;
    for (index, chunk) in bytes.chunks(4096).enumerate() {
        root.write_at(UPDATE, (index * 4096) as u64, chunk, now)?;
    }
    root.rename(UPDATE, &path[..length], now)
}
/// Only a complete, validated read reaches the caller's initialized output.
pub fn read_private<D: Device>(
    mount: &mut Mount<'_, '_, D>,
    name: &[u8],
    out: &mut [u8],
) -> Result<usize> {
    let mut path = [0; 272];
    let length = record_path(name, &mut path)?;
    let credentials = Credentials::new(0, 0, &[], 0)?;
    let mut root = mount.access(&credentials);
    verify_root(&mut root)?;
    let m = root.metadata(&path[..length])?;
    checked(&m, false, 0o600)?;
    if m.size > MAX_RECORD as u64 || m.size > out.len() as u64 {
        return Err(b"account record or output exceeds limit");
    }
    let mut scratch = [0; MAX_RECORD];
    let size = m.size as usize;
    if root.read(&path[..length], 0, &mut scratch[..size])? != size {
        return Err(b"short account storage record read");
    }
    out[..size].copy_from_slice(&scratch[..size]);
    Ok(size)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaintenanceResult {
    Busy,
    ReadOnly,
    Throttled,
    ClockBackwards,
    Trim(crate::ext4::write::TrimOutcome),
}
pub struct Maintenance {
    last_seen: Option<u64>,
    last_probe: Option<u64>,
}
impl Maintenance {
    pub const fn new() -> Self {
        Self {
            last_seen: None,
            last_probe: None,
        }
    }
    /// The scheduler supplies trusted UTC and idle state. The persistent trim
    /// record, not this RAM throttle, determines whether a full week has elapsed.
    pub fn run<D: Device>(
        &mut self,
        mount: &mut Mount<'_, '_, D>,
        utc: u64,
        idle: bool,
    ) -> Result<MaintenanceResult> {
        if !idle {
            return Ok(MaintenanceResult::Busy);
        }
        if mount.is_read_only() {
            return Ok(MaintenanceResult::ReadOnly);
        }
        if self.last_seen.is_some_and(|last| utc < last) {
            self.last_seen = Some(utc);
            self.last_probe = Some(utc);
            return Ok(MaintenanceResult::ClockBackwards);
        }
        self.last_seen = Some(utc);
        if self
            .last_probe
            .is_some_and(|last| utc >= last && utc - last < 3600)
        {
            return Ok(MaintenanceResult::Throttled);
        }
        verify(mount)?;
        let credentials = Credentials::new(0, 0, &[], 0o077)?;
        let outcome = mount.access(&credentials).trim_if_due(utc)?;
        self.last_probe = Some(utc);
        Ok(MaintenanceResult::Trim(outcome))
    }
}
/// Native validation uses synthetic bytes only; no account data are provisioned.
pub fn verify_record_roundtrip<D: Device>(mount: &mut Mount<'_, '_, D>, now: u32) -> Result<()> {
    prepare(mount, now)?;
    verify(mount)?;
    prepare_home(mount, 70000, 80000, now)?;
    let root = Credentials::new(0, 0, &[], 0)?;
    mount.access(&root).remove(b"home/70000", now)?;
    replace_private(
        mount,
        b"storage-probe",
        b"storage-only initial record\n",
        now,
    )?;
    replace_private(mount, b"storage-probe", b"storage-only replacement\n", now)?;
    verify_record_contents(mount)?;
    let mut short = [0xcc; 1];
    if read_private(mount, b"storage-probe", &mut short).is_ok() || short != [0xcc; 1] {
        return Err(b"short private record output was modified");
    }
    Ok(())
}
pub fn verify_record_contents<D: Device>(mount: &mut Mount<'_, '_, D>) -> Result<()> {
    const EXPECTED: &[u8] = b"storage-only replacement\n";
    let mut data = [0xcc; 64];
    let count = read_private(mount, b"storage-probe", &mut data)?;
    if count != EXPECTED.len()
        || &data[..count] != EXPECTED
        || data[count..].iter().any(|&b| b != 0xcc)
    {
        return Err(b"private account record roundtrip failed");
    }
    Ok(())
}

pub(crate) fn home_path(uid: u32, out: &mut [u8; 16]) -> Result<usize> {
    if uid == 0 || uid == u32::MAX {
        return Err(b"reserved home user identity");
    }
    out[..5].copy_from_slice(b"home/");
    let mut digits = [0; 10];
    let mut value = uid;
    let mut start = digits.len();
    while value != 0 {
        start -= 1;
        digits[start] = b'0' + (value % 10) as u8;
        value /= 10;
    }
    out[5..5 + digits.len() - start].copy_from_slice(&digits[start..]);
    Ok(5 + digits.len() - start)
}
/// Numeric home paths remain stable if the account service renames a login.
/// Only a validated, empty root-owned partial directory can be adopted on retry.
pub fn prepare_home<D: Device>(
    mount: &mut Mount<'_, '_, D>,
    uid: u32,
    gid: u32,
    now: u32,
) -> Result<()> {
    let mut path = [0; 16];
    let count = home_path(uid, &mut path)?;
    if gid == 0 || gid == u32::MAX {
        return Err(b"reserved home group identity");
    }
    prepare(mount, now)?;
    let credentials = Credentials::new(0, 0, &[], 0)?;
    let mut root = mount.access(&credentials);
    if optional(&mut root, &path[..count])?.is_none() {
        root.create(&path[..count], true, 0o700, now)?;
    }
    let m = root.metadata(&path[..count])?;
    if !m.directory || m.mode != 0o700 || m.has_attributes || m.links < 2 {
        return Err(b"unsafe account home type, mode, or attributes");
    }
    if m.uid == uid && m.gid == gid {
        return Ok(());
    }
    if m.uid != 0 || m.gid != 0 {
        return Err(b"account home belongs to another identity");
    }
    let mut empty = true;
    root.read_dir(&path[..count], 0, |entry| {
        if entry.name != b"." && entry.name != b".." {
            empty = false;
        }
        true
    })?;
    if !empty {
        return Err(b"root-owned partial home is not empty");
    }
    root.chown(&path[..count], uid, gid, now)
}
