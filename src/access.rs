//! Credential-bound path operations on one exclusively mounted filesystem.
//! Credentials are supplied by trusted kernel code, never decoded from a user's
//! operation arguments. This is not yet a userspace descriptor or syscall ABI.
use crate::ext4::write::{Device, DirectoryEntry, Filesystem, Metadata, TrimOutcome};
type Result<T> = core::result::Result<T, &'static [u8]>;
#[path = "access/handles.rs"]
mod handles;
pub use handles::{OpenMode, Seek};
const DENIED: &[u8] = b"filesystem permission denied";
const MISSING: &[u8] = b"ext4 path entry is missing";

pub struct Credentials {
    uid: u32,
    gid: u32,
    groups: [u32; 16],
    count: usize,
    umask: u16,
}
impl Credentials {
    /// Construct only from an authenticated kernel task or system-service identity.
    pub fn new(uid: u32, gid: u32, groups: &[u32], umask: u16) -> Result<Self> {
        if groups.len() > 16 || umask & !0o777 != 0 {
            return Err(b"unsupported filesystem credentials");
        }
        let mut value = Self {
            uid,
            gid,
            groups: [0; 16],
            count: groups.len(),
            umask,
        };
        value.groups[..groups.len()].copy_from_slice(groups);
        Ok(value)
    }
    fn member(&self, gid: u32) -> bool {
        self.gid == gid || self.groups[..self.count].contains(&gid)
    }
    fn allow(&self, metadata: &Metadata, need: u16) -> Result<()> {
        // No set-ID execution or directory group inheritance exists yet.
        if metadata.mode & 0o6000 != 0 || metadata.has_attributes {
            return Err(b"set-ID modes or alternate filesystem attributes are unsupported");
        }
        if self.uid == 0 {
            return Ok(());
        }
        let shift = if self.uid == metadata.uid {
            6
        } else if self.member(metadata.gid) {
            3
        } else {
            0
        };
        if (metadata.mode >> shift) & need == need {
            Ok(())
        } else {
            Err(DENIED)
        }
    }
}

/// Trusted mount setup fixes write policy before issuing credential sessions.
pub struct Mount<'s, 'd, D: Device> {
    fs: &'s mut Filesystem<'d, D>,
    read_only: bool,
    handles: handles::Table,
    epoch: u64,
}
impl<'s, 'd, D: Device> Mount<'s, 'd, D> {
    pub fn new(fs: &'s mut Filesystem<'d, D>, read_only: bool) -> Self {
        let read_only = read_only || fs.is_read_only();
        Self {
            fs,
            read_only,
            handles: handles::Table::new(),
            epoch: 1,
        }
    }
    pub fn access<'m, 'c>(&'m mut self, credentials: &'c Credentials) -> Access<'m, 'd, 'c, D> {
        Access {
            fs: self.fs,
            credentials,
            read_only: self.read_only,
            task: None,
            handles: &mut self.handles,
            epoch: &mut self.epoch,
        }
    }
    pub fn is_read_only(&self) -> bool {
        self.read_only
    }
    #[cfg(any(feature = "registry-editor-preview",feature = "win32-desktop-self-test"))]
    pub(crate) fn sync_registry(&mut self) -> Result<()> {
        if self.read_only {return Err(b"registry mount is read-only");}
        self.fs.sync()
    }
    pub fn open_handles(&self) -> usize {
        self.handles
            .slots
            .iter()
            .filter(|slot| slot.file.is_some())
            .count()
    }
    /// The scheduler supplies a nonzero, non-reused task ID; never a user argument.
    pub fn task_access<'m, 'c>(
        &'m mut self,
        task: u64,
        credentials: &'c Credentials,
    ) -> Result<Access<'m, 'd, 'c, D>> {
        if task == 0 {
            return Err(b"invalid filesystem task identity");
        }
        Ok(Access {
            fs: self.fs,
            credentials,
            read_only: self.read_only,
            task: Some(task),
            handles: &mut self.handles,
            epoch: &mut self.epoch,
        })
    }
}
impl<D: Device> Drop for Mount<'_, '_, D> {
    fn drop(&mut self) {
        // Explicit close_task reports errors; drop still releases every lease.
        for slot in &mut self.handles.slots {
            if let Some(file) = slot.file.take() {
                let _ = self.fs.unpin_file(file.pin);
            }
        }
    }
}

/// Holds the mount borrow across checks and mutation, preventing lookup races.
pub struct Access<'s, 'd, 'c, D: Device> {
    fs: &'s mut Filesystem<'d, D>,
    credentials: &'c Credentials,
    read_only: bool,
    task: Option<u64>,
    handles: &'s mut handles::Table,
    epoch: &'s mut u64,
}
impl<'s, 'd, 'c, D: Device> Access<'s, 'd, 'c, D> {
    fn writable(&self) -> Result<()> {
        if self.read_only {
            Err(b"filesystem mount is read-only")
        } else {
            Ok(())
        }
    }
    fn path(path: &[u8], root: bool) -> Result<()> {
        if path.is_empty() {
            return if root {
                Ok(())
            } else {
                Err(b"root is not a mutable entry")
            };
        }
        if path.len() > 1024 {
            return Err(b"filesystem path is too long");
        }
        let mut count = 0;
        for component in path.split(|&b| b == b'/') {
            count += 1;
            if count > 16
                || component.is_empty()
                || component.len() > 255
                || component == b"."
                || component == b".."
                || component.contains(&0)
            {
                return Err(b"invalid filesystem path component");
            }
        }
        Ok(())
    }
    fn parent_path(path: &[u8]) -> &[u8] {
        path.iter()
            .rposition(|&b| b == b'/')
            .map_or(b"", |at| &path[..at])
    }
    fn parent(&mut self, path: &[u8]) -> Result<Metadata> {
        Self::path(path, false)?;
        let mut parent = self.fs.metadata(b"")?;
        self.search(&parent)?;
        for (at, &byte) in path.iter().enumerate() {
            if byte == b'/' {
                parent = self.fs.metadata(&path[..at])?;
                self.search(&parent)?;
            }
        }
        Ok(parent)
    }
    fn search(&self, metadata: &Metadata) -> Result<()> {
        if !metadata.directory {
            return Err(b"path component is not a directory");
        }
        self.credentials.allow(metadata, 1)
    }
    fn entry(&mut self, path: &[u8]) -> Result<Metadata> {
        Self::path(path, true)?;
        if !path.is_empty() {
            self.parent(path)?;
        }
        self.fs.metadata(path)
    }
    fn mutation_parent(&mut self, path: &[u8]) -> Result<Metadata> {
        self.writable()?;
        if *self.epoch == u64::MAX {
            return Err(b"namespace epoch exhausted");
        }
        let parent = self.parent(path)?;
        self.credentials.allow(&parent, 3)?;
        Ok(parent)
    }
    fn sticky(&self, parent: &Metadata, entry: &Metadata) -> Result<()> {
        if parent.mode & 0o1000 != 0
            && self.credentials.uid != 0
            && self.credentials.uid != parent.uid
            && self.credentials.uid != entry.uid
        {
            Err(DENIED)
        } else {
            Ok(())
        }
    }
    /// Kernel-assigned credentials for the current task session.
    pub fn identity(&self) -> (u32, u32, u16) {
        (
            self.credentials.uid,
            self.credentials.gid,
            self.credentials.umask,
        )
    }
    /// Directory cursors are scoped to this mount and namespace epoch.
    pub fn namespace_epoch(&self) -> u64 {
        *self.epoch
    }
    pub fn metadata(&mut self, path: &[u8]) -> Result<Metadata> {
        self.entry(path)
    }
    pub fn read(&mut self, path: &[u8], offset: u64, out: &mut [u8]) -> Result<usize> {
        let metadata = self.entry(path)?;
        if metadata.directory {
            return Err(b"not a regular file");
        }
        self.credentials.allow(&metadata, 4)?;
        self.fs.read(path, offset, out)
    }
    pub fn read_dir(
        &mut self,
        path: &[u8],
        skip: u64,
        visitor: impl FnMut(DirectoryEntry<'_>) -> bool,
    ) -> Result<u64> {
        let metadata = self.entry(path)?;
        self.search(&metadata)?;
        self.credentials.allow(&metadata, 4)?;
        self.fs.read_dir(path, skip, visitor)
    }
    pub fn write_at(&mut self, path: &[u8], offset: u64, data: &[u8], now: u32) -> Result<usize> {
        self.writable()?;
        let metadata = self.entry(path)?;
        if metadata.directory {
            return Err(b"not a regular file");
        }
        self.credentials.allow(&metadata, 2)?;
        self.fs.allocation_policy(self.credentials.uid == 0, |fs| {
            fs.write_at(path, offset, data, now)
        })
    }
    pub fn truncate(&mut self, path: &[u8], size: u64, now: u32) -> Result<()> {
        self.writable()?;
        let metadata = self.entry(path)?;
        if metadata.directory {
            return Err(b"not a regular file");
        }
        self.credentials.allow(&metadata, 2)?;
        self.fs.truncate(path, size, now)
    }
    pub fn create(&mut self, path: &[u8], directory: bool, mode: u16, now: u32) -> Result<()> {
        self.mutation_parent(path)?;
        if mode & !0o1777 != 0 || (!directory && mode & 0o1000 != 0) {
            return Err(b"unsupported creation mode");
        }
        self.fs.allocation_policy(self.credentials.uid == 0, |fs| {
            fs.create(
                path,
                directory,
                self.credentials.uid,
                self.credentials.gid,
                mode & !self.credentials.umask,
                now,
            )
        })?;
        *self.epoch += 1;
        Ok(())
    }
    /// Preflight a move to another parent without changing the namespace.
    pub fn check_relocate(&mut self, path: &[u8]) -> Result<()> {
        let parent = self.mutation_parent(path)?;
        let entry = self.fs.metadata(path)?;
        self.sticky(&parent, &entry)?;
        if entry.directory {
            self.credentials.allow(&entry, 2)?;
        }
        Ok(())
    }
    pub fn remove(&mut self, path: &[u8], now: u32) -> Result<()> {
        let parent = self.mutation_parent(path)?;
        let metadata = self.fs.metadata(path)?;
        self.sticky(&parent, &metadata)?;
        self.fs.remove(path, now)?;
        *self.epoch += 1;
        Ok(())
    }
    pub fn rename(&mut self, old: &[u8], new: &[u8], now: u32) -> Result<()> {
        // Validate both paths before looking anything up.
        Self::path(old, false)?;
        Self::path(new, false)?;
        let old_parent = self.mutation_parent(old)?;
        let new_parent = self.mutation_parent(new)?;
        let metadata = self.fs.metadata(old)?;
        self.sticky(&old_parent, &metadata)?;
        match self.fs.metadata(new) {
            Ok(target) => self.sticky(&new_parent, &target)?,
            Err(error) if error == MISSING => {}
            Err(error) => return Err(error),
        }
        if metadata.directory && Self::parent_path(old) != Self::parent_path(new) {
            self.credentials.allow(&metadata, 2)?;
        }
        self.fs
            .allocation_policy(self.credentials.uid == 0, |fs| fs.rename(old, new, now))?;
        *self.epoch += 1;
        Ok(())
    }
    /// Owner-only hard links prevent linking another user's sensitive inode.
    pub fn link(&mut self, old: &[u8], new: &[u8], now: u32) -> Result<()> {
        Self::path(new, false)?;
        let metadata = self.entry(old)?;
        self.credentials.allow(&metadata, 0)?;
        if metadata.directory || self.credentials.uid != 0 && self.credentials.uid != metadata.uid {
            return Err(DENIED);
        }
        self.mutation_parent(new)?;
        self.fs
            .allocation_policy(self.credentials.uid == 0, |fs| fs.link(old, new, now))?;
        *self.epoch += 1;
        Ok(())
    }
    pub fn chmod(&mut self, path: &[u8], mode: u16, now: u32) -> Result<()> {
        self.writable()?;
        let metadata = self.entry(path)?;
        self.credentials.allow(&metadata, 0)?;
        if self.credentials.uid != 0 && self.credentials.uid != metadata.uid {
            return Err(DENIED);
        }
        if mode & !0o1777 != 0 || (!metadata.directory && mode & 0o1000 != 0) {
            return Err(b"unsupported permission mode");
        }
        self.fs
            .set_metadata(path, metadata.uid, metadata.gid, mode, now)
    }
    pub fn chown(&mut self, path: &[u8], uid: u32, gid: u32, now: u32) -> Result<()> {
        self.writable()?;
        let metadata = self.entry(path)?;
        self.credentials.allow(&metadata, 0)?;
        if self.credentials.uid != 0
            && (self.credentials.uid != metadata.uid
                || uid != metadata.uid
                || !self.credentials.member(gid))
        {
            return Err(DENIED);
        }
        self.fs.set_metadata(path, uid, gid, metadata.mode, now)
    }
    pub fn trim_if_due(&mut self, now: u64) -> Result<TrimOutcome> {
        self.writable()?;
        if self.credentials.uid != 0 {
            return Err(DENIED);
        }
        // Maintenance can publish private names before a later error. Invalidate
        // cursors conservatively before entering that multi-transaction operation.
        *self.epoch = self
            .epoch
            .checked_add(1)
            .ok_or(b"namespace epoch exhausted" as &[u8])?;
        self.fs.trim_if_due(now)
    }
}
