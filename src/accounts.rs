//! Local account authority. Only successful authentication mints sessions.
//! Callers supply exclusive password workspace, secure entropy and monotonic time.
use crate::{
    access::{Credentials, Mount},
    ext4::write::Device,
    storage_setup,
};
use argon2::{Algorithm, Argon2, Block, Params, Version};
use subtle::ConstantTimeEq;
use zeroize::{Zeroize, Zeroizing};
type Result<T> = core::result::Result<T, &'static [u8]>;
const MISSING: &[u8] = b"ext4 path entry is missing";
pub const DENIED: &[u8] = b"account operation denied";
pub const INVALID_LOGIN: &[u8] = b"invalid login";
pub const THROTTLED: &[u8] = b"login temporarily throttled";
pub const WORK_BLOCKS: usize = 65536;
pub const MAX_USERS: usize = 32;
const HEADER: usize = 32;
const RECORD: usize = 128;
const MAX_DB: usize = HEADER + MAX_USERS * RECORD;
const ADMIN: u32 = 1;
const DISABLED: u32 = 2;
/// Implement with an operating-system CSPRNG; never substitute timestamps or a PRNG.
pub trait Entropy {
    fn fill(&mut self, bytes: &mut [u8]) -> Result<()>;
}
fn nonzero(bytes: &[u8]) -> bool {
    bytes.iter().any(|&byte| byte != 0)
}
fn fresh(entropy: &mut impl Entropy) -> Result<[u8; 16]> {
    let mut bytes = [0; 16];
    entropy.fill(&mut bytes)?;
    if !nonzero(&bytes) {
        return Err(b"account entropy unavailable");
    }
    Ok(bytes)
}
pub(crate) fn name_valid(name: &[u8]) -> bool {
    (1..=32).contains(&name.len())
        && name[0].is_ascii_lowercase()
        && name
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-".contains(b))
        && !matches!(name, b"root" | b"system" | b"nobody")
}
pub(crate) fn password_valid(password: &[u8]) -> bool {
    (15..=128).contains(&password.len())
        && !password.contains(&0)
        && core::str::from_utf8(password).is_ok_and(|text| text.chars().count() >= 15)
}
/// The RFC 9106 low-memory profile: Argon2id v1.3, 64 MiB, 3 passes, 4 lanes.
/// The large workspace is caller-owned, never placed on the kernel stack.
pub fn password_hash(
    password: &[u8],
    salt: &[u8; 16],
    workspace: &mut [Block],
) -> Result<[u8; 32]> {
    if workspace.len() != WORK_BLOCKS || password.len() > 128 {
        return Err(b"invalid password workspace or input");
    }
    let params = Params::new(WORK_BLOCKS as u32, 3, 4, Some(32))
        .map_err(|_| &b"invalid password profile"[..])?;
    let mut result = [0; 32];
    let status = Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into_with_memory(password, salt, &mut result, &mut *workspace);
    for block in workspace {
        block.zeroize();
    }
    if status.is_err() {
        result.zeroize();
        return Err(b"password hashing failed");
    }
    Ok(result)
}
#[derive(Clone, Copy)]
struct User {
    uid: u32,
    flags: u32,
    name: [u8; 32],
    length: u8,
    generation: u64,
    salt: [u8; 16],
    hash: [u8; 32],
}
impl User {
    const EMPTY: Self = Self {
        uid: 0,
        flags: 0,
        name: [0; 32],
        length: 0,
        generation: 0,
        salt: [0; 16],
        hash: [0; 32],
    };
    fn name(&self) -> &[u8] {
        &self.name[..self.length as usize]
    }
    fn enabled_admin(&self) -> bool {
        self.flags & (ADMIN | DISABLED) == ADMIN
    }
}
#[derive(Clone)]
struct Database {
    users: [User; MAX_USERS],
    count: usize,
    next: u32,
    revision: u64,
}
impl Database {
    fn empty() -> Self {
        Self {
            users: [User::EMPTY; MAX_USERS],
            count: 0,
            next: 1000,
            revision: 0,
        }
    }
    fn index(&self, name: &[u8]) -> Option<usize> {
        self.users[..self.count]
            .iter()
            .position(|u| u.name() == name)
    }
    fn decode(bytes: &[u8]) -> Result<Self> {
        if bytes.len() < HEADER || &bytes[..8] != b"SVACCT01" || bytes[24..32] != [0; 8] {
            return Err(b"invalid account database header");
        }
        let mut db = Self::empty();
        db.count = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
        db.next = u32::from_le_bytes(bytes[12..16].try_into().unwrap());
        db.revision = u64::from_le_bytes(bytes[16..24].try_into().unwrap());
        if !(1..=MAX_USERS).contains(&db.count)
            || bytes.len() != HEADER + db.count * RECORD
            || db.next <= 1000
            || db.next == u32::MAX
            || db.revision == 0
        {
            return Err(b"invalid account database bounds");
        }
        for i in 0..db.count {
            let p = &bytes[HEADER + i * RECORD..HEADER + (i + 1) * RECORD];
            let uid = u32::from_le_bytes(p[..4].try_into().unwrap());
            let flags = u32::from_le_bytes(p[8..12].try_into().unwrap());
            let n = p[12] as usize;
            if uid < 1000
                || uid >= db.next
                || p[4..8] != p[..4]
                || flags & !(ADMIN | DISABLED) != 0
                || n > 32
                || p[13..16] != [0; 3]
                || p[16 + n..48].iter().any(|&v| v != 0)
                || p[104..].iter().any(|&v| v != 0)
                || !name_valid(&p[16..16 + n])
            {
                return Err(b"invalid account database identity");
            }
            let u = User {
                uid,
                flags,
                length: n as u8,
                name: p[16..48].try_into().unwrap(),
                generation: u64::from_le_bytes(p[48..56].try_into().unwrap()),
                salt: p[56..72].try_into().unwrap(),
                hash: p[72..104].try_into().unwrap(),
            };
            if u.generation == 0
                || u.generation > db.revision
                || !nonzero(&u.salt)
                || !nonzero(&u.hash)
                || db.users[..i]
                    .iter()
                    .any(|x| x.uid == uid || x.name() == u.name() || x.salt == u.salt)
            {
                return Err(b"duplicate or invalid account record");
            }
            db.users[i] = u;
        }
        if !db.users[..db.count].iter().any(User::enabled_admin) {
            return Err(b"account database has no enabled administrator");
        }
        Ok(db)
    }
    fn encode(&self, out: &mut [u8; MAX_DB]) -> usize {
        out.fill(0);
        out[..8].copy_from_slice(b"SVACCT01");
        out[8..12].copy_from_slice(&(self.count as u32).to_le_bytes());
        out[12..16].copy_from_slice(&self.next.to_le_bytes());
        out[16..24].copy_from_slice(&self.revision.to_le_bytes());
        for (i, u) in self.users[..self.count].iter().enumerate() {
            let p = &mut out[HEADER + i * RECORD..HEADER + (i + 1) * RECORD];
            p[..4].copy_from_slice(&u.uid.to_le_bytes());
            p[4..8].copy_from_slice(&u.uid.to_le_bytes());
            p[8..12].copy_from_slice(&u.flags.to_le_bytes());
            p[12] = u.length;
            p[16..48].copy_from_slice(&u.name);
            p[48..56].copy_from_slice(&u.generation.to_le_bytes());
            p[56..72].copy_from_slice(&u.salt);
            p[72..104].copy_from_slice(&u.hash);
        }
        HEADER + self.count * RECORD
    }
}
/// Opaque, instance-scoped capability. It is never serialized onto disk.
pub struct Session {
    proof: [u8; 16],
    serial: u64,
}
#[derive(Clone, Copy)]
struct Lease {
    serial: u64,
    uid: u32,
    generation: u64,
}
const EMPTY_LEASE: Lease = Lease {
    serial: 0,
    uid: 0,
    generation: 0,
};
#[derive(Clone, Copy)]
pub struct Profile {
    pub uid: u32,
    pub gid: u32,
    pub administrator: bool,
    pub enabled: bool,
    pub name: [u8; 32],
    pub name_len: usize,
}
/// Explicit public sign-in label. Contains no role, UID, salt or password data.
#[derive(Clone, Copy)]
pub struct LoginName {
    pub name: [u8; 32],
    pub length: usize,
}
impl LoginName {
    pub const EMPTY: Self = Self {
        name: [0; 32],
        length: 0,
    };
}
/// Own one service per mount. An exclusive borrow serializes semantic updates.
pub struct Service<'a, 's, 'd, D: Device> {
    mount: &'a mut Mount<'s, 'd, D>,
    db: Database,
    session_key: Zeroizing<[u8; 16]>,
    sessions: [Lease; 16],
    serial: u64,
    failures: u32,
    deadline: u64,
    last_clock: u64,
    poisoned: bool,
}
impl<'a, 's, 'd, D: Device> Service<'a, 's, 'd, D> {
    pub fn open(mount: &'a mut Mount<'s, 'd, D>, entropy: &mut impl Entropy) -> Result<Self> {
        storage_setup::verify(mount)?;
        let mut bytes = Zeroizing::new([0; MAX_DB]);
        let db = match storage_setup::read_private(mount, b"users.db", &mut bytes[..]) {
            Ok(n) => Database::decode(&bytes[..n])?,
            Err(e) if e == MISSING => Database::empty(),
            Err(e) => return Err(e),
        };
        Ok(Self {
            mount,
            db,
            session_key: Zeroizing::new(fresh(entropy)?),
            sessions: [EMPTY_LEASE; 16],
            serial: 0,
            failures: 0,
            deadline: 0,
            last_clock: 0,
            poisoned: false,
        })
    }
    fn healthy(&self) -> Result<()> {
        if self.poisoned {
            Err(b"account service requires recovery and reopen")
        } else {
            Ok(())
        }
    }
    pub fn needs_setup(&self) -> Result<bool> {
        self.healthy()?;
        Ok(self.db.count == 0)
    }
    fn publish(&mut self, mut db: Database, now: u32) -> Result<()> {
        db.revision = db
            .revision
            .checked_add(1)
            .ok_or(&b"account revision exhausted"[..])?;
        let mut bytes = Zeroizing::new([0; MAX_DB]);
        let n = db.encode(&mut bytes);
        Database::decode(&bytes[..n])?;
        if let Err(e) = storage_setup::replace_private(self.mount, b"users.db", &bytes[..n], now) {
            self.poisoned = true;
            return Err(e);
        }
        self.db = db;
        for lease in &mut self.sessions {
            if !self.db.users[..self.db.count].iter().any(|u| {
                u.uid == lease.uid && u.generation == lease.generation && u.flags & DISABLED == 0
            }) {
                *lease = EMPTY_LEASE;
            }
        }
        Ok(())
    }
    fn new_user(
        &self,
        name: &[u8],
        password: &[u8],
        administrator: bool,
        entropy: &mut impl Entropy,
        workspace: &mut [Block],
    ) -> Result<User> {
        self.healthy()?;
        if !name_valid(name)
            || !password_valid(password)
            || self.db.count == MAX_USERS
            || self.db.index(name).is_some()
            || self.db.next >= u32::MAX - 1
        {
            return Err(b"invalid, duplicate or full account request");
        }
        let salt = fresh(entropy)?;
        if self.db.users[..self.db.count]
            .iter()
            .any(|u| u.salt == salt)
        {
            return Err(b"reused account salt");
        }
        let mut input = Zeroizing::new([0; 128]);
        input[..password.len()].copy_from_slice(password);
        let hash = password_hash(&input[..password.len()], &salt, workspace)?;
        let mut u = User {
            uid: self.db.next,
            flags: if administrator { ADMIN } else { 0 },
            name: [0; 32],
            length: name.len() as u8,
            generation: 1,
            salt,
            hash,
        };
        u.name[..name.len()].copy_from_slice(name);
        Ok(u)
    }
    fn add(&mut self, user: User, now: u32) -> Result<u32> {
        if let Err(e) = storage_setup::prepare_home(self.mount, user.uid, user.uid, now) {
            self.poisoned = true;
            return Err(e);
        }
        let mut db = self.db.clone();
        db.users[db.count] = user;
        db.count += 1;
        db.next += 1;
        self.publish(db, now)?;
        Ok(user.uid)
    }
    pub fn setup(
        &mut self,
        name: &[u8],
        password: &[u8],
        entropy: &mut impl Entropy,
        workspace: &mut [Block],
        now: u32,
    ) -> Result<u32> {
        if !self.needs_setup()? {
            return Err(b"first-user setup already completed");
        }
        let u = self.new_user(name, password, true, entropy, workspace)?;
        self.add(u, now)
    }
    fn session_proof(&self, serial: u64) -> [u8; 16] {
        session_proof(&self.session_key[..], serial)
    }
    fn identity(&self, session: &Session) -> Result<usize> {
        self.healthy()?;
        if !bool::from(self.session_proof(session.serial).ct_eq(&session.proof)) {
            return Err(DENIED);
        }
        let lease = self
            .sessions
            .iter()
            .find(|l| l.serial != 0 && l.serial == session.serial)
            .ok_or(DENIED)?;
        self.db.users[..self.db.count]
            .iter()
            .position(|u| {
                u.uid == lease.uid && u.generation == lease.generation && u.flags & DISABLED == 0
            })
            .ok_or(DENIED)
    }
    fn admin(&self, session: &Session) -> Result<usize> {
        let i = self.identity(session)?;
        if self.db.users[i].flags & ADMIN == 0 {
            Err(DENIED)
        } else {
            Ok(i)
        }
    }
    fn clock(&mut self, now: u64) -> Result<()> {
        self.healthy()?;
        if now < self.last_clock {
            return Err(THROTTLED);
        }
        self.last_clock = now;
        if now < self.deadline {
            return Err(THROTTLED);
        }
        Ok(())
    }
    fn failed(&mut self, now: u64) {
        self.failures = self.failures.saturating_add(1);
        if self.failures >= 5 {
            let delay = 30_u64
                .saturating_mul(1_u64 << self.failures.saturating_sub(5).min(5))
                .min(900);
            self.deadline = now.saturating_add(delay);
        }
    }
    pub fn login(
        &mut self,
        name: &[u8],
        password: &[u8],
        workspace: &mut [Block],
        monotonic_seconds: u64,
    ) -> Result<Session> {
        self.authenticate(name, None, password, workspace, monotonic_seconds)
    }
    /// Password authentication bound to the original locked identity, without minting a different UID.
    pub fn unlock(
        &mut self,
        name: &[u8],
        uid: u32,
        password: &[u8],
        workspace: &mut [Block],
        monotonic_seconds: u64,
    ) -> Result<Session> {
        self.authenticate(name, Some(uid), password, workspace, monotonic_seconds)
    }
    fn authenticate(
        &mut self,
        name: &[u8],
        expected_uid: Option<u32>,
        password: &[u8],
        workspace: &mut [Block],
        monotonic_seconds: u64,
    ) -> Result<Session> {
        self.clock(monotonic_seconds)?;
        if password.len() > 128 {
            self.failed(monotonic_seconds);
            return Err(INVALID_LOGIN);
        }
        let index = self.db.index(name);
        let user = index.map(|i| self.db.users[i]).unwrap_or(User {
            salt: [0x5b; 16],
            ..User::EMPTY
        });
        let mut input = Zeroizing::new([0; 128]);
        input[..password.len()].copy_from_slice(password);
        let mut hash = password_hash(&input[..password.len()], &user.salt, workspace)?;
        let matches = bool::from(hash.ct_eq(&user.hash));
        hash.zeroize();
        if !matches
            || index.is_none()
            || user.flags & DISABLED != 0
            || expected_uid.is_some_and(|uid| uid != user.uid)
        {
            self.failed(monotonic_seconds);
            return Err(INVALID_LOGIN);
        }
        let slot = self
            .sessions
            .iter_mut()
            .find(|s| s.serial == 0)
            .ok_or(&b"account session limit reached"[..])?;
        self.serial = self
            .serial
            .checked_add(1)
            .ok_or(&b"account session serial exhausted"[..])?;
        *slot = Lease {
            serial: self.serial,
            uid: user.uid,
            generation: user.generation,
        };
        self.failures = 0;
        self.deadline = 0;
        Ok(Session {
            proof: self.session_proof(self.serial),
            serial: self.serial,
        })
    }
    pub fn logout(&mut self, session: Session) -> Result<()> {
        self.lock(&session)
    }
    /// Revoke this capability immediately. The borrowed token remains unusable.
    pub fn lock(&mut self, session: &Session) -> Result<()> {
        self.identity(session)?;
        for l in &mut self.sessions {
            if l.serial == session.serial {
                *l = EMPTY_LEASE;
            }
        }
        Ok(())
    }
    pub fn credentials(&self, session: &Session) -> Result<Credentials> {
        let u = self.db.users[self.identity(session)?];
        Credentials::new(u.uid, u.uid, &[], 0o077)
    }
    #[cfg(feature = "registry-editor-preview")]
    pub(crate) fn open_registry(&mut self,session:&Session)->Result<(u32,crate::win32_registry::Hive)> {
        let uid=self.profile(session)?.uid;
        let hive=crate::win32_registry_storage::open_account(self.mount,uid)?;
        Ok((uid,hive))
    }
    #[cfg(feature = "registry-editor-preview")]
    pub(crate) fn save_registry(&mut self,session:&Session,bytes:&[u8],now:u32)->Result<()> {
        let uid=self.profile(session)?.uid;
        crate::win32_registry_storage::publish_account(self.mount,uid,bytes,now)?;
        self.mount.sync_registry()
    }
    #[cfg(feature = "win32-desktop-self-test")]
    pub(crate) fn gui_status(&mut self,session:&Session)->Result<bool>{
        let creds=self.credentials(session)?;
        crate::desktop_package::status(self.mount,&creds)
    }
    #[cfg(feature = "win32-desktop-self-test")]
    pub(crate) fn gui_install(&mut self,session:&Session,now:u32)->Result<()>{
        self.admin(session)?;
        crate::desktop_package::install(self.mount,now)
    }
    #[cfg(feature = "win32-desktop-self-test")]
    pub(crate) fn gui_load(&mut self,session:&Session,out:&mut [u8;crate::desktop_package::MAX])->Result<usize>{
        let creds=self.credentials(session)?;
        crate::desktop_package::load(self.mount,&creds,out)
    }
    /// Trusted graphical services borrow only the live user's permission gate.
    pub fn with_access<T>(
        &mut self,
        session: &Session,
        operation: impl FnOnce(&mut crate::access::Access<'_, 'd, '_, D>) -> Result<T>,
    ) -> Result<T> {
        let credentials = self.credentials(session)?;
        let result = operation(&mut self.mount.access(&credentials));
        if result.is_err() {
            self.poisoned = true;
        }
        result
    }
    /// Lend the mount to the trusted scheduler while retaining the authority and
    /// its sessions. Every task credential is freshly derived from a live token.
    pub fn with_tasks<T>(
        &mut self,
        tasks: &[(u64, &Session)],
        operation: impl FnOnce(&mut Mount<'s, 'd, D>, &[(u64, Credentials)]) -> Result<T>,
    ) -> Result<T> {
        self.healthy()?;
        if tasks.is_empty()
            || tasks.len() > 32
            || tasks
                .iter()
                .enumerate()
                .any(|(i, (id, _))| *id == 0 || tasks[..i].iter().any(|(other, _)| other == id))
        {
            return Err(b"invalid authenticated task registry");
        }
        let mut identities: [(u64, Credentials); 32] =
            core::array::from_fn(|_| (0, Credentials::new(1000, 1000, &[], 0o077).unwrap()));
        for (out, (id, session)) in identities.iter_mut().zip(tasks) {
            *out = (*id, self.credentials(session)?);
        }
        let result = operation(self.mount, &identities[..tasks.len()]);
        if result.is_err() {
            self.poisoned = true;
        }
        result
    }
    pub fn profile(&self, session: &Session) -> Result<Profile> {
        let u = self.db.users[self.identity(session)?];
        Ok(profile(u))
    }
    /// Public local sign-in labels only; privileged profile listing still requires admin.
    pub fn login_names(&self, out: &mut [LoginName]) -> Result<usize> {
        self.healthy()?;
        let count = self.db.users[..self.db.count]
            .iter()
            .filter(|u| u.flags & DISABLED == 0)
            .count();
        if out.len() < count {
            return Err(b"sign-in label output too small");
        }
        for label in out.iter_mut() {
            *label = LoginName::EMPTY;
        }
        for (label, user) in out.iter_mut().zip(
            self.db.users[..self.db.count]
                .iter()
                .filter(|u| u.flags & DISABLED == 0),
        ) {
            label.name[..user.length as usize].copy_from_slice(user.name());
            label.length = user.length as usize;
        }
        Ok(count)
    }
    pub fn list(&self, session: &Session, out: &mut [Profile]) -> Result<usize> {
        self.admin(session)?;
        if out.len() < self.db.count {
            return Err(b"account list output too small");
        }
        for (o, u) in out.iter_mut().zip(self.db.users[..self.db.count].iter()) {
            *o = profile(*u);
        }
        Ok(self.db.count)
    }
    pub fn create(
        &mut self,
        session: &Session,
        name: &[u8],
        password: &[u8],
        administrator: bool,
        entropy: &mut impl Entropy,
        workspace: &mut [Block],
        now: u32,
    ) -> Result<u32> {
        self.admin(session)?;
        let u = self.new_user(name, password, administrator, entropy, workspace)?;
        self.add(u, now)
    }
    /// Administrative reset; revokes all sessions for this identity on commit.
    pub fn reset_password(
        &mut self,
        session: &Session,
        name: &[u8],
        password: &[u8],
        entropy: &mut impl Entropy,
        workspace: &mut [Block],
        now: u32,
    ) -> Result<()> {
        self.admin(session)?;
        self.replace_password(name, password, entropy, workspace, now)
    }
    pub fn change_password(
        &mut self,
        session: &Session,
        old: &[u8],
        new: &[u8],
        entropy: &mut impl Entropy,
        workspace: &mut [Block],
        monotonic_seconds: u64,
        now: u32,
    ) -> Result<()> {
        let index = self.identity(session)?;
        self.clock(monotonic_seconds)?;
        let user = self.db.users[index];
        let mut hash = password_hash(old, &user.salt, workspace)?;
        let correct = bool::from(hash.ct_eq(&user.hash));
        hash.zeroize();
        if !correct {
            self.failed(monotonic_seconds);
            return Err(INVALID_LOGIN);
        }
        let mut name = [0; 32];
        name[..user.length as usize].copy_from_slice(user.name());
        self.replace_password(&name[..user.length as usize], new, entropy, workspace, now)
    }
    fn replace_password(
        &mut self,
        name: &[u8],
        password: &[u8],
        entropy: &mut impl Entropy,
        workspace: &mut [Block],
        now: u32,
    ) -> Result<()> {
        if !password_valid(password) {
            return Err(b"invalid new password");
        }
        let index = self.db.index(name).ok_or(DENIED)?;
        let salt = fresh(entropy)?;
        if self.db.users[..self.db.count]
            .iter()
            .any(|u| u.salt == salt)
        {
            return Err(b"reused account salt");
        }
        let mut input = Zeroizing::new([0; 128]);
        input[..password.len()].copy_from_slice(password);
        let hash = password_hash(&input[..password.len()], &salt, workspace)?;
        let mut db = self.db.clone();
        let u = &mut db.users[index];
        u.salt = salt;
        u.hash = hash;
        u.generation = u
            .generation
            .checked_add(1)
            .ok_or(&b"account generation exhausted"[..])?;
        self.publish(db, now)
    }
    /// Deletion retains the home; numeric IDs are never reused.
    pub fn remove(&mut self, session: &Session, name: &[u8], now: u32) -> Result<()> {
        self.admin(session)?;
        let i = self.db.index(name).ok_or(DENIED)?;
        let mut db = self.db.clone();
        db.users.copy_within(i + 1..db.count, i);
        db.count -= 1;
        db.users[db.count] = User::EMPTY;
        self.publish(db, now)
    }
    pub fn set_access(
        &mut self,
        session: &Session,
        name: &[u8],
        enabled: bool,
        administrator: bool,
        now: u32,
    ) -> Result<()> {
        self.admin(session)?;
        let i = self.db.index(name).ok_or(DENIED)?;
        let mut db = self.db.clone();
        let u = &mut db.users[i];
        u.flags = if enabled { 0 } else { DISABLED } | if administrator { ADMIN } else { 0 };
        u.generation = u
            .generation
            .checked_add(1)
            .ok_or(&b"account generation exhausted"[..])?;
        self.publish(db, now)
    }
}
fn session_proof(key: &[u8], serial: u64) -> [u8; 16] {
    use blake2::{
        Blake2sMac256,
        digest::{KeyInit, Mac},
    };
    let mut mac = Blake2sMac256::new_from_slice(key).unwrap();
    mac.update(b"SYSVOID SESSION V1");
    mac.update(&serial.to_le_bytes());
    let tag = mac.finalize().into_bytes();
    tag[..16].try_into().unwrap()
}
fn profile(u: User) -> Profile {
    Profile {
        uid: u.uid,
        gid: u.uid,
        administrator: u.flags & ADMIN != 0,
        enabled: u.flags & DISABLED == 0,
        name: u.name,
        name_len: u.length as usize,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Database {
        let mut db = Database::empty();
        let mut user = User {
            uid: 1000,
            flags: ADMIN,
            length: 2,
            generation: 1,
            salt: [1; 16],
            hash: [2; 32],
            ..User::EMPTY
        };
        user.name[..2].copy_from_slice(b"pj");
        db.users[0] = user;
        db.count = 1;
        db.next = 1001;
        db.revision = 1;
        db
    }
    #[test]
    fn strict_format_and_bounds() {
        let db = fixture();
        let mut bytes = [0; MAX_DB];
        let n = db.encode(&mut bytes);
        assert_eq!(n, 160);
        assert!(Database::decode(&bytes[..n]).is_ok());
        for length in 0..n {
            assert!(Database::decode(&bytes[..length]).is_err());
        }
        for index in (24..32).chain(45..48).chain(50..80).chain(136..160) {
            let mut damaged = bytes;
            damaged[index] = 1;
            assert!(
                Database::decode(&damaged[..n]).is_err(),
                "padding byte {index}"
            );
        }
        let mut bad = db.clone();
        bad.users[0].flags = ADMIN | DISABLED;
        let n = bad.encode(&mut bytes);
        assert!(Database::decode(&bytes[..n]).is_err());
        bad = db.clone();
        bad.users[0].generation = 2;
        let n = bad.encode(&mut bytes);
        assert!(Database::decode(&bytes[..n]).is_err());
        bad = db.clone();
        bad.users[1] = bad.users[0];
        bad.count = 2;
        let n = bad.encode(&mut bytes);
        assert!(Database::decode(&bytes[..n]).is_err());
        bad = db;
        bad.users[0].flags = 4;
        let n = bad.encode(&mut bytes);
        assert!(Database::decode(&bytes[..n]).is_err());
    }
    #[test]
    fn username_and_password_policy() {
        for name in [
            b"" as &[u8],
            b"root",
            b"system",
            b"nobody",
            b"PJ",
            b"a/b",
            b"../pj",
            b"a\0b",
            b"1user",
        ] {
            assert!(!name_valid(name));
        }
        assert!(name_valid(b"pj-2_local"));
        assert!(!name_valid(&[b'a'; 33]));
        assert!(!password_valid(b"fourteen chars"));
        assert!(!password_valid("猫猫猫猫猫".as_bytes()));
        assert!(password_valid("猫猫猫猫猫猫猫猫猫猫猫猫猫猫猫".as_bytes()));
        assert!(!password_valid(&[b'a'; 129]));
        assert!(!password_valid(&[255; 20]));
        assert!(!password_valid(b"long\0secret phrase"));
    }
    #[test]
    fn session_proofs_bind_serial_and_instance_key() {
        let expected = [
            188, 220, 208, 26, 132, 154, 4, 251, 28, 156, 83, 22, 92, 5, 139, 197,
        ];
        assert_eq!(session_proof(&[0x5a; 16], 1), expected);
        assert_ne!(session_proof(&[0x5a; 16], 2), expected);
        assert_ne!(session_proof(&[0x5b; 16], 1), expected);
    }
    #[test]
    fn entropy_fails_closed() {
        struct Empty;
        impl Entropy for Empty {
            fn fill(&mut self, _: &mut [u8]) -> Result<()> {
                Ok(())
            }
        }
        assert!(fresh(&mut Empty).is_err());
        struct Failed;
        impl Entropy for Failed {
            fn fill(&mut self, _: &mut [u8]) -> Result<()> {
                Err(b"unavailable")
            }
        }
        assert!(fresh(&mut Failed).is_err());
    }
    #[test]
    fn argon2_matches_independent_reference_and_clears_workspace() {
        let mut workspace = std::vec![Block::default();WORK_BLOCKS];
        let output = password_hash(
            b"sysvoid known answer password",
            b"0123456789abcdef",
            &mut workspace,
        )
        .unwrap();
        assert_eq!(
            output,
            [
                0x4c, 0x4d, 0xcc, 0xf5, 0x14, 0x65, 0xb1, 0xf5, 0xa6, 0x2b, 0x6b, 0x52, 0x4a, 0x9b,
                0xec, 0x9d, 0xda, 0x1b, 0x88, 0x86, 0x9a, 0x50, 0x91, 0x8e, 0x8b, 0x86, 0xbc, 0xa4,
                0x18, 0x36, 0xfa, 0x6b
            ]
        );
        let bytes = unsafe {
            core::slice::from_raw_parts(
                workspace.as_ptr().cast::<u8>(),
                workspace.len() * size_of::<Block>(),
            )
        };
        assert!(bytes.iter().all(|&byte| byte == 0));
        assert!(password_hash(b"input", b"0123456789abcdef", &mut workspace[..1]).is_err());
    }
}
