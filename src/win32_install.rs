//! Trusted first-install-only bundle publication. No arbitrary package input.
use crate::{access::{Credentials,Mount},ext4::write::Device};
type Result<T>=core::result::Result<T,&'static [u8]>;
pub const MAX_EXE:usize=16384;
const DIR:&[u8]=b"win32/program files/sysvoid";
const STAGE:&[u8]=b"win32/program files/sysvoid-install";
pub const PARENT_PATH:&[u8]=b"win32/program files/sysvoid/parent.exe";
pub const CHILD_PATH:&[u8]=b"win32/program files/sysvoid/child.exe";
const PARENT:&[u8]=include_bytes!("../target/pe-fixture/win32/spawn-parent.exe");
const CHILD:&[u8]=include_bytes!("../target/pe-fixture/win32/spawn-child.exe");
const MISSING:&[u8]=b"ext4 path entry is missing";
pub fn install<D:Device>(mount:&mut Mount<'_,'_,D>,now:u32)->Result<()>{
    crate::storage_setup::verify(mount)?;
    if PARENT.len()>MAX_EXE || CHILD.len()>MAX_EXE{return Err(b"install fixture too large");}
    let admin=Credentials::new(0,0,&[],0)?;
    let mut root=mount.access(&admin);
    let base=root.metadata(b"win32/program files")?;
    if !base.directory || base.uid!=0 || base.gid!=0 || base.mode!=0o755 || base.has_attributes{
        return Err(b"unsafe package parent directory");
    }
    for path in [DIR,STAGE]{
        if !matches!(root.metadata(path),Err(e) if e==MISSING){
            return Err(b"package destination or staging directory exists");
        }
    }
    root.create(STAGE,true,0o700,now)?;
    for (path,data) in [(b"win32/program files/sysvoid-install/parent.exe" as &[u8],PARENT),
        (b"win32/program files/sysvoid-install/child.exe",CHILD)]{
        root.create(path,false,0o600,now)?;
        for (i,chunk) in data.chunks(4096).enumerate(){
            if root.write_at(path,(i*4096)as u64,chunk,now)?!=chunk.len(){return Err(b"package short write");}
        }
        let mut check=[0;MAX_EXE];
        if root.read(path,0,&mut check[..data.len()])?!=data.len() || &check[..data.len()]!=data{
            return Err(b"staged executable mismatch");
        }
        root.chmod(path,0o555,now)?;
    }
    root.chmod(STAGE,0o755,now)?;
    // One journaled directory rename publishes the complete first-install bundle.
    // Failure may leave a staging directory; never silently delete it.
    root.rename(STAGE,DIR,now)
}
pub fn load<D:Device>(mount:&mut Mount<'_,'_,D>,parent:&mut [u8;MAX_EXE],child:&mut [u8;MAX_EXE])->Result<(usize,usize)>{
    crate::storage_setup::verify(mount)?;
    // A non-root session must be able to read the protected installed image.
    let creds=Credentials::new(1000,1000,&[],0o077)?;
    let mut access=mount.access(&creds);
    for path in [b"win32" as &[u8],b"win32/program files",DIR]{
        let m=access.metadata(path)?;
        if !m.directory || m.uid!=0 || m.gid!=0 || m.mode!=0o755 || m.has_attributes{
            return Err(b"unsafe installed directory");
        }
    }
    if !matches!(access.metadata(STAGE),Err(e) if e==MISSING){return Err(b"package staging directory remains");}
    for (path,expected,out) in [(PARENT_PATH,PARENT,parent),(CHILD_PATH,CHILD,child)]{
        let m=access.metadata(path)?;
        if m.directory || m.uid!=0 || m.gid!=0 || m.mode!=0o555 || m.has_attributes
            || m.links!=1 || m.size!=expected.len()as u64 || expected.len()>MAX_EXE{
            return Err(b"unsafe installed executable metadata");
        }
        if access.read(path,0,&mut out[..expected.len()])?!=expected.len()
            || &out[..expected.len()]!=expected{
            return Err(b"installed executable does not match trusted fixture");
        }
    }
    Ok((PARENT.len(),CHILD.len()))
}
