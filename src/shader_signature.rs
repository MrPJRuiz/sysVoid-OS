//! Bounded structural inspection of SM6 ISG1/OSG1 signature parts.
//! Public wire format: Microsoft DirectXShaderCompiler DxilContainer.h.
//! Does not validate DXIL metadata, authentication or execution semantics.
use crate::shader_container::{Container,Encoding};
const MAX_PARAMETERS:usize=32;
const MAX_NAME:usize=64;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Header,Count,Range,Name,Mask,Type,Stream,Duplicate,Stage,Missing,Unsupported}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Element<'a>{pub name:&'a str,pub index:u32,pub system:u32,pub component:u32,pub register:u32,pub mask:u8,pub usage:u8,pub stream:u32,pub precision:u32}
const EMPTY:Element<'static>=Element{name:"",index:0,system:0,component:0,register:0,mask:0,usage:0,stream:0,precision:0};
pub struct Signature<'a>{elements:[Element<'a>;MAX_PARAMETERS],count:usize}
fn word(b:&[u8],at:usize)->Result<u32,Error>{Ok(u32::from_le_bytes(b.get(at..at+4).ok_or(Error::Range)?.try_into().unwrap()))}
impl<'a> Signature<'a>{
    pub fn parse(b:&'a[u8])->Result<Self,Error>{
        if b.len()<8{return Err(Error::Header);}
        let count=word(b,0)? as usize;let start=word(b,4)? as usize;
        if count>MAX_PARAMETERS{return Err(Error::Count);}
        if start<8||start%4!=0{return Err(Error::Range);}
        let end=start.checked_add(32*count).ok_or(Error::Range)?;
        if end>b.len(){return Err(Error::Range);}
        let mut elements=[EMPTY;MAX_PARAMETERS];
        for i in 0..count{
            let at=start+32*i;
            let stream=word(b,at)?;let offset=word(b,at+4)? as usize;
            let index=word(b,at+8)?;let system=word(b,at+12)?;let component=word(b,at+16)?;
            let register=word(b,at+20)?;let mask=b[at+24];let usage=b[at+25];let precision=word(b,at+28)?;
            if stream>3||i>0&&stream<elements[i-1].stream{return Err(Error::Stream);}
            if offset<end||offset>=b.len(){return Err(Error::Name);}
            let name_bytes=&b[offset..];let n=name_bytes.iter().take(MAX_NAME+1).position(|&c|c==0).ok_or(Error::Name)?;
            if n==0||!name_bytes[..n].iter().all(|c|c.is_ascii_alphanumeric()||*c==b'_'){return Err(Error::Name);}
            let name=core::str::from_utf8(&name_bytes[..n]).map_err(|_|Error::Name)?;
            if !matches!(system,0..=16|23..=25|64..=70)||!matches!(component,1..=9)||!matches!(precision,0|1|2|4|5|0xf0|0xf1){return Err(Error::Type);}
            if mask==0||mask&0xf0!=0||usage&0xf0!=0||b[at+26]!=0||b[at+27]!=0{return Err(Error::Mask);}
            // Unallocated special system values may use the sentinel register.
            if register>31&&register!=u32::MAX{return Err(Error::Range);}
            for other in &elements[..i]{
                if other.stream==stream&&(other.index==index&&other.name.eq_ignore_ascii_case(name)||
                    register!=u32::MAX&&other.register==register&&other.mask&mask!=0){return Err(Error::Duplicate);}
            }
            elements[i]=Element{name,index,system,component,register,mask,usage,stream,precision};
        }
        Ok(Self{elements,count})
    }
    pub fn elements(&self)->&[Element<'a>]{&self.elements[..self.count]}
}
pub struct StageSignatures<'a>{pub stage:u16,pub input:Signature<'a>,pub output:Signature<'a>}
impl<'a> StageSignatures<'a>{
    pub fn inspect(container:&Container<'a>)->Result<Self,Error>{
        let p=container.program().map_err(|_|Error::Header)?;
        if p.encoding!=Encoding::Dxil||!matches!(p.stage,0|1){return Err(Error::Stage);}
        let mut input=None;let mut output=None;
        for part in container.parts(){
            match &part.kind{
                b"ISG1"=>input=Some(Signature::parse(part.data)?),
                b"OSG1"=>output=Some(Signature::parse(part.data)?),
                b"ISGN"|b"OSGN"|b"OSG5"|b"PSG1"|b"PCSG"=>return Err(Error::Unsupported),
                _=>{}
            }
        }
        Ok(Self{stage:p.stage,input:input.ok_or(Error::Missing)?,output:output.ok_or(Error::Missing)?})
    }
    /// Deliberately narrow first linkage policy, not a full D3D12 validator:
    /// only full-width f32 registers and a single stage-appropriate output.
    pub fn simple_float4(&self)->Result<(),Error>{
        let valid=|e:&Element<'_>|e.component==3&&e.mask==15&&e.stream==0&&e.precision==0&&e.register<32;
        if self.input.elements().len()>2||!self.input.elements().iter().all(valid){return Err(Error::Unsupported);}
        let [out]=self.output.elements()else{return Err(Error::Unsupported);};
        if !valid(out)||out.index!=0||out.register!=0{return Err(Error::Unsupported);}
        if self.stage==1&&out.system==1&&out.name.eq_ignore_ascii_case("SV_Position")||
            self.stage==0&&out.system==64&&out.name.eq_ignore_ascii_case("SV_Target"){Ok(())}else{Err(Error::Stage)}
    }
    /// Match the pixel input rows by semantic, index, type and mask, not
    /// by register number; interpolation and metadata are intentionally absent.
    pub fn link_simple(vertex:&Self,pixel:&Self)->Result<(),Error>{
        if vertex.stage!=1||pixel.stage!=0{return Err(Error::Stage);}
        vertex.simple_float4()?;pixel.simple_float4()?;
        for input in pixel.input.elements(){
            if !vertex.output.elements().iter().any(|out|out.name.eq_ignore_ascii_case(input.name)&&out.index==input.index&&out.system==input.system&&out.component==input.component&&out.mask&input.mask==input.mask){return Err(Error::Unsupported);}
        }
        Ok(())
    }
}
fn put(b:&mut[u8],at:usize,value:u32){b[at..at+4].copy_from_slice(&value.to_le_bytes());}
fn fixture(name:&[u8],system:u32)->[u8;64]{
    let mut b=[0u8;64];put(&mut b,0,1);put(&mut b,4,8);put(&mut b,12,40);put(&mut b,20,system);put(&mut b,24,3);b[32]=15;
    b[40..40+name.len()].copy_from_slice(name);b
}
pub fn qualification()->bool{
    let a=fixture(b"SV_Position",1);let b=fixture(b"SV_Target",64);
    let Ok(v)=Signature::parse(&a)else{return false;};let Ok(p)=Signature::parse(&b)else{return false;};
    let vertex=StageSignatures{stage:1,input:Signature{elements:[EMPTY;MAX_PARAMETERS],count:0},output:v};
    let pixel=StageSignatures{stage:0,input:Signature::parse(&a).unwrap(),output:p};
    if StageSignatures::link_simple(&vertex,&pixel).is_err(){return false;}
    let mut invalid=a;put(&mut invalid,12,8);Signature::parse(&invalid).is_err()
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn native_signature_probe(){assert!(qualification());}
    #[test]fn bounds_and_fields(){
        let b=fixture(b"SV_Position",1);
        for n in 0..52{assert!(Signature::parse(&b[..n]).is_err());}
        for (at,value) in [(0,33),(4,4),(4,u32::MAX),(8,4),(12,8),(12,64),(20,17),(24,10),(28,32),(36,3)]{
            let mut bad=b;put(&mut bad,at,value);assert!(Signature::parse(&bad).is_err(),"{at} {value}");
        }
        let mut bad=b;bad[32]=0;assert!(Signature::parse(&bad).is_err());
        let mut bad=b;bad[40..].fill(b'X');assert!(Signature::parse(&bad).is_err());
    }
    #[test]fn duplicate_and_overlap_rejection(){
        let b=fixture(b"SV_Position",1);let mut x=[0u8;96];put(&mut x,0,2);put(&mut x,4,8);
        x[8..40].copy_from_slice(&b[8..40]);x[40..72].copy_from_slice(&b[8..40]);put(&mut x,12,72);put(&mut x,44,72);x[72..83].copy_from_slice(b"SV_Position");
        assert!(matches!(Signature::parse(&x),Err(Error::Duplicate)));
        put(&mut x,48,1);assert!(matches!(Signature::parse(&x),Err(Error::Duplicate)));
        put(&mut x,60,1);assert_eq!(Signature::parse(&x).unwrap().elements().len(),2);
    }
}
