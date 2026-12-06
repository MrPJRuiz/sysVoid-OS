//! Structural inspection of bounded DirectX containers. Not a DXIL validator,
//! signature verifier, LLVM bitcode reader, compiler or executable shader.
pub const MAX:usize=4096;
const PARTS:usize=32;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Metadata{
    pub kind:u16,pub shader_model:u8,pub dxil_version:u16,
    pub bitcode_offset:u32,pub bitcode_size:u32,pub root_signature:bool,
}
impl Metadata{
    pub fn encode(self)->[u8;24]{
        let words=[u32::from(self.kind),u32::from(self.shader_model),u32::from(self.dxil_version),self.bitcode_offset,self.bitcode_size,u32::from(self.root_signature)];
        let mut out=[0;24];for (i,v) in words.into_iter().enumerate(){out[4*i..4*i+4].copy_from_slice(&v.to_le_bytes());}out
    }
}
fn u32_at(b:&[u8],at:usize)->Option<u32>{Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?))}
pub fn inspect(b:&[u8])->Option<Metadata>{
    if !(32..=MAX).contains(&b.len())||b.get(..4)?!=b"DXBC"||u32_at(b,20)?!=1||u32_at(b,24)?as usize!=b.len(){return None;}
    let count=u32_at(b,28)?as usize;if !(1..=PARTS).contains(&count){return None;}
    let header=32+count*4;if header>b.len(){return None;}
    let mut ranges=[(0usize,0usize);PARTS];let mut program=None;let mut root=false;
    for i in 0..count{
        let at=u32_at(b,32+i*4)?as usize;
        // This experimental subset deliberately requires aligned part headers.
        if at<header||at%4!=0{return None;}
        let start=at.checked_add(8)?;
        let size=u32_at(b,at.checked_add(4)?)?as usize;
        let end=start.checked_add(size)?;
        if end>b.len()||ranges[..i].iter().any(|&(a,z)|at<z&&a<end){return None;}
        ranges[i]=(at,end);
        match b.get(at..at+4)?{
            b"DXIL"=>{
                if program.is_some()||size<28{return None;}
                let p=b.get(start..end)?;
                let v=u32_at(p,0)?;
                let model=v as u8;let kind=(v>>16)as u16;
                // Restrict to classical graphics/compute shader stages and
                // recognized SM 6.x / DXIL 1.x headers; not feature support.
                if v&0xff00!=0||kind>5||model>>4!=6||model&15>9{return None;}
                if (u32_at(p,4)?as usize).checked_mul(4)?!=size||p.get(8..12)?!=b"DXIL"{return None;}
                let version=u32_at(p,12)?;
                if version>>16!=0||version>>8!=1||version&255>9{return None;}
                let offset=u32_at(p,16)?as usize;
                let len=u32_at(p,20)?as usize;
                let first=8usize.checked_add(offset)?;
                if offset<16||offset%4!=0||len<4||first.checked_add(len)?>size{return None;}
                if p.get(first..first+4)?!=b"BC\xc0\xde"{return None;}
                program=Some(Metadata{kind,shader_model:model,dxil_version:version as u16,bitcode_offset:(start+first)as u32,bitcode_size:len as u32,root_signature:false});
            }
            b"RTS0"=>{if root||size==0{return None;}root=true;}
            // No interpretation of arbitrary metadata, digests, or signatures.
            b"SHDR"|b"SHEX"=>return None,
            _=>{}
        }
    }
    let mut p=program?;p.root_signature=root;Some(p)
}
#[cfg(test)]
mod tests{
    use super::*;
    fn put(b:&mut[u8],at:usize,v:u32){b[at..at+4].copy_from_slice(&v.to_le_bytes());}
    fn fixture()->[u8;88]{
        let mut b=[0;88];b[..4].copy_from_slice(b"DXBC");
        put(&mut b,20,1);put(&mut b,24,88);put(&mut b,28,2);put(&mut b,32,40);put(&mut b,36,76);
        b[40..44].copy_from_slice(b"DXIL");put(&mut b,44,28);put(&mut b,48,0x00010060);put(&mut b,52,7);
        b[56..60].copy_from_slice(b"DXIL");put(&mut b,60,0x100);put(&mut b,64,16);put(&mut b,68,4);
        b[72..76].copy_from_slice(b"BC\xc0\xde");b[76..80].copy_from_slice(b"RTS0");put(&mut b,80,4);
        b
    }
    #[test]fn bounded_inspection_and_malformed_parts(){
        let b=fixture();assert_eq!(inspect(&b),Some(Metadata{kind:1,shader_model:0x60,dxil_version:0x100,bitcode_offset:72,bitcode_size:4,root_signature:true}));
        for n in 0..b.len(){assert!(inspect(&b[..n]).is_none());}
        for (at,value) in [(20,2),(24,87),(28,33),(32,36),(36,40),(36,72),(44,u32::MAX),(48,0x00060060),(52,6),(60,0x200),(64,12),(68,8),(80,0)]{
            let mut corrupt=b;put(&mut corrupt,at,value);assert!(inspect(&corrupt).is_none(),"offset {at}");
        }
        let mut bad=b;bad[72]=0;assert!(inspect(&bad).is_none());
        let mut bad=b;bad[76..80].copy_from_slice(b"DXIL");assert!(inspect(&bad).is_none());
    }
}
