//! Restricted DXIL v1 module value binding for shader entry metadata.
//! No instruction validation, resource semantics or shader execution.
use crate::{shader_bitstream::{self,Event,Record},shader_metadata,shader_types::{self,Kind,Table}};
const LIMIT:usize=256;
const NAME_LIMIT:usize=128;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Stream(shader_bitstream::Error),Types(shader_types::Error),Structure,Unsupported,Limit,Reference,Type,Entry,Version}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Value{Function{signature:u16,declaration:bool,cc:u64},Integer{ty:u16,bits:u64},Other}
#[derive(Clone,Copy)]
struct Symbol{bytes:[u8;NAME_LIMIT],len:usize}
const EMPTY_SYMBOL:Symbol=Symbol{bytes:[0;NAME_LIMIT],len:0};
struct State<'a>{
    types:&'a Table,values:[Value;LIMIT],symbols:[Symbol;LIMIT],count:usize,
    version:bool,constants:bool,constants_seen:bool,constant_type:Option<u16>,
    symtab:bool,symtab_seen:bool,definitions:usize,bodies:usize,
}
impl<'a> State<'a>{
    fn new(types:&'a Table)->Self{Self{types,values:[Value::Other;LIMIT],symbols:[EMPTY_SYMBOL;LIMIT],count:0,version:false,constants:false,constants_seen:false,constant_type:None,symtab:false,symtab_seen:false,definitions:0,bodies:0}}
    fn type_id(&self,id:u64)->Result<u16,Error>{
        let id=u16::try_from(id).map_err(|_|Error::Type)?;
        self.types.get(id).ok_or(Error::Type)?;Ok(id)
    }
    fn push(&mut self,v:Value)->Result<(),Error>{
        if self.count==LIMIT{return Err(Error::Limit);}
        self.values[self.count]=v;self.count+=1;Ok(())
    }
    fn event(&mut self,e:Event<'_>)->Result<(),Error>{
        match e{
            Event::Enter{block:11,parent:Some(8)}=>{
                if self.constants_seen{return Err(Error::Structure);}
                self.constants=true;self.constants_seen=true;
            }
            Event::Exit{block:11} if self.constants=>self.constants=false,
            Event::Enter{block:14,parent:Some(8)}=>{
                if self.symtab_seen{return Err(Error::Structure);}
                self.symtab=true;self.symtab_seen=true;
            }
            Event::Exit{block:14} if self.symtab=>self.symtab=false,
            Event::Enter{block:12,parent:Some(8)}=>{
                self.bodies+=1;if self.bodies>self.definitions{return Err(Error::Structure);}
            }
            Event::Record(r)=>self.record(r)?,
            _=>{}
        }
        Ok(())
    }
    fn record(&mut self,r:Record<'_>)->Result<(),Error>{
        let a=r.operands;
        if r.block==8{
            if r.blob.is_some(){return Err(Error::Unsupported);}
            match r.code{
                1 if !self.version&&a==[1]=>self.version=true,
                2|3 if self.version=>{},
                8 if self.version&&!self.constants_seen&&!self.symtab_seen=>{
                    if a.len()!=15||a[2]>1{return Err(Error::Structure);}
                    let signature=self.type_id(a[0])?;
                    if !matches!(self.types.get(signature).unwrap().kind,Kind::Function{..}){return Err(Error::Type);}
                    let declaration=a[2]==1;
                    if !declaration{self.definitions+=1;}
                    self.push(Value::Function{signature,declaration,cc:a[1]})?;
                }
                _=>return Err(Error::Unsupported),
            }
        }else if r.block==11&&self.constants{
            if r.blob.is_some(){return Err(Error::Unsupported);}
            if r.code==1{
                if a.len()!=1{return Err(Error::Structure);}
                self.constant_type=Some(self.type_id(a[0])?);return Ok(());
            }
            let ty=self.constant_type.ok_or(Error::Structure)?;
            let t=self.types.get(ty).ok_or(Error::Type)?;
            let v=match (r.code,t.kind,a){
                (2,Kind::Integer(w),[]) if (1..=64).contains(&w)=>Value::Integer{ty,bits:0},
                (4,Kind::Integer(w),[raw]) if (1..=64).contains(&w)=>{
                    // LLVM sign-rotated integers: odd payload denotes a negative value.
                    let bits=if *raw==1{1u64<<63}else if raw&1==0{raw>>1}else{0u64.wrapping_sub(raw>>1)};
                    let mask=if w==64{u64::MAX}else{(1u64<<w)-1};
                    if w<64&&*raw>>w!=0{return Err(Error::Type);}
                    Value::Integer{ty,bits:bits&mask}
                }
                (22,Kind::Array(n),fields) if n==fields.len()as u64=>{
                    let [element]=t.references()else{return Err(Error::Type);};
                    let Kind::Integer(w)=self.types.get(*element).ok_or(Error::Type)?.kind else{return Err(Error::Unsupported);};
                    if !(1..=64).contains(&w)||fields.iter().any(|&x|w<64&&x>>w!=0){return Err(Error::Type);}
                    Value::Other
                }
                _=>return Err(Error::Unsupported),
            };
            self.push(v)?;
        }else if r.block==14&&self.symtab{
            if r.code!=1||r.blob.is_some()||a.len()<2||a.len()>NAME_LIMIT+1{return Err(Error::Unsupported);}
            let id=usize::try_from(a[0]).map_err(|_|Error::Reference)?;
            if id>=self.count||!matches!(self.values[id],Value::Function{..})||self.symbols[id].len!=0{return Err(Error::Reference);}
            let mut name=EMPTY_SYMBOL;name.len=a.len()-1;
            for (out,&b) in name.bytes.iter_mut().zip(&a[1..]){
                if !(33..=126).contains(&b){return Err(Error::Structure);}
                *out=b as u8;
            }
            if self.symbols.iter().any(|s|s.len!=0&&s.bytes[..s.len]==name.bytes[..name.len]){return Err(Error::Structure);}
            self.symbols[id]=name;
        }
        Ok(())
    }
    fn value(&self,id:u64)->Result<Value,Error>{
        self.values[..self.count].get(usize::try_from(id).map_err(|_|Error::Reference)?).copied().ok_or(Error::Reference)
    }
    fn integer32(&self,id:u64,metadata_ty:u64)->Result<u64,Error>{
        let ty=self.type_id(metadata_ty)?;
        if self.types.get(ty).unwrap().kind!=Kind::Integer(32){return Err(Error::Type);}
        match self.value(id)?{Value::Integer{ty:t,bits} if t==ty=>Ok(bits),_=>Err(Error::Type)}
    }
    fn intrinsic(&self,name:&[u8],returns:Kind,arguments:&[Kind])->Result<u64,Error>{
        let id=self.symbols[..self.count].iter().position(|s|s.len!=0&&&s.bytes[..s.len]==name).ok_or(Error::Reference)?;
        let Value::Function{signature,declaration:true,cc:0}=self.values[id] else{return Err(Error::Entry);};
        let sig=self.types.get(signature).ok_or(Error::Type)?;
        if sig.kind!=(Kind::Function{variadic:false})||sig.references().len()!=arguments.len()+1{return Err(Error::Type);}
        for (&ty,expected) in sig.references().iter().zip(core::iter::once(&returns).chain(arguments.iter())){
            if self.types.get(ty).ok_or(Error::Type)?.kind!=*expected{return Err(Error::Type);}
        }
        Ok(id as u64)
    }
    fn stage_io(&self)->Result<StageIo,Error>{
        let i32ty=Kind::Integer(32);
        let i8ty=Kind::Integer(8);
        let f32ty=Kind::Float(32);
        let load=self.intrinsic(b"dx.op.loadInput.f32",f32ty,&[i32ty,i32ty,i32ty,i8ty,i32ty])?;
        let store=self.intrinsic(b"dx.op.storeOutput.f32",Kind::Void,&[i32ty,i32ty,i32ty,i8ty,f32ty])?;
        Ok(StageIo{load,store})
    }
    fn finish(&self,m:&shader_metadata::Summary,major:u8,minor:u8)->Result<Binding,Error>{
        if !self.version||self.constants||self.symtab||!self.symtab_seen||self.definitions!=1||self.bodies!=1{return Err(Error::Structure);}
        let Value::Function{signature,declaration:false,cc:0}=self.value(m.function_value_id)? else{return Err(Error::Entry);};
        let pointer=self.types.get(self.type_id(m.function_type_id)?).ok_or(Error::Type)?;
        if pointer.kind!=(Kind::Pointer{address_space:0,opaque:false})||pointer.references()!=[signature]{return Err(Error::Type);}
        let sig=self.types.get(signature).ok_or(Error::Type)?;
        if sig.kind!=(Kind::Function{variadic:false})||sig.references().len()!=1||self.types.get(sig.references()[0]).ok_or(Error::Type)?.kind!=Kind::Void{return Err(Error::Entry);}
        let symbol=&self.symbols[m.function_value_id as usize];
        if symbol.len==0||&symbol.bytes[..symbol.len]!=m.entry_name().as_bytes(){return Err(Error::Entry);}
        if major!=6||self.integer32(m.model_major_value_id,m.model_major_type_id)?!=u64::from(major)
            ||self.integer32(m.model_minor_value_id,m.model_minor_type_id)?!=u64::from(minor){return Err(Error::Version);}
        Ok(Binding{values:self.count,major,minor,function_id:m.function_value_id})
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Binding{pub values:usize,pub major:u8,pub minor:u8,pub function_id:u64}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct StageIo{pub load:u64,pub store:u64}
pub fn inspect_stage_io(bytes:&[u8],m:&shader_metadata::Summary,major:u8,minor:u8)->Result<StageIo,Error>{
    let types=shader_types::inspect(bytes).map_err(Error::Types)?;
    let mut state=State::new(&types);let mut error=None;
    shader_bitstream::inspect_events(bytes,|e|{if error.is_none(){error=state.event(e).err();}}).map_err(Error::Stream)?;
    if let Some(e)=error{return Err(e);}
    state.finish(m,major,minor)?;
    state.stage_io()
}
pub fn inspect(bytes:&[u8],m:&shader_metadata::Summary,major:u8,minor:u8)->Result<Binding,Error>{
    let types=shader_types::inspect(bytes).map_err(Error::Types)?;
    let mut state=State::new(&types);let mut error=None;
    shader_bitstream::inspect_events(bytes,|e|{if error.is_none(){error=state.event(e).err();}}).map_err(Error::Stream)?;
    if let Some(e)=error{return Err(e);}
    state.finish(m,major,minor)
}
