//! Bounded, task-private launch environment. No access to host environment or filesystem.
use crate::file_calls::UserMemory;
#[path = "win32_paths.rs"]
pub mod paths;
const NAMES:usize=8;
const NAME:usize=64;
const VALUE:usize=128;
type Result<T>=core::result::Result<T,u32>;
#[derive(Clone,Copy)]
struct Entry { name:[u8;NAME], name_len:usize, value:[u16;VALUE], len:usize }
impl Entry {
    const EMPTY:Self=Self{name:[0;NAME],name_len:0,value:[0;VALUE],len:0};
}
pub struct Environment { entries:[Entry;NAMES] }
fn normalize(input:&[u16],out:&mut [u8;NAME])->Result<usize>{
    if input.is_empty() || input.len()>NAME {return Err(87);}
    for (i,&unit) in input.iter().enumerate(){
        let b=u8::try_from(unit).map_err(|_|87u32)?;
        if !(b.is_ascii_alphanumeric() || b==b'_'){return Err(87);}
        out[i]=b.to_ascii_uppercase();
    }
    Ok(input.len())
}
fn read_string(memory:&impl UserMemory,ptr:u64,out:&mut [u16])->Result<usize>{
    if ptr==0{return Err(998);}
    for (i,unit) in out.iter_mut().enumerate(){
        let addr=ptr.checked_add((i*2)as u64).ok_or(998u32)?;
        let mut raw=[0;2];
        if !memory.copy_in(addr,&mut raw){return Err(998);}
        *unit=u16::from_le_bytes(raw);
        if *unit==0{return Ok(i);}
    }
    Err(87)
}
impl Environment {
    pub const fn empty()->Self{Self{entries:[Entry::EMPTY;NAMES]}}
    pub fn fixture(session:u16)->Result<Self>{
        let mut env=Self::empty();
        env.set_ascii(b"SYSTEMROOT",b"C:\\Windows")?;
        env.set_ascii(b"TEMP",b"C:\\Temp")?;
        env.set(&[83,89,83,86,79,73,68,95,83,69,83,83,73,79,78],Some(&[session]))?;
        Ok(env)
    }
    fn set_ascii(&mut self,name:&[u8],value:&[u8])->Result<()> {
        if name.len()>NAME || value.len()>VALUE{return Err(87);}
        let mut n=[0;NAME];let mut v=[0;VALUE];
        for (i,&b) in name.iter().enumerate(){n[i]=u16::from(b);}
        for (i,&b) in value.iter().enumerate(){v[i]=u16::from(b);}
        self.set(&n[..name.len()],Some(&v[..value.len()]))
    }
    fn find(&self,name:&[u8])->Option<usize>{
        self.entries.iter().position(|e|e.name_len!=0 && &e.name[..e.name_len]==name)
    }
    pub fn set(&mut self,name:&[u16],value:Option<&[u16]>)->Result<()>{
        let mut canonical=[0;NAME];let n=normalize(name,&mut canonical)?;
        let index=self.find(&canonical[..n]);
        let Some(value)=value else{
            let i=index.ok_or(203u32)?;
            self.entries[i]=Entry::EMPTY;
            return Ok(());
        };
        if value.len()>VALUE || value.contains(&0) || core::char::decode_utf16(value.iter().copied()).any(|r|r.is_err()){
            return Err(87);
        }
        let i=index.or_else(||self.entries.iter().position(|e|e.name_len==0)).ok_or(8u32)?;
        let mut entry=Entry::EMPTY;
        entry.name=canonical;entry.name_len=n;entry.len=value.len();
        entry.value[..value.len()].copy_from_slice(value);
        self.entries[i]=entry;
        Ok(())
    }
    pub fn get(&self,name:&[u16])->Result<&[u16]>{
        let mut canonical=[0;NAME];let n=normalize(name,&mut canonical)?;
        let e=&self.entries[self.find(&canonical[..n]).ok_or(203u32)?];
        Ok(&e.value[..e.len])
    }
    /// Return character counts. Short buffers are untouched; zero size is
    /// a length query. A successful empty string is distinguished by last error 0.
    pub fn get_user(&self,memory:&mut impl UserMemory,name:u64,out:u64,capacity:u32)->Result<(u64,bool)>{
        let mut units=[0;NAME+1];
        let n=read_string(memory,name,&mut units)?;
        let value=self.get(&units[..n])?;
        let needed=value.len()+1;
        if (capacity as usize)<needed{return Ok((needed as u64,false));}
        let bytes=needed*2;
        if out==0 || !memory.validate(out,bytes,true){return Err(998);}
        let mut encoded=[0;2*(VALUE+1)];
        for (i,&u) in value.iter().enumerate(){encoded[i*2..i*2+2].copy_from_slice(&u.to_le_bytes());}
        if !memory.copy_out(out,&encoded[..bytes]){return Err(998);}
        Ok((value.len()as u64,value.is_empty()))
    }
    pub fn set_user(&mut self,memory:&impl UserMemory,name:u64,value:u64)->Result<u64>{
        let mut key=[0;NAME+1];let n=read_string(memory,name,&mut key)?;
        let mut data=[0;VALUE+1];
        let v=if value==0{None}else{let len=read_string(memory,value,&mut data)?;Some(&data[..len])};
        self.set(&key[..n],v)?;
        Ok(1)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    fn w(s:&str)->Vec<u16>{s.encode_utf16().collect()}
    #[test]
    fn isolation_case_folding_validation_and_capacity(){
        let mut a=Environment::fixture(65).unwrap();
        let b=Environment::fixture(66).unwrap();
        assert_eq!(a.get(&w("sysvoid_session")),Ok(&[65][..]));
        assert_eq!(b.get(&w("SYSVOID_SESSION")),Ok(&[66][..]));
        a.set(&w("local"),Some(&w("hello 😀"))).unwrap();
        assert_eq!(a.get(&w("LOCAL")),Ok(w("hello 😀").as_slice()));
        assert_eq!(b.get(&w("local")),Err(203));
        assert_eq!(a.set(&w("local"),Some(&[0xd800])),Err(87));
        assert_eq!(a.get(&w("local")),Ok(w("hello 😀").as_slice()));
        assert_eq!(a.set(&w("a=b"),Some(&[1])),Err(87));
        for i in 0..4 {a.set(&w(&format!("K{i}")),Some(&[])).unwrap();}
        assert_eq!(a.set(&w("overflow"),Some(&[])),Err(8));
        a.set(&w("LOCAL"),Some(&[])).unwrap();
        assert_eq!(a.get(&w("local")),Ok(&[][..]));
        a.set(&w("local"),None).unwrap();
        assert_eq!(a.get(&w("local")),Err(203));
        assert_eq!(a.set(&w("local"),None),Err(203));
        a.set(&w("overflow"),Some(&[])).unwrap();
    }
    struct Memory([u8;512]);
    impl UserMemory for Memory {
        fn validate(&self,a:u64,n:usize,_:bool)->bool{a>=16 && a.checked_add(n as u64).is_some_and(|end|end<=512)}
        fn copy_in(&self,a:u64,out:&mut [u8])->bool{
            if !self.validate(a,out.len(),false){return false;}
            out.copy_from_slice(&self.0[a as usize..a as usize+out.len()]);true
        }
        fn copy_out(&mut self,a:u64,bytes:&[u8])->bool{
            if !self.validate(a,bytes.len(),true){return false;}
            self.0[a as usize..a as usize+bytes.len()].copy_from_slice(bytes);true
        }
    }
    #[test]
    fn checked_utf16_buffer_contract(){
        let mut m=Memory([0xa5;512]);
        let name:Vec<u8>=w("TEMP").into_iter().chain([0]).flat_map(u16::to_le_bytes).collect();
        m.copy_out(16,&name);
        let mut e=Environment::fixture(65).unwrap();
        assert_eq!(e.get_user(&mut m,16,0,0),Ok((8,false)));
        assert_eq!(e.get_user(&mut m,16,64,7),Ok((8,false)));
        assert_eq!(&m.0[64..80],&[0xa5;16]);
        assert_eq!(e.get_user(&mut m,16,510,8),Err(998));
        assert_eq!(e.get_user(&mut m,16,64,8),Ok((7,false)));
        assert_eq!(&m.0[64..80],&[67,0,58,0,92,0,84,0,101,0,109,0,112,0,0,0]);
        assert_eq!(e.set_user(&m,16,511),Err(998));
        assert_eq!(e.get(&w("TEMP")),Ok(w("C:\\Temp").as_slice()));
        m.copy_out(80,&[0,0]);
        assert_eq!(e.set_user(&m,16,80),Ok(1));
        assert_eq!(e.get_user(&mut m,16,64,1),Ok((0,true)));
        assert_eq!(e.set_user(&m,16,0),Ok(1));
        assert_eq!(e.get_user(&mut m,16,64,1),Err(203));
    }
}
