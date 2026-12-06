//! Explicit administrator installation of one original, trusted GUI package.
use crate::{access::{Access,Credentials,Mount},ext4::write::{Device,Metadata}};
type Result<T>=core::result::Result<T,&'static [u8]>;
pub const MAX:usize=16384;
pub const PATH:&[u8]=b"win32/program files/sysvoid-gui/demo.exe";
const STAGE:&[u8]=b"win32/program files/sysvoid-gui-new";
const DIR:&[u8]=b"win32/program files/sysvoid-gui";
const STAGED:&[u8]=b"win32/program files/sysvoid-gui-new/demo.exe";
const EXE:&[u8]=include_bytes!("../target/pe-fixture/win32/desktop-demo.exe");
const MISSING:&[u8]=b"ext4 path entry is missing";
fn dir(m:Metadata,mode:u16)->Result<()>{
    if !m.directory||m.uid!=0||m.gid!=0||m.mode!=mode||m.links<2||m.has_attributes{return Err(b"unsafe GUI package directory");}
    Ok(())
}
fn optional<D:Device>(a:&mut Access<'_,'_,'_,D>,p:&[u8])->Result<Option<Metadata>>{
    match a.metadata(p){Ok(m)=>Ok(Some(m)),Err(e) if e==MISSING=>Ok(None),Err(e)=>Err(e)}
}
pub fn status<D:Device>(mount:&mut Mount<'_,'_,D>,creds:&Credentials)->Result<bool>{
    let mut a=mount.access(creds);
    for p in [b"win32" as &[u8],b"win32/program files",DIR]{
        match optional(&mut a,p)?{Some(m)=>dir(m,0o755)?,None=>return Ok(false)}
    }
    let mut bytes=[0;MAX];load_access(&mut a,&mut bytes)?;
    Ok(true)
}
fn load_access<D:Device>(a:&mut Access<'_,'_,'_,D>,out:&mut [u8;MAX])->Result<usize>{
    for p in [b"win32" as &[u8],b"win32/program files",DIR]{dir(a.metadata(p)?,0o755)?;}
    let m=a.metadata(PATH)?;
    if m.directory||m.uid!=0||m.gid!=0||m.mode!=0o555||m.links!=1||m.has_attributes
        ||EXE.len()>MAX||m.size!=EXE.len()as u64{return Err(b"unsafe GUI executable metadata");}
    if a.read(PATH,0,&mut out[..EXE.len()])?!=EXE.len()||&out[..EXE.len()]!=EXE{return Err(b"GUI package integrity check failed");}
    Ok(EXE.len())
}
pub fn load<D:Device>(mount:&mut Mount<'_,'_,D>,creds:&Credentials,out:&mut [u8;MAX])->Result<usize>{
    load_access(&mut mount.access(creds),out)
}
pub fn install<D:Device>(mount:&mut Mount<'_,'_,D>,now:u32)->Result<()>{
    crate::storage_setup::verify(mount)?;
    if EXE.len()>MAX{return Err(b"GUI package exceeds bound");}
    let root=Credentials::new(0,0,&[],0)?;
    {
        let mut a=mount.access(&root);
        for p in [b"win32" as &[u8],b"win32/program files"]{
            match optional(&mut a,p)?{Some(m)=>dir(m,0o755)?,None=>a.create(p,true,0o755,now)?}
        }
        if optional(&mut a,DIR)?.is_some()||optional(&mut a,STAGE)?.is_some(){return Err(b"GUI package or staging directory already exists");}
        a.create(STAGE,true,0o700,now)?;
        a.create(STAGED,false,0o600,now)?;
        for (i,chunk) in EXE.chunks(4096).enumerate(){
            if a.write_at(STAGED,(i*4096)as u64,chunk,now)?!=chunk.len(){return Err(b"GUI package short write");}
        }
        let mut check=[0;MAX];
        if a.read(STAGED,0,&mut check[..EXE.len()])?!=EXE.len()||&check[..EXE.len()]!=EXE{return Err(b"GUI package staging mismatch");}
        a.chmod(STAGED,0o555,now)?;a.chmod(STAGE,0o755,now)?;
        a.rename(STAGE,DIR,now)?;
    }
    mount.sync_registry()
}
