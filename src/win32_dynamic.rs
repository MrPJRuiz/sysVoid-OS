//! Runtime resolution of trusted, explicitly selected original PE modules.
use crate::{file_calls::UserMemory,pe,pe_binding::Library,pe_exports,pe_imports};
pub const BASE:u64=0x7f8000030000;
pub const PAGES:usize=3;
const KERNEL:u64=0x7f8000020000;
const EXE:u64=0x7f8000010000;
pub const NTDLL:&[u8]=include_bytes!("../target/pe-fixture/win32/ntdll.dll");
const KERNEL_BYTES:&[u8]=include_bytes!("../target/pe-fixture/win32/Kernel32.dll");
type Result<T>=core::result::Result<T,u32>;
pub fn image()->Result<pe::Image<'static>>{
    let image=pe::Image::inspect_dll(NTDLL).map_err(|_|193u32)?;
    if image.preferred_base()!=BASE || image.image_size()!=PAGES*4096 || image.entry_rva()!=0
        || image.sections().any(|s|!s.readable()||s.writable())
        || (1..16).any(|i|image.directory(i).is_some_and(|d|d.size!=0)){
        return Err(193);
    }
    let exports=pe_exports::Plan::parse(&image).map_err(|_|193u32)?;
    if !exports.dll_name().eq_ignore_ascii_case(b"ntdll.dll"){return Err(193);}
    Ok(image)
}
fn wide(memory:&impl UserMemory,ptr:u64)->Result<([u8;64],usize)>{
    if ptr==0{return Err(998);}
    let mut name=[0;64];
    for i in 0..64{
        let mut raw=[0;2];
        if !memory.copy_in(ptr.checked_add((2*i)as u64).ok_or(998u32)?,&mut raw){return Err(998);}
        let u=u16::from_le_bytes(raw);
        if u==0{return Ok((name,i));}
        if u>127{return Err(126);}
        name[i]=u as u8;
    }
    Err(126)
}
fn symbol(memory:&impl UserMemory,ptr:u64)->Result<([u8;128],usize)>{
    // The public ordinal-pointer form is not implemented in this subset.
    if ptr<=65535{return Err(127);}
    let mut name=[0;128];
    for i in 0..128{
        if !memory.copy_in(ptr.checked_add(i as u64).ok_or(998u32)?,&mut name[i..i+1]){return Err(998);}
        if name[i]==0{return Ok((name,i));}
        if !(33..=126).contains(&name[i]){return Err(127);}
    }
    Err(127)
}
pub struct Modules{refs:u8}
impl Modules{
    pub const fn new()->Self{Self{refs:0}}
    pub fn loaded(&self)->bool{self.refs!=0}
    pub fn load(&mut self,memory:&impl UserMemory,ptr:u64)->Result<u64>{
        let (name,n)=wide(memory,ptr)?;
        if !name[..n].eq_ignore_ascii_case(b"ntdll.dll"){return Err(126);}
        self.refs=self.refs.checked_add(1).ok_or(8u32)?;
        Ok(BASE)
    }
    pub fn free(&mut self,handle:u64)->Result<u64>{
        if handle!=BASE || self.refs==0{return Err(6);}
        self.refs-=1;
        Ok(1)
    }
    pub fn handle(&self,memory:&impl UserMemory,ptr:u64)->Result<u64>{
        if ptr==0{return Ok(EXE);}
        let (name,n)=wide(memory,ptr)?;
        let name=&name[..n];
        if name.eq_ignore_ascii_case(b"Kernel32.dll"){Ok(KERNEL)}
        else if name.eq_ignore_ascii_case(b"ntdll.dll") && self.loaded(){Ok(BASE)}
        else{Err(126)}
    }
    pub fn proc(&self,memory:&impl UserMemory,handle:u64,ptr:u64)->Result<u64>{
        let (bytes,library)=match handle{
            KERNEL=>(KERNEL_BYTES,Library::Kernel32),
            BASE if self.loaded()=>(NTDLL,Library::Ntdll),
            _=>return Err(6),
        };
        let (name,n)=symbol(memory,ptr)?;
        let name=&name[..n];
        if !library.permits(pe_imports::Symbol::Name{hint:0,name}){return Err(127);}
        let image=pe::Image::inspect_dll(bytes).map_err(|_|193u32)?;
        if image.preferred_base()!=handle{return Err(193);}
        let exports=pe_exports::Plan::parse(&image).map_err(|_|193u32)?;
        if !exports.dll_name().eq_ignore_ascii_case(library.name()){return Err(193);}
        let export=exports.by_name(name).ok_or(127u32)?;
        let pe_exports::Target::Code(rva)=export.target else{return Err(127);};
        handle.checked_add(u64::from(rva)).filter(|&v|v<handle+image.image_size() as u64).ok_or(193)
    }
}
