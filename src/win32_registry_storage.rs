//! Trusted, serialized registry snapshot I/O for the guarded NVMe fixture.
//! Publication is per hive, not a transaction spanning users.
use crate::{access::{Credentials, Mount, Access},ext4::write::{Device,Metadata},
    win32_registry::{Hive,MAX_SNAPSHOT}};
type Result<T> = core::result::Result<T,&'static [u8]>;
const DIR:&[u8]=b"system/registry";
const PATHS:[&[u8];2]=[b"system/registry/user1000.svr",b"system/registry/user1001.svr"];
const STAGE:&[u8]=b"system/registry/.snapshot-new";
const MISSING:&[u8]=b"ext4 path entry is missing";
fn optional<D:Device>(root:&mut Access<'_,'_,'_,D>,path:&[u8])->Result<Option<Metadata>> {
    match root.metadata(path) {Ok(m)=>Ok(Some(m)),Err(e) if e==MISSING=>Ok(None),Err(e)=>Err(e)}
}
fn checked(m:&Metadata,dir:bool)->Result<()> {
    if m.directory!=dir || m.uid!=0 || m.gid!=0 || m.mode!=if dir {0o700}else{0o600}
        || m.has_attributes || if dir {m.links<2}else{m.links!=1 || m.size>MAX_SNAPSHOT as u64} {
        return Err(b"unsafe registry snapshot metadata");
    }
    Ok(())
}
fn uid_path(uid:u32,out:&mut [u8;40])->Result<&[u8]> {
    if uid<1000 || uid==u32::MAX {return Err(b"invalid registry account UID");}
    const PREFIX:&[u8]=b"system/registry/user";
    out[..PREFIX.len()].copy_from_slice(PREFIX);
    let mut digits=[0;10];
    let mut at=digits.len();
    let mut n=uid;
    while n!=0 {at-=1;digits[at]=b'0'+(n%10) as u8;n/=10;}
    let end=PREFIX.len()+digits.len()-at;
    out[PREFIX.len()..end].copy_from_slice(&digits[at..]);
    out[end..end+4].copy_from_slice(b".svr");
    Ok(&out[..end+4])
}
fn fixture_uid(index:usize)->Result<u32> {
    if index<2 {Ok(1000+index as u32)}else{Err(b"unknown registry fixture identity")}
}
pub fn prepare<D:Device>(mount:&mut Mount<'_,'_,D>,now:u32)->Result<()> {
    crate::storage_setup::verify(mount)?;
    let admin=Credentials::new(0,0,&[],0)?;
    let mut root=mount.access(&admin);
    match optional(&mut root,DIR)? {
        Some(m)=>checked(&m,true),
        None=>root.create(DIR,true,0o700,now)
    }
}
fn decode<D:Device>(root:&mut Access<'_,'_,'_,D>,uid:u32)->Result<Hive> {
    let mut buffer=[0;40];
    let path=uid_path(uid,&mut buffer)?;
    let m=root.metadata(path)?;
    checked(&m,false)?;
    let mut bytes=[0;MAX_SNAPSHOT];
    let n=m.size as usize;
    if root.read(path,0,&mut bytes[..n])?!=n {return Err(b"short registry snapshot read");}
    Hive::decode_snapshot(uid,&bytes[..n])
        .map_err(|_| &b"registry snapshot decode refused"[..])
}
pub fn load<D:Device>(mount:&mut Mount<'_,'_,D>,index:usize)->Result<Hive> {
    crate::storage_setup::verify(mount)?;
    let admin=Credentials::new(0,0,&[],0)?;
    let mut root=mount.access(&admin);
    checked(&root.metadata(DIR)?,true)?;
    decode(&mut root,fixture_uid(index)?)
}
#[cfg(feature = "registry-editor-preview")]
pub fn open_account<D:Device>(mount:&mut Mount<'_,'_,D>,uid:u32)->Result<Hive> {
    crate::storage_setup::verify(mount)?;
    let admin=Credentials::new(0,0,&[],0)?;
    let mut root=mount.access(&admin);
    let mut buffer=[0;40];
    let path=uid_path(uid,&mut buffer)?;
    if let Some(dir)=optional(&mut root,DIR)? {
        checked(&dir,true)?;
        if optional(&mut root,path)?.is_some(){return decode(&mut root,uid);}
    }
    Hive::new(uid).map_err(|_| &b"registry account hive refused"[..])
}
/// Stage a complete validated snapshot, then publish by journaled rename.
/// A malformed existing final file is refused, not silently replaced.
/// Safe orphaned staging files can be discarded; unknown metadata fails closed.
pub fn publish<D:Device>(mount:&mut Mount<'_,'_,D>,index:usize,bytes:&[u8],now:u32)->Result<()> {
    publish_account(mount,fixture_uid(index)?,bytes,now)
}
pub fn publish_account<D:Device>(mount:&mut Mount<'_,'_,D>,uid:u32,bytes:&[u8],now:u32)->Result<()> {
    let mut buffer=[0;40];
    let final_path=uid_path(uid,&mut buffer)?;
    // Verify the new snapshot before any mutation.
    Hive::decode_snapshot(uid,bytes)
        .map_err(|_| &b"registry publication input invalid"[..])?;
    prepare(mount,now)?;
    let admin=Credentials::new(0,0,&[],0)?;
    let mut root=mount.access(&admin);
    if optional(&mut root,final_path)?.is_some() {decode(&mut root,uid)?;}
    if let Some(m)=optional(&mut root,STAGE)? {
        checked(&m,false)?;
        root.remove(STAGE,now)?;
    }
    root.create(STAGE,false,0o600,now)?;
    for (i,chunk) in bytes.chunks(4096).enumerate() {
        if root.write_at(STAGE,(i*4096) as u64,chunk,now)?!=chunk.len() {
            return Err(b"registry staging short write");
        }
    }
    // The native synchronous journaled filesystem serializes the rename.
    // The caller additionally syncs the mount before acknowledging checkpoint.
    root.rename(STAGE,final_path,now)
}
pub fn verify_private<D:Device>(mount:&mut Mount<'_,'_,D>)->Result<()> {
    for uid in [1000,1001] {
        let guest=Credentials::new(uid,uid,&[],0o077)?;
        for path in PATHS {
            if mount.access(&guest).read(path,0,&mut [0;1]).is_ok() {
                return Err(b"raw registry snapshot accessible to guest");
            }
        }
    }
    Ok(())
}
