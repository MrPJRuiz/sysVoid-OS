//! Bounded LLVM module inventory, not an IR validator or execution engine.
//! Record IDs follow the public LLVM Bitcode File Format and LLVMBitCodes.h.
use crate::shader_bitstream::{self,Event,Record};
const MAX_TYPES:u64=4096;
const MAX_FUNCTIONS:u64=1024;
const MAX_BASIC_BLOCKS:u64=65536;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Bitstream(shader_bitstream::Error),Structure,Budget,TypeCount,Function}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Summary{
    pub version:Option<u64>,pub types:u64,pub integers:u64,pub floats:u64,
    pub pointers:u64,pub vectors:u64,pub function_types:u64,
    pub function_records:u64,pub function_bodies:u64,pub basic_blocks:u64,
    pub binary_ops:u64,pub returns:u64,pub calls:u64,pub other_body_records:u64,
    pub constant_records:u64,pub metadata_records:u64,
    pub dx_entry_points:bool,pub dx_shader_model:bool,pub dx_resources:bool,
}
#[derive(Default)]
struct State{summary:Summary,type_seen:bool,type_count:Option<u64>,type_active:bool,
    function_active:bool,declared_blocks:bool}
impl State{
    fn event(&mut self,event:Event<'_>)->Result<(),Error>{
        match event{
            Event::Enter{block:17,parent}=>{
                if parent!=Some(8)||self.type_seen{return Err(Error::Structure);}
                self.type_seen=true;self.type_active=true;
            }
            Event::Exit{block:17}=>{
                if !self.type_active||self.type_count.is_some_and(|n|n!=self.summary.types){return Err(Error::TypeCount);}
                self.type_active=false;
            }
            Event::Enter{block:12,parent}=>{
                if parent!=Some(8)||self.function_active{return Err(Error::Structure);}
                self.function_active=true;self.declared_blocks=false;
                self.summary.function_bodies+=1;
                if self.summary.function_bodies>MAX_FUNCTIONS{return Err(Error::Budget);}
            }
            Event::Exit{block:12}=>{
                if !self.function_active||!self.declared_blocks{return Err(Error::Function);}
                self.function_active=false;
            }
            Event::Record(r)=>self.record(r)?,
            _=>{}
        }
        Ok(())
    }
    fn record(&mut self,r:Record<'_>)->Result<(),Error>{
        let s=&mut self.summary;
        match (r.block,r.code){
            (8,1)=>{
                if s.version.is_some()||r.operands.len()!=1||r.blob.is_some(){return Err(Error::Structure);}
                s.version=Some(r.operands[0]);
            }
            (8,8)=>{
                s.function_records+=1;
                if s.function_records>MAX_FUNCTIONS{return Err(Error::Budget);}
            }
            (17,1)=>{
                if !self.type_active||self.type_count.is_some()||s.types!=0||r.operands.len()!=1||r.blob.is_some(){return Err(Error::TypeCount);}
                let count=r.operands[0];if count>MAX_TYPES{return Err(Error::Budget);}
                self.type_count=Some(count);
            }
            (17,19)=>{if !self.type_active{return Err(Error::Structure);}}
            (17,code)=>{
                if !self.type_active{return Err(Error::Structure);}
                s.types+=1;
                if s.types>MAX_TYPES||self.type_count.is_some_and(|n|s.types>n){return Err(Error::TypeCount);}
                match code{7=>s.integers+=1,3|4|10|13|14|15|26=>s.floats+=1,8|25=>s.pointers+=1,12=>s.vectors+=1,9|21=>s.function_types+=1,_=>{}}
            }
            (12,1)=>{
                if !self.function_active||self.declared_blocks||r.operands.len()!=1||r.blob.is_some(){return Err(Error::Function);}
                let n=r.operands[0];
                if n==0||n>MAX_BASIC_BLOCKS||s.basic_blocks>MAX_BASIC_BLOCKS-n{return Err(Error::Budget);}
                s.basic_blocks+=n;self.declared_blocks=true;
            }
            (12,code)=>{
                if !self.function_active||!self.declared_blocks{return Err(Error::Function);}
                match code{2=>s.binary_ops+=1,10=>s.returns+=1,34=>s.calls+=1,_=>s.other_body_records+=1}
            }
            (11,_)=>s.constant_records+=1,
            (15,code)=>{
                s.metadata_records+=1;
                if code==4&&r.blob.is_none(){
                    let name=|expected:&[u8]|r.operands.len()==expected.len()&&r.operands.iter().zip(expected).all(|(&a,&b)|a==u64::from(b));
                    s.dx_entry_points|=name(b"dx.entryPoints");s.dx_shader_model|=name(b"dx.shaderModel");s.dx_resources|=name(b"dx.resources");
                }
            }
            _=>{}
        }
        Ok(())
    }
    fn finish(self)->Result<Summary,Error>{
        if self.type_active||self.function_active||self.summary.function_bodies>self.summary.function_records{return Err(Error::Structure);}
        Ok(self.summary)
    }
}
/// Successful inspection describes record shapes and counts only. It does not
/// resolve value IDs, types, control flow, metadata nodes, or shader semantics.
pub fn inspect(bytes:&[u8])->Result<Summary,Error>{
    let mut state=State::default();let mut failure=None;
    shader_bitstream::inspect_events(bytes,|event|{
        if failure.is_none(){if let Err(e)=state.event(event){failure=Some(e);}}
    }).map_err(Error::Bitstream)?;
    if let Some(e)=failure{return Err(e);}
    state.finish()
}
#[cfg(test)]
mod tests{
    use super::*;
    fn rec(block:u32,code:u64,operands:&[u64])->Event<'_>{Event::Record(Record{block,code,operands,blob:None})}
    #[test]fn classifies_module_records_without_executing(){
        let mut state=State::default();
        for event in [rec(8,1,&[1]),Event::Enter{block:17,parent:Some(8)},rec(17,1,&[3]),rec(17,7,&[32]),rec(17,3,&[]),rec(17,21,&[0,1,0]),Event::Exit{block:17},rec(8,8,&[2]),Event::Enter{block:12,parent:Some(8)},rec(12,1,&[1]),rec(12,2,&[1,2,0]),rec(12,10,&[1]),Event::Exit{block:12}]{
            state.event(event).unwrap();
        }
        let name:Vec<u64>=b"dx.entryPoints".iter().map(|&x|u64::from(x)).collect();
        state.event(rec(15,4,&name)).unwrap();
        let s=state.finish().unwrap();
        assert_eq!((s.types,s.integers,s.floats,s.function_types),(3,1,1,1));
        assert_eq!((s.function_records,s.function_bodies,s.basic_blocks,s.binary_ops,s.returns),(1,1,1,1,1));assert!(s.dx_entry_points);
    }
    #[test]fn refuses_inconsistent_type_and_function_shapes(){
        let mut s=State::default();s.event(Event::Enter{block:17,parent:Some(8)}).unwrap();
        s.event(rec(17,1,&[2])).unwrap();s.event(rec(17,7,&[32])).unwrap();
        assert_eq!(s.event(Event::Exit{block:17}),Err(Error::TypeCount));
        let mut s=State::default();s.event(Event::Enter{block:12,parent:Some(8)}).unwrap();
        assert_eq!(s.event(rec(12,2,&[1,2,3])),Err(Error::Function));
        assert_eq!(s.event(rec(12,1,&[MAX_BASIC_BLOCKS+1])),Err(Error::Budget));
        assert_eq!(s.event(Event::Exit{block:12}),Err(Error::Function));
    }
}
