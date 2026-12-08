//! RTL8126 vendor firmware container and bounded action interpreter.
//! Original Rust implementation of the documented interoperability format.
//! No hardware backend is supplied here. Only authenticated, revision-matched
//! assets may eventually be passed to a device backend; checksum is not trust.
const HEADER:usize=45;
const MAX_BYTES:usize=256*1024;
const MAX_STEPS:usize=1_000_000;
const MAX_DELAY:u32=30_000;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Header,Checksum,Bounds,Opcode,Budget,Io}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Bank{Phy,Mac}
pub trait Bus{
    fn read(&mut self,bank:Bank,reg:u16)->Result<u16,Error>;
    fn write(&mut self,bank:Bank,reg:u16,data:u16)->Result<(),Error>;
    fn delay_ms(&mut self,ms:u16)->Result<(),Error>;
}
#[derive(Debug)]
pub struct Image<'a>{pub version:&'a[u8],code:&'a[u8]}
fn word(b:&[u8])->u32{u32::from_le_bytes(b.try_into().unwrap())}
impl<'a> Image<'a>{
    /// Restrict to versioned firmware containers with exact bounded action span.
    pub fn parse(b:&'a[u8])->Result<Self,Error>{
        if b.len()<HEADER||b.len()>MAX_BYTES||b[..4]!=[0;4]{return Err(Error::Header)}
        if b.iter().fold(0u8,|a,x|a.wrapping_add(*x))!=0{return Err(Error::Checksum)}
        let start=word(&b[36..40])as usize;let count=word(&b[40..44])as usize;
        if start<HEADER||count==0{return Err(Error::Bounds)}
        let end=start.checked_add(count.checked_mul(4).ok_or(Error::Bounds)?).ok_or(Error::Bounds)?;
        let code=b.get(start..end).ok_or(Error::Bounds)?;
        let version=&b[4..36];let n=version.iter().position(|x|*x==0).unwrap_or(32);
        if n==0||!version[..n].iter().all(|x|x.is_ascii_graphic()||*x==b' '){return Err(Error::Header)}
        for (i,chunk) in code.chunks_exact(4).enumerate(){
            let w=word(chunk);let reg=((w>>16)&0xfff)as usize;let value=w as u16;
            match w>>28{
                0|1|2|7|8|12|14=>{},
                3 if reg>0&&reg<=i=>{},
                4 if value<=1=>{},
                9 if i+2<count=>{},
                10|11|13 if i+1+reg<count=>{},
                _=>return Err(Error::Opcode)
            }
        }
        Ok(Self{version:&version[..n],code})
    }
    pub fn actions(&self)->usize{self.code.len()/4}
    /// Run against an explicitly supplied backend. Limit jumps, read count,
    /// total requested delay and work. Failure is terminal; no rollback claim.
    pub fn execute(&self,bus:&mut impl Bus)->Result<(),Error>{
        let mut bank=Bank::Phy;let mut pc=0usize;let mut accumulator=0u16;let mut reads=0u32;let mut delay=0u32;
        for _ in 0..MAX_STEPS{
            if pc==self.actions(){return Ok(())}
            let w=word(self.code.get(pc*4..pc*4+4).ok_or(Error::Bounds)?);
            if w==0{return Ok(())}
            let r=((w>>16)&0xfff)as u16;let v=w as u16;
            match w>>28{
                0=>{accumulator=bus.read(bank,r)?;reads=reads.checked_add(1).ok_or(Error::Budget)?;},
                1=>accumulator|=v,
                2=>accumulator&=v,
                3=>{pc=pc.checked_sub(usize::from(r)).ok_or(Error::Bounds)?;continue},
                4=>bank=if v==0{Bank::Phy}else{Bank::Mac},
                7=>reads=0,
                8=>bus.write(bank,r,v)?,
                9=>{if reads==u32::from(v){pc+=1}},
                10=>{if accumulator==v{pc+=usize::from(r)}},
                11=>{if accumulator!=v{pc+=usize::from(r)}},
                12=>bus.write(bank,r,accumulator)?,
                13=>pc+=usize::from(r),
                14=>{delay+=u32::from(v);if delay>MAX_DELAY{return Err(Error::Budget)}bus.delay_ms(v)?},
                _=>return Err(Error::Opcode)
            }
            pc+=1;
        }
        Err(Error::Budget)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    fn image(actions:&[u32])->Vec<u8>{
        let mut b=vec![0;HEADER];b[4..8].copy_from_slice(b"test");b[36..40].copy_from_slice(&(HEADER as u32).to_le_bytes());b[40..44].copy_from_slice(&(actions.len()as u32).to_le_bytes());
        for a in actions{b.extend(a.to_le_bytes())}b[44]=0u8.wrapping_sub(b.iter().fold(0u8,|a,x|a.wrapping_add(*x)));b
    }
    #[derive(Default)]
    struct Mock{writes:Vec<(Bank,u16,u16)>,delay:u32}
    impl Bus for Mock{
        fn read(&mut self,_:Bank,_:u16)->Result<u16,Error>{Ok(0x1234)}
        fn write(&mut self,b:Bank,r:u16,v:u16)->Result<(),Error>{self.writes.push((b,r,v));Ok(())}
        fn delay_ms(&mut self,ms:u16)->Result<(),Error>{self.delay+=u32::from(ms);Ok(())}
    }
    #[test]fn upstream_assets_if_requested(){
        let Some(dir)=std::env::var_os("SYSVOID_RTL8126_FIRMWARE")else{return};
        for name in ["rtl8126a-2.fw","rtl8126a-3.fw"]{
            let path=std::path::Path::new(&dir).join(name);
            let bytes=std::fs::read(path).unwrap();
            let image=Image::parse(&bytes).expect("upstream firmware format rejected");
            assert!(image.actions()>0);
            println!("Validated {}: {} actions",name,image.actions());
        }
    }
    #[test]fn execution(){
        let b=image(&[0x00010000,0x10000001,0xc0020000,0x40000001,0x80030042,0xe000000a,0]);
        let p=Image::parse(&b).unwrap();assert_eq!(p.version,b"test");let mut m=Mock::default();p.execute(&mut m).unwrap();
        assert_eq!(m.writes,[(Bank::Phy,2,0x1235),(Bank::Mac,3,0x42)]);assert_eq!(m.delay,10);
    }
    #[test]fn malformed_and_budget(){
        for a in [0x50000000,0x30010000,0x40000002,0xd0050000]{assert!(Image::parse(&image(&[a,0])).is_err())}
        let mut b=image(&[0]);b[44]^=1;assert_eq!(Image::parse(&b).unwrap_err(),Error::Checksum);
        let b=image(&[0xe000ffff,0]);assert_eq!(Image::parse(&b).unwrap().execute(&mut Mock::default()),Err(Error::Budget));
        let b=image(&[0x10000001,0x30010000,0]);assert_eq!(Image::parse(&b).unwrap().execute(&mut Mock::default()),Err(Error::Budget));
    }
}
