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
/// One descriptor table, one SRV at t0/space0, no samplers.
/// Version 1.1 requires explicit volatile descriptors and data.
/// This is structural layout validation, not a descriptor binding.
/// Reference: https://llvm.org/docs/DirectX/DXContainer.html#root-signature-rts0-part
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct SrvRootTable{pub version:u32,pub pixel_only:bool}
pub fn single_srv_root_table(bytes:&[u8])->Option<SrvRootTable>{
    let (table,sampler)=srv_root_layout(bytes,false)?;
    if sampler.is_some(){return None;}Some(table)
}
/// Mip-zero clamp sampling via one immutable s0/space0 static sampler.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum StaticFilter{Point,Linear}
pub fn single_srv_static_sampler(bytes:&[u8])->Option<(SrvRootTable,StaticFilter)>{
    let (table,sampler)=srv_root_layout(bytes,true)?;let sampler=sampler?;
    if sampler.address!=[3;3]||sampler.border!=0{return None;}
    Some((table,sampler.filter))
}
/// Parsed immutable sampler policy. Numeric fields retain the D3D12
/// serialized enums, independent of the shader execution module.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct StaticSamplerPolicy{pub filter:StaticFilter,pub address:[u32;3],pub border:u32}
pub fn single_srv_addressed_sampler(bytes:&[u8])->Option<(SrvRootTable,StaticSamplerPolicy)>{
    let (table,sampler)=srv_root_layout(bytes,true)?;Some((table,sampler?))
}
fn srv_root_layout(bytes:&[u8],with_sampler:bool)->Option<(SrvRootTable,Option<StaticSamplerPolicy>)>{
    let container=Container::parse(bytes).ok()?;
    let mut parts=container.parts();
    let part=parts.next()?;
    if part.kind!=*b"RTS0"||parts.next().is_some(){return None;}
    let w=|i|word(part.data,i);
    let version=w(0)?;
    let end=match version{1=>64,2=>68,_=>return None};
    let total=end+if with_sampler{52}else{0};
    if part.data.len()!=total||bytes.len()!=44+total||w(4)?!=1||w(8)?!=24||w(20)?!=1{return None;}
    if with_sampler{if w(12)?!=1||w(16)?!=end as u32{return None;}}
    else if w(12)?!=0||w(16)?!=0&&w(16)?!=end as u32{return None;}
    // Canonical contiguous parameter header, descriptor-table header, range.
    let visibility=w(28)?;
    if w(24)?!=0||!matches!(visibility,0|5)||w(32)?!=36||
        w(36)?!=1||w(40)?!=44{return None;}
    if w(44)?!=0||w(48)?!=1||w(52)?!=0||w(56)?!=0{return None;}
    let offset=if version==1{w(60)?}else{
        if w(60)?!=3{return None;} // DESCRIPTORS_VOLATILE | DATA_VOLATILE
        w(64)?
    };
    if !matches!(offset,0|u32::MAX){return None;}
    let sampler=if with_sampler{
        // Serialized D3D12_STATIC_SAMPLER_DESC: thirteen little-endian words.
        // Accept point/all-linear and the four ordinary addressing modes.
        // No bias, comparison, anisotropy, or additional mip levels.
        let a=|i:usize|w(end+4*i);
        let filter=match a(0)?{0=>StaticFilter::Point,0x15=>StaticFilter::Linear,_=>return None};
        let address=[a(1)?,a(2)?,a(3)?];let border=a(7)?;
        if address.iter().any(|v|!(1..=4).contains(v))||a(4)?!=0||a(5)?!=1||a(6)?!=8||border>2||
            a(8)?!=0||a(9)?!=0||a(10)?!=0||a(11)?!=0||!matches!(a(12)?,0|5){return None;}
        Some(StaticSamplerPolicy{filter,address,border})
    }else{None};
    Some((SrvRootTable{version,pixel_only:visibility==5},sampler))
}
/// Two descriptor tables: t0 SRV at parameter 0 and s0 sampler at
/// parameter 1. No static samplers or additional ranges. Root 1.1 uses
/// volatile descriptors; only the SRV permits DATA_VOLATILE.
pub fn srv_dynamic_sampler_tables(bytes:&[u8])->Option<u32>{
    let container=Container::parse(bytes).ok()?;
    let mut parts=container.parts();let part=parts.next()?;
    if part.kind!=*b"RTS0"||parts.next().is_some(){return None;}
    let w=|i|word(part.data,i);let version=w(0)?;
    let range_size=match version{1=>20,2=>24,_=>return None};
    let end=64+2*range_size;
    if part.data.len()!=end||bytes.len()!=44+end||w(4)?!=2||w(8)?!=24||
        w(12)?!=0||!matches!(w(16)?,0)&&w(16)?!=end as u32||w(20)?!=1{return None;}
    // DXC writes both parameter headers first, then each table and range.
    let first=48;let second=first+8+range_size;
    for (parameter,table,kind,flags) in [(24,first,0,3),(36,second,3,1)]{
        if w(parameter)?!=0||!matches!(w(parameter+4)?,0|5)||w(parameter+8)?!=table as u32||
            w(table)?!=1||w(table+4)?!=(table+8)as u32{return None;}
        let range=table+8;
        if w(range)?!=kind||w(range+4)?!=1||w(range+8)?!=0||w(range+12)?!=0{return None;}
        let offset=if version==2{if w(range+16)?!=flags{return None;}w(range+20)?}else{w(range+16)?};
        if !matches!(offset,0|u32::MAX){return None;}
    }
    Some(version)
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
    fn srv_root_fixture(version:u32)->([u8;112],usize){
        let mut b=[0u8;112];let len=if version==1{108}else{112};
        b[..4].copy_from_slice(b"DXBC");b[36..40].copy_from_slice(b"RTS0");
        for (at,v) in [(20,1),(24,len as u32),(28,1),(32,36),(40,(len-44)as u32),
            (44,version),(48,1),(52,24),(56,0),(60,(len-44)as u32),(64,1),
            (68,0),(72,5),(76,36),(80,1),(84,44),(88,0),(92,1),(96,0),(100,0)]{put(&mut b,at,v);}
        if version==2{put(&mut b,104,3);put(&mut b,108,u32::MAX);}else{put(&mut b,104,u32::MAX);}
        (b,len)
    }
    #[test]fn single_srv_root_table_is_bounded_and_exact(){
        for version in [1,2]{
            let (b,len)=srv_root_fixture(version);
            assert_eq!(single_srv_root_table(&b[..len]),Some(SrvRootTable{version,pixel_only:true}));
            for n in 0..len{assert!(single_srv_root_table(&b[..n]).is_none());}
            for (at,v) in [(44,3),(48,2),(52,28),(56,1),(60,32),(64,0),(68,2),(72,1),(76,40),(80,2),(84,48),(88,1),(92,2),(96,1),(100,1),(104,4)]{
                let mut bad=b;put(&mut bad,at,v);
                assert!(single_srv_root_table(&bad[..len]).is_none(),"at {at}, value {v}, version {version}");
            }
            let mut all=b;put(&mut all,72,0);put(&mut all,len-4,0);
            assert_eq!(single_srv_root_table(&all[..len]),Some(SrvRootTable{version,pixel_only:false}));
            if version==2{let mut bad=b;put(&mut bad,108,1);assert!(single_srv_root_table(&bad[..len]).is_none());}
        }
    }
    #[test]fn static_sampler_layout_is_exact_and_isolated_from_unsampled_path(){
        for version in [1,2]{
            let (root,len)=srv_root_fixture(version);
            let mut b=[0u8;164];let total=len+52;b[..len].copy_from_slice(&root[..len]);
            put(&mut b,24,total as u32);put(&mut b,40,(total-44)as u32);put(&mut b,56,1);
            for (i,v) in [0,3,3,3,0,1,8,0,0,0,0,0,5].into_iter().enumerate(){put(&mut b,len+4*i,v);}
            let table=SrvRootTable{version,pixel_only:true};
            assert_eq!(single_srv_static_sampler(&b[..total]),Some((table,StaticFilter::Point)));
            assert!(single_srv_root_table(&b[..total]).is_none());
            for n in 0..total{assert!(single_srv_static_sampler(&b[..n]).is_none());}
            put(&mut b,len,0x15);
            assert_eq!(single_srv_static_sampler(&b[..total]),Some((table,StaticFilter::Linear)));
            for (i,v) in [(0,0x55),(1,1),(2,4),(3,2),(4,0x3f800000),(5,2),(6,1),(7,1),
                (8,0x3f800000),(9,0x3f800000),(10,1),(11,1),(12,1)]{
                let mut bad=b;put(&mut bad,len+4*i,v);
                assert!(single_srv_static_sampler(&bad[..total]).is_none(),"sampler field {i}");
            }
            for u in 1..=4{for v in 1..=4{for border in 0..=2{
                let mut addressed=b;put(&mut addressed,len+4,u);put(&mut addressed,len+8,v);put(&mut addressed,len+28,border);
                assert_eq!(single_srv_addressed_sampler(&addressed[..total]),Some((table,StaticSamplerPolicy{filter:StaticFilter::Linear,address:[u,v,3],border})));
                assert_eq!(single_srv_static_sampler(&addressed[..total]).is_some(),u==3&&v==3&&border==0);
            }}}
            for (i,v) in [(0,0x55),(1,0),(2,5),(3,u32::MAX),(4,1),(5,2),(6,1),(7,3),(8,1),(9,1),(10,1),(11,1),(12,1)]{
                let mut bad=b;put(&mut bad,len+4*i,v);assert!(single_srv_addressed_sampler(&bad[..total]).is_none());
            }
            for n in 0..total{assert!(single_srv_addressed_sampler(&b[..n]).is_none());}
            let mut bad=b;put(&mut bad,60,24);assert!(single_srv_static_sampler(&bad[..total]).is_none());
            put(&mut b,len+48,0);assert_eq!(single_srv_static_sampler(&b[..total]),Some((table,StaticFilter::Linear)));
        }
    }
    #[test]fn dynamic_sampler_tables_are_bounded_and_disjoint(){
        for version in [1u32,2]{
            let range=if version==1{20}else{24};let end=64+2*range;let len=end+44;
            let mut b=[0u8;156];b[..4].copy_from_slice(b"DXBC");b[36..40].copy_from_slice(b"RTS0");
            for (at,v) in [(20,1),(24,len as u32),(28,1),(32,36),(40,end as u32)]{put(&mut b,at,v);}
            for (at,v) in [(0,version),(4,2),(8,24),(12,0),(16,end as u32),(20,1)]{put(&mut b,44+at,v);}
            for (parameter,table,kind,flags) in [(24,48,0,3),(36,56+range,3,1)]{
                for (at,v) in [(parameter,0),(parameter+4,5),(parameter+8,table as u32),(table,1),(table+4,(table+8)as u32),
                    (table+8,kind),(table+12,1),(table+16,0),(table+20,0)]{put(&mut b,44+at,v);}
                if version==2{put(&mut b,44+table+24,flags);}
                put(&mut b,44+table+8+range-4,u32::MAX);
            }
            assert_eq!(srv_dynamic_sampler_tables(&b[..len]),Some(version));
            assert!(single_srv_root_table(&b[..len]).is_none());assert!(single_srv_static_sampler(&b[..len]).is_none());
            for n in 0..len{assert!(srv_dynamic_sampler_tables(&b[..n]).is_none());}
            for (at,v) in [(4,1),(8,25),(12,1),(16,24),(20,0),(24,1),(28,1),(32,49),(36,1),(40,1),(44,48),
                (48,2),(52,48),(56,3),(60,2),(64,1),(68,1),(56+range,2),(64+range,0)]{
                let mut bad=b;put(&mut bad,44+at,v);assert!(srv_dynamic_sampler_tables(&bad[..len]).is_none(),"field {at} version {version}");
            }
        }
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
