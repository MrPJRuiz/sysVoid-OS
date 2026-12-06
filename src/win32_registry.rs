//! Bounded, allocation-free per-user registry core. No guest pointer or disk access.
//! The caller must provide the scheduler-authenticated principal, never a guest UID.
pub const HKCU: u64 = 0xffff_ffff_8000_0001;
pub const QUERY: u32 = 1;
pub const SET: u32 = 2;
pub const CREATE: u32 = 4;
pub const ENUM: u32 = 8;
const ALL: u32 = QUERY | SET | CREATE | ENUM;
pub const REG_SZ: u32 = 1;
pub const REG_BINARY: u32 = 3;
pub const REG_DWORD: u32 = 4;
const KEYS: usize = 16;
const VALUES: usize = 32;
const HANDLES: usize = 16;
const NAME: usize = 96;
const DATA: usize = 256;
const TAG: u64 = 0x5356_0000_0000_0000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Denied, Invalid, Missing, InvalidHandle, Limit, NoMoreItems, KeyHasChildren, Busy,
    MoreData { kind: u32, required: usize },
}
impl Error {
    pub fn win32(self) -> u32 {
        match self {
            Self::Denied => 5, Self::Invalid => 87, Self::Missing => 2,
            Self::InvalidHandle => 6, Self::Limit => 8, Self::NoMoreItems => 259, Self::KeyHasChildren => 1020, Self::Busy => 170, Self::MoreData { .. } => 234,
        }
    }
}
type Result<T> = core::result::Result<T, Error>;

/// Trusted scheduler metadata, not a user-mode ABI structure.
#[derive(Clone, Copy)]
pub struct Principal { pub uid: u32, pub task: u64 }

#[derive(Clone, Copy, PartialEq, Eq)]
struct Name { bytes: [u8; NAME], len: usize }
impl Name {
    const EMPTY: Self = Self { bytes: [0; NAME], len: 0 };
    fn text(&self) -> &[u8] { &self.bytes[..self.len] }

    fn component(&mut self, component: &[u16]) -> Result<()> {
        if component.is_empty() || matches!(component, [46] | [46,46])
            || component.first() == Some(&32) || component.last() == Some(&32) {
            return Err(Error::Invalid);
        }
        for &unit in component {
            let b = u8::try_from(unit).map_err(|_| Error::Invalid)?;
            if !(b.is_ascii_alphanumeric() || b"_.- ".contains(&b)) {
                return Err(Error::Invalid);
            }
            self.push(b.to_ascii_lowercase())?;
        }
        Ok(())
    }
    fn push(&mut self, byte: u8) -> Result<()> {
        if self.len == NAME { return Err(Error::Limit); }
        self.bytes[self.len] = byte;
        self.len += 1;
        Ok(())
    }
    fn path(mut self, suffix: &[u16]) -> Result<Self> {
        if suffix.is_empty() { return Ok(self); }
        for part in suffix.split(|&c| c == 92) {
            if self.len != 0 { self.push(92)?; }
            self.component(part)?;
        }
        Ok(self)
    }
    fn value(name: &[u16]) -> Result<Self> {
        let mut result = Self::EMPTY;
        if !name.is_empty() { result.component(name)?; }
        Ok(result)
    }
    fn parent(&self) -> &[u8] {
        let s = self.text();
        s.iter().rposition(|&b| b == 92).map_or(&[], |i| &s[..i])
    }
}

#[derive(Clone, Copy)]
struct Key { name: Name }
#[derive(Clone, Copy)]
struct Value { key: usize, name: Name, kind: u32, bytes: [u8; DATA], len: usize }
#[derive(Clone, Copy)]
struct Handle { task: u64, key: usize, rights: u32 }
#[derive(Clone, Copy)]
struct Slot { generation: u32, open: Option<Handle> }

pub struct Hive {
    owner: u32,
    keys: [Option<Key>; KEYS],
    values: [Option<Value>; VALUES],
    handles: [Slot; HANDLES],
}
impl Hive {
    /// Creates an empty HKCU hive belonging to one non-root local user.
    pub fn new(uid: u32) -> Result<Self> {
        if uid == 0 { return Err(Error::Invalid); }
        let mut keys = [None; KEYS];
        keys[0] = Some(Key { name: Name::EMPTY });
        let mut software = Name::EMPTY;
        software.component(&[83,111,102,116,119,97,114,101])?;
        keys[1] = Some(Key { name: software });
        Ok(Self { owner: uid, keys, values: [None; VALUES],
            handles: [Slot { generation: 0, open: None }; HANDLES] })
    }
    fn authenticate(&self, p: Principal) -> Result<()> {
        if p.uid != self.owner || p.task == 0 { return Err(Error::Denied); }
        Ok(())
    }
    fn token(slot: usize, generation: u32) -> u64 {
        TAG | (u64::from(generation) << 8) | (slot as u64 + 1)
    }
    fn resolve(&self, p: Principal, token: u64) -> Result<Handle> {
        self.authenticate(p)?;
        if token == HKCU || token == 0x8000_0001 {
            return Ok(Handle { task: p.task, key: 0, rights: ALL });
        }
        let index = ((token & 255) as usize).checked_sub(1).ok_or(Error::InvalidHandle)?;
        let slot = self.handles.get(index).ok_or(Error::InvalidHandle)?;
        let h = slot.open.ok_or(Error::InvalidHandle)?;
        if token != Self::token(index, slot.generation) || h.task != p.task {
            return Err(Error::InvalidHandle);
        }
        Ok(h)
    }
    fn find_key(&self, name: &[u8]) -> Option<usize> {
        self.keys.iter().position(|k| k.is_some_and(|k| k.name.text() == name))
    }

    /// Open an existing key, or create one missing leaf. A missing ancestor is
    /// refused; the complete path, rights and handle capacity are preflighted.
    /// Returns (opaque handle, newly_created).
    pub fn open(&mut self, p: Principal, parent: u64, suffix: &[u16],
        rights: u32, create: bool) -> Result<(u64, bool)> {
        let base = self.resolve(p, parent)?;
        if rights == 0 || rights & !ALL != 0 { return Err(Error::Invalid); }
        if rights & !base.rights != 0 || (create && base.rights & CREATE == 0) {
            return Err(Error::Denied);
        }
        let name = self.keys[base.key].ok_or(Error::InvalidHandle)?.name.path(suffix)?;
        let handle_slot = self.handles.iter().position(|s| s.open.is_none()
            && s.generation != u32::MAX).ok_or(Error::Limit)?;
        let (key, made) = match self.find_key(name.text()) {
            Some(i) => (i, false),
            None if create => {
                if self.find_key(name.parent()).is_none() { return Err(Error::Missing); }
                let i = self.keys.iter().position(Option::is_none).ok_or(Error::Limit)?;
                (i, true)
            }
            None => return Err(Error::Missing),
        };
        if made { self.keys[key] = Some(Key { name }); }
        let slot = &mut self.handles[handle_slot];
        slot.generation += 1;
        slot.open = Some(Handle { task: p.task, key, rights });
        Ok((Self::token(handle_slot, slot.generation), made))
    }

    /// A value update is all-or-nothing, including malformed or oversized input.
    pub fn set(&mut self, p: Principal, handle: u64, name: &[u16], kind: u32,
        data: &[u8]) -> Result<()> {
        let h = self.resolve(p, handle)?;
        if h.rights & SET == 0 { return Err(Error::Denied); }
        let name = Name::value(name)?;
        if data.len() > DATA { return Err(Error::Limit); }
        match kind {
            REG_DWORD if data.len() == 4 => {},
            REG_BINARY => {},
            REG_SZ if data.len() >= 2 && data.len() % 2 == 0 => {
                let units = data.chunks_exact(2).map(|v| u16::from_le_bytes([v[0],v[1]]));
                if units.clone().last() != Some(0)
                    || units.clone().take(data.len()/2-1).any(|u| u == 0)
                    || core::char::decode_utf16(units.take(data.len()/2-1)).any(|r| r.is_err()) {
                    return Err(Error::Invalid);
                }
            }
            _ => return Err(Error::Invalid),
        }
        let index = self.values.iter().position(|v| v.is_some_and(|v|
            v.key == h.key && v.name == name)).or_else(|| self.values.iter().position(Option::is_none))
            .ok_or(Error::Limit)?;
        let mut bytes = [0; DATA];
        bytes[..data.len()].copy_from_slice(data);
        self.values[index] = Some(Value { key: h.key, name, kind, bytes, len: data.len() });
        Ok(())
    }

    /// Size-only queries are supported. Too-small output is untouched.
    pub fn query(&self, p: Principal, handle: u64, name: &[u16],
        out: Option<&mut [u8]>) -> Result<(u32,usize)> {
        let h = self.resolve(p, handle)?;
        if h.rights & QUERY == 0 { return Err(Error::Denied); }
        let name = Name::value(name)?;
        let v = self.values.iter().flatten().find(|v| v.key == h.key && v.name == name)
            .ok_or(Error::Missing)?;
        if let Some(out) = out {
            if out.len() < v.len { return Err(Error::MoreData { kind: v.kind, required: v.len }); }
            out[..v.len].copy_from_slice(&v.bytes[..v.len]);
        }
        Ok((v.kind,v.len))
    }

    /// Enumerate immediate children only, using canonical component names.
    pub fn enum_key(&self,p:Principal,handle:u64,index:usize)->Result<&[u8]> {
        let h=self.resolve(p,handle)?;
        if h.rights & ENUM == 0 {return Err(Error::Denied);}
        let parent=self.keys[h.key].ok_or(Error::InvalidHandle)?.name;
        let child=self.keys.iter().flatten()
            .filter(|k| k.name.len!=0 && k.name.parent()==parent.text())
            .nth(index).ok_or(Error::NoMoreItems)?;
        let start=if parent.len==0 {0}else{parent.len+1};
        Ok(&child.name.text()[start..])
    }

    /// Restricted leaf deletion: no built-in keys, children, or open handles.
    /// Compact the key array and remap every live reference. This preserves
    /// parent-before-child snapshot ordering and keeps unrelated handles valid.
    pub fn delete_key(&mut self,p:Principal,handle:u64,suffix:&[u16])->Result<()> {
        let h=self.resolve(p,handle)?;
        if h.rights & CREATE == 0 {return Err(Error::Denied);}
        if suffix.is_empty() {return Err(Error::Invalid);}
        let name=self.keys[h.key].ok_or(Error::InvalidHandle)?.name.path(suffix)?;
        let key=self.find_key(name.text()).ok_or(Error::Missing)?;
        if key<2 {return Err(Error::Denied);}
        if self.keys.iter().flatten().any(|k| k.name.parent()==name.text()) {
            return Err(Error::KeyHasChildren);
        }
        if self.handles.iter().any(|s|s.open.is_some_and(|h|h.key==key)) {
            return Err(Error::Busy);
        }
        for value in &mut self.values {
            if let Some(v)=value {
                if v.key==key {*value=None;}
                else if v.key>key {v.key-=1;}
            }
        }
        for s in &mut self.handles {
            if let Some(h)=&mut s.open {
                if h.key>key {h.key-=1;}
            }
        }
        for i in key..KEYS-1 {self.keys[i]=self.keys[i+1];}
        self.keys[KEYS-1]=None;
        Ok(())
    }

    pub fn delete_value(&mut self, p: Principal, handle: u64, name: &[u16]) -> Result<()> {
        let h = self.resolve(p, handle)?;
        if h.rights & SET == 0 { return Err(Error::Denied); }
        let name = Name::value(name)?;
        let index = self.values.iter().position(|v| v.is_some_and(|v| v.key == h.key && v.name == name))
            .ok_or(Error::Missing)?;
        self.values[index] = None;
        Ok(())
    }

    /// Enumerate the current key's values by occupied slot order, which is
    /// deliberately not a stable index across mutations.
    pub fn enum_value(&self, p: Principal, handle: u64, index: usize)
        -> Result<(&[u8], u32, &[u8])> {
        let h = self.resolve(p, handle)?;
        if h.rights & QUERY == 0 { return Err(Error::Denied); }
        let v = self.values.iter().flatten().filter(|v| v.key == h.key)
            .nth(index).ok_or(Error::NoMoreItems)?;
        Ok((v.name.text(), v.kind, &v.bytes[..v.len]))
    }

    pub fn close(&mut self, p: Principal, handle: u64) -> Result<()> {
        self.resolve(p, handle)?;
        if handle == HKCU || handle == 0x8000_0001 { return Ok(()); }
        self.handles[((handle & 255) - 1) as usize].open = None;
        Ok(())
    }

    pub fn handles_empty(&self) -> bool { self.handles.iter().all(|s| s.open.is_none()) }

    pub fn close_task(&mut self, p: Principal) -> Result<()> {
        self.authenticate(p)?;
        for slot in &mut self.handles {
            if slot.open.is_some_and(|h| h.task == p.task) { slot.open = None; }
        }
        Ok(())
    }
}

#[path = "win32_registry_snapshot.rs"]
mod snapshot;
pub use snapshot::{SnapshotError, MAX_SNAPSHOT};

#[path = "registry_editor.rs"]
pub mod editor;

#[cfg(test)]
mod tests {
    use super::*;
    fn w(s: &str) -> Vec<u16> { s.encode_utf16().collect() }
    const A: Principal = Principal { uid: 1000, task: 41 };
    const B: Principal = Principal { uid: 1000, task: 42 };
    const C: Principal = Principal { uid: 1001, task: 43 };

    #[test]
    fn key_tree_deletion_keeps_sibling_handles_and_snapshot_indices() {
        let mut h=Hive::new(A.uid).unwrap();
        let (parent,_)=h.open(A,HKCU,&w("Software"),ALL,false).unwrap();
        let (ro,_)=h.open(B,HKCU,&w("Software"),ENUM,false).unwrap();
        let (a,_)=h.open(A,parent,&w("Alpha"),ALL,true).unwrap();
        let (b,_)=h.open(B,HKCU,&w("Software\\Beta"),ALL,true).unwrap();
        let (leaf,_)=h.open(A,a,&w("Leaf"),ALL,true).unwrap();
        h.set(B,b,&w("Keep"),REG_DWORD,&[7,0,0,0]).unwrap();
        h.set(A,leaf,&w("Gone"),REG_BINARY,&[9]).unwrap();
        assert_eq!(h.enum_key(B,ro,0),Ok(&b"alpha"[..]));
        assert_eq!(h.enum_key(B,ro,1),Ok(&b"beta"[..]));
        assert_eq!(h.enum_key(B,ro,2),Err(Error::NoMoreItems));
        assert_eq!(h.enum_key(A,ro,0),Err(Error::InvalidHandle));
        assert_eq!(h.delete_key(B,ro,&w("Beta")),Err(Error::Denied));
        assert_eq!(h.delete_key(A,HKCU,&w("Software")),Err(Error::Denied));
        assert_eq!(h.delete_key(A,parent,&w("Alpha")),Err(Error::KeyHasChildren));
        assert_eq!(h.delete_key(A,a,&w("Leaf")),Err(Error::Busy));
        h.close(A,leaf).unwrap();
        h.delete_key(A,a,&w("Leaf")).unwrap();
        h.close(A,a).unwrap();
        h.delete_key(A,parent,&w("ALPHA")).unwrap();
        assert_eq!(h.enum_key(B,ro,0),Ok(&b"beta"[..]));
        assert_eq!(h.enum_key(B,ro,1),Err(Error::NoMoreItems));
        assert_eq!(h.delete_key(A,parent,&w("Alpha")),Err(Error::Missing));
        let mut data=[0;4];
        h.query(B,b,&w("Keep"),Some(&mut data)).unwrap();
        assert_eq!(data,[7,0,0,0]);
        let (c,_)=h.open(A,parent,&w("Gamma"),ALL,true).unwrap();
        assert_eq!(h.query(A,leaf,&w("Gone"),None),Err(Error::InvalidHandle));
        assert_eq!(h.query(A,c,&w("Gone"),None),Err(Error::Missing));
        let mut raw=vec![0;MAX_SNAPSHOT];
        let n=h.encode_snapshot(&mut raw).unwrap();
        let mut restored=Hive::decode_snapshot(A.uid,&raw[..n]).unwrap();
        let (fresh,_)=restored.open(B,HKCU,&w("Software\\Beta"),QUERY,false).unwrap();
        assert_eq!(restored.query(B,fresh,&w("Keep"),Some(&mut data)),Ok((REG_DWORD,4)));
        assert_eq!(data,[7,0,0,0]);
        assert_eq!(restored.open(B,HKCU,&w("Software\\Alpha"),QUERY,false),Err(Error::Missing));
    }

    #[test]
    fn enumeration_and_deletion_enforce_rights_and_compact_indices() {
        let mut h = Hive::new(A.uid).unwrap();
        let (rw,_) = h.open(A,HKCU,&w("Software"),ALL,false).unwrap();
        let (ro,_) = h.open(B,HKCU,&w("Software"),QUERY,false).unwrap();
        let (wo,_) = h.open(A,HKCU,&w("Software"),SET,false).unwrap();
        h.set(A,rw,&w("One"),REG_DWORD,&[1,0,0,0]).unwrap();
        h.set(A,rw,&[],REG_BINARY,&[2]).unwrap();
        assert_eq!(h.enum_value(B,ro,0),Ok((&b"one"[..],REG_DWORD,&[1,0,0,0][..])));
        assert_eq!(h.enum_value(B,ro,1),Ok((&b""[..],REG_BINARY,&[2][..])));
        assert_eq!(h.enum_value(B,ro,2),Err(Error::NoMoreItems));
        assert_eq!(h.enum_value(A,wo,0),Err(Error::Denied));
        assert_eq!(h.enum_value(A,ro,0),Err(Error::InvalidHandle));
        assert_eq!(h.delete_value(B,ro,&w("ONE")),Err(Error::Denied));
        h.delete_value(A,rw,&w("ONE")).unwrap();
        assert_eq!(h.delete_value(A,rw,&w("one")),Err(Error::Missing));
        assert_eq!(h.enum_value(B,ro,0),Ok((&b""[..],REG_BINARY,&[2][..])));
        assert_eq!(h.enum_value(B,ro,1),Err(Error::NoMoreItems));
        h.delete_value(A,rw,&[]).unwrap();
        assert_eq!(h.enum_value(A,rw,0),Err(Error::NoMoreItems));
    }

    #[test]
    fn shared_user_values_private_handles_and_distinct_hives() {
        let mut a = Hive::new(A.uid).unwrap();
        let mut c = Hive::new(C.uid).unwrap();
        let (h, made) = a.open(A, HKCU, &w("Software\\SysVoid"), ALL, true).unwrap();
        assert!(made);
        a.set(A,h,&w("Width"),REG_DWORD,&1920u32.to_le_bytes()).unwrap();
        assert_eq!(a.query(B,h,&w("width"),None),Err(Error::InvalidHandle));
        assert_eq!(a.open(C,HKCU,&w("Software"),ALL,false),Err(Error::Denied));
        let (peer, made) = a.open(B,HKCU,&w("software\\SYSVOID"),QUERY,false).unwrap();
        assert!(!made);
        let mut bytes = [0xcc;8];
        assert_eq!(a.query(B,peer,&w("WIDTH"),Some(&mut bytes)),Ok((REG_DWORD,4)));
        assert_eq!(&bytes[..4],&1920u32.to_le_bytes());
        assert_eq!(&bytes[4..],&[0xcc;4]);
        assert_eq!(a.set(B,peer,&w("Width"),REG_DWORD,&1u32.to_le_bytes()),Err(Error::Denied));
        assert_eq!(a.open(B,peer,&[],SET,false),Err(Error::Denied));
        assert_eq!(c.open(C,HKCU,&w("Software\\SysVoid"),QUERY,false),Err(Error::Missing));
        let (other,_) = c.open(C,HKCU,&w("Software\\SysVoid"),ALL,true).unwrap();
        c.set(C,other,&w("Width"),REG_DWORD,&800u32.to_le_bytes()).unwrap();
        a.close_task(A).unwrap();
        assert_eq!(a.query(A,h,&w("Width"),None),Err(Error::InvalidHandle));
        assert_eq!(a.query(B,peer,&w("Width"),None),Ok((REG_DWORD,4)));
        let (fresh,_) = a.open(A,HKCU,&w("Software\\SysVoid"),ALL,false).unwrap();
        assert_ne!(fresh,h);
        assert_eq!(a.close(A,h),Err(Error::InvalidHandle));
        assert_eq!(a.close(A,fresh),Ok(()));
        assert_eq!(a.close(A,fresh),Err(Error::InvalidHandle));
    }

    #[test]
    fn typed_values_and_transactional_buffer_errors() {
        let mut hive = Hive::new(A.uid).unwrap();
        let (h,_) = hive.open(A,HKCU,&w("Software"),ALL,false).unwrap();
        let utf16: Vec<u8> = "hello 😀".encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
        hive.set(A,h,&[],REG_SZ,&utf16).unwrap();
        let mut out = [0xa5;2];
        assert_eq!(hive.query(A,h,&[],Some(&mut out)),Err(Error::MoreData { kind: REG_SZ,required:utf16.len() }));
        assert_eq!(out,[0xa5;2]);
        for bad in [&[1,0][..], &[0,0,0,0], &[0,0xd8,0,0], &[0]] {
            assert_eq!(hive.set(A,h,&[],REG_SZ,bad),Err(Error::Invalid));
        }
        let mut data = [0; DATA];
        assert_eq!(hive.query(A,h,&[],Some(&mut data)),Ok((REG_SZ,utf16.len())));
        assert_eq!(&data[..utf16.len()],utf16.as_slice());
        assert_eq!(hive.set(A,h,&[],REG_DWORD,&[1,2]),Err(Error::Invalid));
        assert_eq!(hive.set(A,h,&[],REG_BINARY,&[0;DATA+1]),Err(Error::Limit));
        assert_eq!(hive.query(A,h,&[],None),Ok((REG_SZ,utf16.len())));
        hive.set(A,h,&w("Empty"),REG_BINARY,&[]).unwrap();
        assert_eq!(hive.query(A,h,&w("empty"),Some(&mut [])),Ok((REG_BINARY,0)));
    }

    #[test]
    fn bounded_capacity_and_invalid_paths_do_not_create_keys() {
        let mut hive = Hive::new(A.uid).unwrap();
        for bad in ["Software\\..","Software\\","\\Software","Software\\\\App","Software\\ App","Software\\App "] {
            assert_eq!(hive.open(A,HKCU,&w(bad),ALL,true),Err(Error::Invalid),"{bad}");
        }
        assert_eq!(hive.open(A,HKCU,&w("Missing\\Leaf"),ALL,true),Err(Error::Missing));
        let mut handles = [0;HANDLES];
        for h in &mut handles { *h = hive.open(A,HKCU,&w("Software"),ALL,false).unwrap().0; }
        assert_eq!(hive.open(A,HKCU,&w("Software\\NoSlot"),ALL,true),Err(Error::Limit));
        hive.close(A,handles[0]).unwrap();
        assert_eq!(hive.open(A,HKCU,&w("Software\\NoSlot"),QUERY,false),Err(Error::Missing));
        for h in &handles[1..] { hive.close(A,*h).unwrap(); }
        for i in 0..KEYS-2 {
            let (h,_) = hive.open(A,HKCU,&w(&format!("Software\\K{i}")),ALL,true).unwrap();
            hive.close(A,h).unwrap();
        }
        assert_eq!(hive.open(A,HKCU,&w("Software\\Extra"),ALL,true),Err(Error::Limit));
        let (h,_) = hive.open(A,HKCU,&w("Software"),ALL,false).unwrap();
        for i in 0..VALUES { hive.set(A,h,&w(&format!("V{i}")),REG_DWORD,&[0;4]).unwrap(); }
        assert_eq!(hive.set(A,h,&w("Extra"),REG_DWORD,&[0;4]),Err(Error::Limit));
        hive.set(A,h,&w("V0"),REG_DWORD,&[1;4]).unwrap();
        let mut bytes = [0;4];
        hive.query(A,h,&w("v0"),Some(&mut bytes)).unwrap();
        assert_eq!(bytes,[1;4]);
    }
}
