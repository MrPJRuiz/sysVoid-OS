//! Bounded, allocation-free structural inspection of DirectX shader containers.
//! Recognition is not authentication, semantic validation, or execution.
//! Public format reference: DirectXShaderCompiler/include/dxc/DxilContainer/DxilContainer.h
//! and DirectXShaderCompiler/docs/DXIL.rst. Independently implemented in Rust.

pub const MAX_BYTES:usize=1024*1024;
pub const MAX_PARTS:usize=32;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Length,Magic,Version,Count,Offset,Overlap,Duplicate,Program,MissingProgram,Bitcode}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Encoding{Dxil,LegacyTokens}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Program<'a>{pub encoding:Encoding,pub stage:u16,pub major:u8,pub minor:u8,pub payload:&'a[u8]}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Part<'a>{pub kind:[u8;4],pub data:&'a[u8]}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Span{kind:[u8;4],start:usize,end:usize}
const EMPTY:Span=Span{kind:[0;4],start:0,end:0};
pub struct Container<'a>{bytes:&'a[u8],parts:[Span;MAX_PARTS],count:usize}
fn word(bytes:&[u8],at:usize)->Option<u32>{Some(u32::from_le_bytes(bytes.get(at..at.checked_add(4)?)?.try_into().ok()?))}
impl<'a> Container<'a>{
    pub fn parse(bytes:&'a[u8])->Result<Self,Error>{
        if !(32..=MAX_BYTES).contains(&bytes.len()){return Err(Error::Length);}
        if &bytes[..4]!=b"DXBC"{return Err(Error::Magic);}
        if word(bytes,20)!=Some(1){return Err(Error::Version);}
        if word(bytes,24)!=Some(bytes.len()as u32){return Err(Error::Length);}
        let count=word(bytes,28).ok_or(Error::Count)? as usize;
        if !(1..=MAX_PARTS).contains(&count){return Err(Error::Count);}
        let table_end=32+4*count;
        if table_end>bytes.len(){return Err(Error::Length);}
        let mut parts=[EMPTY;MAX_PARTS];
        for i in 0..count{
            let start=word(bytes,32+4*i).ok_or(Error::Offset)? as usize;
            if start<table_end||start%4!=0{return Err(Error::Offset);}
            let header_end=start.checked_add(8).ok_or(Error::Offset)?;
            let kind=bytes.get(start..start.checked_add(4).ok_or(Error::Offset)?).ok_or(Error::Offset)?.try_into().unwrap();
            let size=word(bytes,start+4).ok_or(Error::Offset)? as usize;
            let end=header_end.checked_add(size).ok_or(Error::Offset)?;
            if end>bytes.len(){return Err(Error::Offset);}
            for p in &parts[..i]{
                if start<p.end&&p.start<end{return Err(Error::Overlap);}
                if kind==p.kind{return Err(Error::Duplicate);}
            }
            parts[i]=Span{kind,start,end};
        }
        Ok(Self{bytes,parts,count})
    }
    pub fn parts(&self)->impl Iterator<Item=Part<'a>>+'_{
        self.parts[..self.count].iter().map(|s|Part{kind:s.kind,data:&self.bytes[s.start+8..s.end]})
    }
    pub fn program(&self)->Result<Program<'a>,Error>{
        let mut found=None;
        for part in self.parts(){
            let encoding=match &part.kind{b"DXIL"=>Encoding::Dxil,b"SHDR"|b"SHEX"=>Encoding::LegacyTokens,_=>continue};
            if found.is_some(){return Err(Error::Duplicate);}
            let b=part.data;
            let version=word(b,0).ok_or(Error::Program)?;
            let words=word(b,4).ok_or(Error::Program)? as usize;
            if words.checked_mul(4)!=Some(b.len())||version&0xff00!=0{return Err(Error::Program);}
            let stage=(version>>16)as u16;
            let major=((version>>4)&15)as u8;let minor=(version&15)as u8;
            let payload=match encoding{
                Encoding::Dxil=>{
                    if major!=6||b.get(8..12)!=Some(b"DXIL"){return Err(Error::Program);}
                    let offset=word(b,16).ok_or(Error::Bitcode)? as usize;
                    let len=word(b,20).ok_or(Error::Bitcode)? as usize;
                    if offset<16||offset%4!=0||len<4{return Err(Error::Bitcode);}
                    let start=8usize.checked_add(offset).ok_or(Error::Bitcode)?;
                    let end=start.checked_add(len).ok_or(Error::Bitcode)?;
                    let p=b.get(start..end).ok_or(Error::Bitcode)?;
                    if !p.starts_with(b"BC\xc0\xde"){return Err(Error::Bitcode);}
                    p
                }
                Encoding::LegacyTokens=>{
                    if !matches!(major,4|5)||words<3{return Err(Error::Program);}
                    &b[8..]
                }
            };
            found=Some(Program{encoding,stage,major,minor,payload});
        }
        found.ok_or(Error::MissingProgram)
    }
}
// Synthetic structural probe, deliberately not executable LLVM bitcode.
pub fn qualification()->bool{
    let mut b=[0u8;72];b[..4].copy_from_slice(b"DXBC");
    for (at,value) in [(20,1u32),(24,72),(28,1),(32,36),(40,28),(44,0x10060),(48,7),(56,0x100),(60,16),(64,4)]{
        b[at..at+4].copy_from_slice(&value.to_le_bytes());
    }
    b[36..40].copy_from_slice(b"DXIL");b[52..56].copy_from_slice(b"DXIL");b[68..72].copy_from_slice(b"BC\xc0\xde");
    let Ok(c)=Container::parse(&b)else{return false;};
    if c.parts().count()!=1||!c.program().is_ok_and(|p|p.encoding==Encoding::Dxil&&p.stage==1&&p.major==6&&p.payload.len()==4){return false;}
    b[64..68].copy_from_slice(&u32::MAX.to_le_bytes());
    Container::parse(&b).is_ok_and(|c|c.program()==Err(Error::Bitcode))
}
#[cfg(test)]
mod tests{
    use super::*;
    fn put(b:&mut[u8],at:usize,v:u32){b[at..at+4].copy_from_slice(&v.to_le_bytes());}
    fn fixture()->[u8;84]{
        let mut b=[0;84];b[..4].copy_from_slice(b"DXBC");
        put(&mut b,20,1);put(&mut b,24,84);put(&mut b,28,2);
        put(&mut b,32,40);put(&mut b,36,76);
        b[40..44].copy_from_slice(b"DXIL");put(&mut b,44,28);
        put(&mut b,48,0x10060);put(&mut b,52,7);b[56..60].copy_from_slice(b"DXIL");
        put(&mut b,60,0x100);put(&mut b,64,16);put(&mut b,68,4);b[72..76].copy_from_slice(b"BC\xc0\xde");
        b[76..80].copy_from_slice(b"TEST");b
    }
    #[test]fn native_structural_probe(){assert!(qualification());}
    #[test]fn inspect_without_claiming_executable(){
        let b=fixture();let c=Container::parse(&b).unwrap();
        assert_eq!(c.parts().count(),2);
        assert_eq!(c.program(),Ok(Program{encoding:Encoding::Dxil,stage:1,major:6,minor:0,payload:b"BC\xc0\xde"}));
        let mut swapped=b;put(&mut swapped,32,76);put(&mut swapped,36,40);
        assert_eq!(Container::parse(&swapped).unwrap().program(),c.program());
    }
    #[test]fn rejects_truncations_and_corrupt_ranges(){
        let b=fixture();for n in 0..b.len(){assert!(Container::parse(&b[..n]).is_err());}
        for (at,v) in [(20,2),(24,83),(28,0),(28,33),(32,0),(32,41),(32,u32::MAX),(36,40),(36,44),(44,u32::MAX),(80,1)]{
            let mut x=b;put(&mut x,at,v);assert!(Container::parse(&x).is_err(),"offset {at} value {v}");
        }
        let mut x=b;x[76..80].copy_from_slice(b"DXIL");assert!(matches!(Container::parse(&x),Err(Error::Duplicate)));
    }
    #[test]fn rejects_bad_program_headers_and_bitcode(){
        for (at,v) in [(48,0x50),(48,0xff60),(52,6),(52,u32::MAX),(56,0),(64,12),(64,u32::MAX),(68,3),(68,u32::MAX),(72,0)]{
            let mut x=fixture();put(&mut x,at,v);assert!(Container::parse(&x).unwrap().program().is_err(),"offset {at} value {v}");
        }
        let mut x=fixture();x[40..44].copy_from_slice(b"INFO");assert_eq!(Container::parse(&x).unwrap().program(),Err(Error::MissingProgram));
    }
    #[test]fn legacy_tokens_are_distinguished_from_dxil(){
        let mut b=[0;56];b[..4].copy_from_slice(b"DXBC");
        put(&mut b,20,1);put(&mut b,24,56);put(&mut b,28,1);put(&mut b,32,36);
        b[36..40].copy_from_slice(b"SHEX");put(&mut b,40,12);put(&mut b,44,0x50);put(&mut b,48,3);
        let p=Container::parse(&b).unwrap().program().unwrap();
        assert_eq!((p.encoding,p.stage,p.major,p.minor),(Encoding::LegacyTokens,0,5,0));
    }
}
