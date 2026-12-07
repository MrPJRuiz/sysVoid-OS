//! Bounded type descriptors and function signature references for LLVM bitcode.
//! Structural resolution only: no layout, value-ID, or execution guarantees.
use crate::shader_bitstream::{self,Event,Record};
const TYPES:usize=512;
const MEMBERS:usize=32;
const FUNCTIONS:usize=256;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Stream(shader_bitstream::Error),Shape,Limit,UnknownType,Reference,Signature}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Kind{Void,Integer(u32),Float(u16),OtherScalar,Pointer{address_space:u32,opaque:bool},Array(u64),Vector{lanes:u32,scalable:bool},Struct{packed:bool},Function{variadic:bool},Opaque}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Type{pub kind:Kind,refs:[u16;MEMBERS],count:usize}
impl Type{const EMPTY:Self=Self{kind:Kind::Opaque,refs:[0;MEMBERS],count:0};pub fn references(&self)->&[u16]{&self.refs[..self.count]}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Function{pub type_id:u16,pub declaration:bool,pub calling_convention:u32}
const EMPTY_FUNCTION:Function=Function{type_id:0,declaration:false,calling_convention:0};
pub struct Table{types:[Type;TYPES],count:usize,functions:[Function;FUNCTIONS],function_count:usize}
impl Table{
    pub fn types(&self)->&[Type]{&self.types[..self.count]}
    pub fn functions(&self)->&[Function]{&self.functions[..self.function_count]}
    pub fn get(&self,id:u16)->Option<&Type>{self.types().get(id as usize)}
    pub fn signature(&self,f:Function)->Option<&Type>{
        let t=self.get(f.type_id)?;
        let t=match t.kind{Kind::Pointer{opaque:false,..}=>self.get(*t.references().first()?)?,_=>t};
        matches!(t.kind,Kind::Function{..}).then_some(t)
    }
}
fn u32v(v:u64)->Result<u32,Error>{u32::try_from(v).map_err(|_|Error::Limit)}
fn boolean(v:u64)->Result<bool,Error>{match v{0=>Ok(false),1=>Ok(true),_=>Err(Error::Shape)}}
fn index(v:u64)->Result<u16,Error>{if v<TYPES as u64{Ok(v as u16)}else{Err(Error::Reference)}}
fn descriptor(code:u64,a:&[u64])->Result<Type,Error>{
    let mut t=Type::EMPTY;
    let (kind,refs): (Kind,&[u64])=match(code,a){
        (2,[]) => (Kind::Void,&[]),
        (7,[n]) if *n>0 => (Kind::Integer(u32v(*n)?),&[]),
        (3,[]) => (Kind::Float(32),&[]),(4,[]) => (Kind::Float(64),&[]),
        (10|26,[]) => (Kind::Float(16),&[]),(13,[]) => (Kind::Float(80),&[]),
        (14|15,[]) => (Kind::Float(128),&[]),
        (5|16|17|22|23,[]) => (Kind::OtherScalar,&[]),
        (6,[]) => (Kind::Opaque,&[]),
        (8,[_]) => (Kind::Pointer{address_space:0,opaque:false},&a[..1]),
        (8,[_,space]) => (Kind::Pointer{address_space:u32v(*space)?,opaque:false},&a[..1]),
        (25,[space]) => (Kind::Pointer{address_space:u32v(*space)?,opaque:true},&[]),
        (11,[n,_]) => (Kind::Array(*n),&a[1..2]),
        (12,[n,_]) if *n>0 => (Kind::Vector{lanes:u32v(*n)?,scalable:false},&a[1..2]),
        (12,[n,_,scalable]) if *n>0 => (Kind::Vector{lanes:u32v(*n)?,scalable:boolean(*scalable)?},&a[1..2]),
        (18|20,[packed,rest @ ..]) => (Kind::Struct{packed:boolean(*packed)?},rest),
        (21,[vararg,ret @ ..]) if !ret.is_empty() => (Kind::Function{variadic:boolean(*vararg)?},ret),
        (9,[vararg,_,ret @ ..]) if !ret.is_empty() => (Kind::Function{variadic:boolean(*vararg)?},ret),
        (2..=26,_)=>return Err(Error::Shape),_=>return Err(Error::UnknownType)
    };
    if refs.len()>MEMBERS{return Err(Error::Limit);}
    t.kind=kind;t.count=refs.len();
    for (out,&v) in t.refs.iter_mut().zip(refs){*out=index(v)?;}
    Ok(t)
}
struct State{table:Table,version:Option<u64>,expected:Option<usize>,active:bool,seen:bool}
impl State{
    fn new()->Self{Self{table:Table{types:[Type::EMPTY;TYPES],count:0,functions:[EMPTY_FUNCTION;FUNCTIONS],function_count:0},version:None,expected:None,active:false,seen:false}}
    fn event(&mut self,e:Event<'_>)->Result<(),Error>{
        match e{
            Event::Enter{block:17,parent:Some(8)} if !self.seen=>{self.seen=true;self.active=true;},
            Event::Enter{block:17,..}=>return Err(Error::Shape),
            Event::Exit{block:17}=>{if !self.active||self.expected!=Some(self.table.count){return Err(Error::Shape);}self.active=false;},
            Event::Record(r)=>self.record(r)?,
            _=>{}
        }Ok(())
    }
    fn record(&mut self,r:Record<'_>)->Result<(),Error>{
        let a=r.operands;
        match(r.block,r.code){
            (8,1)=>{if self.version.is_some()||a.len()!=1||a[0]>2||r.blob.is_some(){return Err(Error::Shape);}self.version=Some(a[0]);},
            (17,1)=>{if !self.active||self.expected.is_some()||a.len()!=1||r.blob.is_some(){return Err(Error::Shape);}if a[0]>TYPES as u64{return Err(Error::Limit);}self.expected=Some(a[0] as usize);},
            (17,19)=>{if !self.active||self.expected.is_none()||r.blob.is_some()||a.len()>4096||a.iter().any(|&v|v>255){return Err(Error::Shape);}},
            (17,code)=>{
                if !self.active||r.blob.is_some(){return Err(Error::Shape);}
                if self.table.count>=self.expected.ok_or(Error::Shape)?{return Err(Error::Limit);}
                self.table.types[self.table.count]=descriptor(code,a)?;self.table.count+=1;
            },
            (8,8)=>{
                if self.table.function_count==FUNCTIONS||r.blob.is_some(){return Err(Error::Limit);}
                let skip=if self.version==Some(2){2}else{0};
                let a=a.get(skip..).ok_or(Error::Shape)?;
                if a.len()<3{return Err(Error::Shape);}
                let f=Function{type_id:index(a[0])?,calling_convention:u32v(a[1])?,declaration:boolean(a[2])?};
                self.table.functions[self.table.function_count]=f;self.table.function_count+=1;
            },
            _=>{}
        }Ok(())
    }
    fn finish(self)->Result<Table,Error>{
        if self.active||!self.seen||self.version.is_none(){return Err(Error::Shape);}
        for t in self.table.types(){
            for &id in t.references(){if self.table.get(id).is_none(){return Err(Error::Reference);}}
            if matches!(t.kind,Kind::Function{..}){
                for (i,&id) in t.references().iter().enumerate(){
                    let kind=self.table.get(id).ok_or(Error::Reference)?.kind;
                    if matches!(kind,Kind::Function{..})||i!=0&&matches!(kind,Kind::Void){return Err(Error::Signature);}
                }
            }
        }
        for &f in self.table.functions(){if self.table.signature(f).is_none(){return Err(Error::Signature);}}
        Ok(self.table)
    }
}
pub fn inspect(bytes:&[u8])->Result<Table,Error>{
    let mut state=State::new();let mut error=None;
    shader_bitstream::inspect_events(bytes,|e|{if error.is_none(){error=state.event(e).err();}}).map_err(Error::Stream)?;
    if let Some(e)=error{return Err(e);}state.finish()
}
#[cfg(test)]
mod tests{
    use super::*;
    fn rec(block:u32,code:u64,a:&[u64])->Event<'_>{Event::Record(Record{block,code,operands:a,blob:None})}
    fn table(version:u64,ret:u64)->State{
        let mut s=State::new();
        for e in [rec(8,1,&[version]),Event::Enter{block:17,parent:Some(8)},rec(17,1,&[4]),rec(17,7,&[32]),rec(17,3,&[]),rec(17,21,&[0,ret,0,1]),rec(17,8,&[2,0]),Event::Exit{block:17}]{s.event(e).unwrap();}
        s
    }
    #[test]fn resolves_legacy_and_string_table_function_records(){
        for version in [1,2]{
            let mut s=table(version,1);
            let a=[3,0,0];let b=[0,7,2,0,0];
            s.event(rec(8,8,if version==1{&a[..]}else{&b[..]})).unwrap();
            let t=s.finish().unwrap();
            let sig=t.signature(t.functions()[0]).unwrap();
            assert_eq!(sig.kind,Kind::Function{variadic:false});assert_eq!(sig.references(),&[1,0,1]);
            assert_eq!(t.get(0).unwrap().kind,Kind::Integer(32));
        }
    }
    #[test]fn refuses_missing_references_and_nonfunction_signatures(){
        assert!(matches!(table(1,4).finish(),Err(Error::Reference)));
        let mut s=table(1,1);s.event(rec(8,8,&[0,0,0])).unwrap();
        assert!(matches!(s.finish(),Err(Error::Signature)));
        assert_eq!(descriptor(7,&[0]),Err(Error::Shape));
        assert_eq!(descriptor(12,&[4,512]),Err(Error::Reference));
    }
}
