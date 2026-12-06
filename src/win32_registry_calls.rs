//! Checked user-mode bridge for a restricted original Advapi32 ABI.
use crate::file_calls::{Service,UserMemory,Request,Reply,Status};
use crate::win32_registry::{Hive,Principal,Error,HKCU,QUERY,SET,CREATE,REG_DWORD};
type Result<T> = core::result::Result<T,u32>;

fn name(memory: &impl UserMemory, ptr: u64, out: &mut [u16;97]) -> Result<usize> {
    if ptr == 0 { return Ok(0); }
    for i in 0..out.len() {
        let address = ptr.checked_add((i*2) as u64).ok_or(998u32)?;
        let mut bytes = [0;2];
        if !memory.copy_in(address,&mut bytes) { return Err(998); }
        let unit = u16::from_le_bytes(bytes);
        if unit == 0 { return Ok(i); }
        out[i] = unit;
    }
    Err(87)
}
fn tail<const N: usize>(memory: &impl UserMemory, ptr: u64) -> Result<[u64;N]> {
    let mut result = [0;N];
    for i in 0..N {
        let mut bytes = [0;8];
        if !memory.copy_in(ptr.checked_add((8*i) as u64).ok_or(998u32)?,&mut bytes) { return Err(998); }
        result[i] = u64::from_le_bytes(bytes);
    }
    Ok(result)
}
fn output(mem: &impl UserMemory, ptr: u64, n: usize) -> Result<()> {
    if ptr == 0 || ptr.checked_add(n as u64).is_none() || !mem.validate(ptr,n,true) { Err(998) } else { Ok(()) }
}
fn overlap(a:u64, n:usize,b:u64,m:usize) -> bool {
    n != 0 && m != 0 && a < b.saturating_add(m as u64) && b < a.saturating_add(n as u64)
}
fn copy(mem: &mut impl UserMemory, ptr:u64, bytes:&[u8]) -> Result<()> {
    if mem.copy_out(ptr,bytes) { Ok(()) } else { Err(998) }
}
fn dispatch(hive:&mut Hive,p:Principal,memory:&mut impl UserMemory,op:u64,args:[u64;5]) -> Result<()> {
    let [key,ptr,a,b,stack] = args;
    if op == 41 { return hive.close(p,key).map_err(Error::win32); }
    if op == 44 {
        // RegEnumKeyExW: only the name output is supported; class and timestamp
        // are not implemented and their pointers must be null.
        let [reserved,class,class_len,mtime]=tail::<4>(memory,stack)?;
        if reserved!=0 || class!=0 || class_len!=0 || mtime!=0 {return Err(87);}
        let label=hive.enum_key(p,key,ptr as u32 as usize).map_err(Error::win32)?;
        output(memory,b,4)?;
        let mut cap=[0;4];
        if !memory.copy_in(b,&mut cap) {return Err(998);}
        if a==0 {return Err(998);}
        if u32::from_le_bytes(cap) as usize<=label.len() {
            return Err(234);
        }
        let bytes=(label.len()+1)*2;
        output(memory,a,bytes)?;
        if overlap(a,bytes,b,4) {return Err(998);}
        let mut encoded=[0;194];
        for (i,&ch) in label.iter().enumerate(){encoded[i*2]=ch;}
        copy(memory,a,&encoded[..bytes])?;
        copy(memory,b,&(label.len() as u32).to_le_bytes())?;
        return Ok(());
    }
    if op == 43 {
        // RegEnumValueW: index, name buffer, character count, reserved,
        // optional type, optional data, optional byte count.
        let [reserved,kind_ptr,data_ptr,size_ptr] = tail::<4>(memory,stack)?;
        if reserved != 0 || (data_ptr != 0 && size_ptr == 0) { return Err(87); }
        let (label,kind,data) = hive.enum_value(p,key,ptr as u32 as usize).map_err(Error::win32)?;
        let name_bytes=(label.len()+1)*2;
        output(memory,b,4)?;
        let mut cap=[0;4];
        if !memory.copy_in(b,&mut cap) { return Err(998); }
        let name_cap=u32::from_le_bytes(cap) as usize;
        if size_ptr!=0 {
            output(memory,size_ptr,4)?;
            if !memory.copy_in(size_ptr,&mut cap) { return Err(998); }
        }
        let data_cap=u32::from_le_bytes(cap) as usize;
        if kind_ptr!=0 { output(memory,kind_ptr,4)?; }
        let enough_name=name_cap>label.len();
        let enough_data=data_ptr==0 || data_cap>=data.len();
        // Validate every output range that can be written before changing any.
        let ranges=[(b,4),(kind_ptr,if kind_ptr!=0 {4}else{0}),
            (size_ptr,if size_ptr!=0 {4}else{0}),
            (a,if enough_name && enough_data {name_bytes}else{0}),
            (data_ptr,if enough_name && enough_data && data_ptr!=0 {data.len()}else{0})];
        if a==0 { return Err(998); }
        for (i,&(address,n)) in ranges.iter().enumerate() {
            if n==0 {continue;}
            output(memory,address,n)?;
            if ranges[..i].iter().any(|&(other,m)|overlap(address,n,other,m)) {return Err(998);}
        }
        if enough_name && enough_data {
            let mut encoded=[0u8;194];
            for (i,&ch) in label.iter().enumerate() { encoded[2*i]=ch; }
            copy(memory,a,&encoded[..name_bytes])?;
            if data_ptr!=0 && !data.is_empty() {copy(memory,data_ptr,data)?;}
        }
        // On short buffers report lengths and leave name and data untouched.
        copy(memory,b,&(label.len() as u32).to_le_bytes())?;
        if kind_ptr!=0 {copy(memory,kind_ptr,&kind.to_le_bytes())?;}
        if size_ptr!=0 {copy(memory,size_ptr,&(data.len() as u32).to_le_bytes())?;}
        return if enough_name && enough_data {Ok(())}else{Err(234)};
    }
    let mut units = [0;97];
    let n = name(memory,ptr,&mut units)?;
    let label = &units[..n];
    match op {
        45 => hive.delete_key(p,key,label).map_err(Error::win32),
        42 => hive.delete_value(p,key,label).map_err(Error::win32),
        37 | 38 => {
            let (rights,handle,disp) = if op == 37 {
                let [options,sam,security,result,disposition] = tail::<5>(memory,stack)?;
                if a as u32 != 0 || b != 0 || options as u32 != 0 || security != 0 { return Err(87); }
                (sam as u32,result,disposition)
            } else {
                let [result] = tail::<1>(memory,stack)?;
                if a as u32 != 0 { return Err(87); }
                (b as u32,result,0)
            };
            output(memory,handle,8)?;
            if disp != 0 {
                output(memory,disp,4)?;
                if overlap(handle,8,disp,4) { return Err(998); }
            }
            let (token,created) = hive.open(p,key,label,rights,op==37).map_err(Error::win32)?;
            // All output mappings have been checked; the task is not running.
            copy(memory,handle,&token.to_le_bytes())?;
            if disp != 0 { copy(memory,disp,&(if created {1u32} else {2}).to_le_bytes())?; }
            Ok(())
        }
        39 => {
            let [data,size] = tail::<2>(memory,stack)?;
            if a as u32 != 0 { return Err(87); }
            let count = size as u32 as usize;
            if count > 256 { return Err(8); }
            let mut bytes = [0;256];
            if count != 0 && (data==0 || !memory.copy_in(data,&mut bytes[..count])) { return Err(998); }
            hive.set(p,key,label,b as u32,&bytes[..count]).map_err(Error::win32)
        }
        40 => {
            let [data,size] = tail::<2>(memory,stack)?;
            if a != 0 { return Err(87); }
            output(memory,size,4)?;
            if b != 0 {
                output(memory,b,4)?;
                if overlap(b,4,size,4) { return Err(998); }
            }
            let (kind,needed) = hive.query(p,key,label,None).map_err(Error::win32)?;
            let mut cap = [0;4];
            if data != 0 && !memory.copy_in(size,&mut cap) { return Err(998); }
            let enough = data == 0 || u32::from_le_bytes(cap) as usize >= needed;
            let mut bytes = [0;256];
            if data != 0 && enough && needed != 0 {
                output(memory,data,needed)?;
                if overlap(data,needed,size,4) || (b != 0 && overlap(data,needed,b,4)) { return Err(998); }
                hive.query(p,key,label,Some(&mut bytes[..needed])).map_err(Error::win32)?;
                copy(memory,data,&bytes[..needed])?;
            }
            if b != 0 { copy(memory,b,&kind.to_le_bytes())?; }
            copy(memory,size,&(needed as u32).to_le_bytes())?;
            if enough { Ok(()) } else { Err(234) }
        }
        _ => Err(87),
    }
}

pub struct Fixture { hives:[Hive;2], closed:[bool;2] }
impl Fixture {
    pub fn new() -> core::result::Result<Self,Error> {
        Ok(Self { hives:[Hive::new(1000)?,Hive::new(1001)?],closed:[false;2] })
    }
    #[cfg(feature = "win32-registry-disk-self-test")]
    pub fn snapshot(&self,index:usize,out:&mut [u8])->core::result::Result<usize,&'static [u8]> {
        if self.closed != [true;2] || !self.hives.iter().all(Hive::handles_empty) {
            return Err(b"registry snapshot requires closed guest tasks");
        }
        self.hives.get(index).ok_or(&b"registry index invalid"[..])?
            .encode_snapshot(out).map_err(|_| &b"registry snapshot encode failed"[..])
    }

    #[cfg(feature = "win32-registry-disk-self-test")]
    pub fn restored(hives:[Hive;2])->Self { Self { hives,closed:[false;2] } }

    fn identity(task:u64) -> Option<(usize,Principal)> {
        let i = match task { 0x4801|0x4901=>0,0x4802|0x4902=>1,_=>return None };
        Some((i,Principal{uid:1000+i as u32,task}))
    }
    pub fn verify(&mut self) -> bool {
        if self.closed != [true;2] || !self.hives.iter().all(Hive::handles_empty) { return false; }
        for (i,hive) in self.hives.iter_mut().enumerate() {
            let peer = Principal{uid:1000+i as u32,task:0x4901+i as u64};
            let path: [u16;16] = [83,111,102,116,119,97,114,101,92,83,121,115,86,111,105,100];
            let Ok((h,false)) = hive.open(peer,HKCU,&path,QUERY,false) else { return false; };
            let mut bytes = [0;4];
            if hive.query(peer,h,&[80,105,100],Some(&mut bytes)) != Ok((REG_DWORD,4))
                || u32::from_le_bytes(bytes) != 0x4801+i as u32
                || hive.close_task(peer).is_err() { return false; }
        }
        self.hives.iter().all(Hive::handles_empty)
    }
}
impl Service for Fixture {
    fn enabled(&self)->bool { false }
    fn call(&mut self,_:u64,_:&mut impl UserMemory,_:Request)->Reply { Reply{value:0,status:Status::Unavailable} }
    fn registry_call(&mut self,task:u64,memory:&mut impl UserMemory,op:u64,args:[u64;5])->u32 {
        let Some((i,p)) = Self::identity(task) else { return 5; };
        if self.closed[i] { return 6; }
        match dispatch(&mut self.hives[i],p,memory,op,args) { Ok(())=>0,Err(code)=>code }
    }
    fn close_task(&mut self,task:u64)->core::result::Result<(),&'static [u8]> {
        let (i,p) = Self::identity(task).ok_or(&b"unknown registry task"[..])?;
        self.hives[i].close_task(p).map_err(|_| &b"registry close task failed"[..])?;
        self.closed[i]=true;
        Ok(())
    }
}
