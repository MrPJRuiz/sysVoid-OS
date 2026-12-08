//! Restricted DXIL v1 module value binding for shader entry metadata.
//! No instruction validation, resource semantics or shader execution.
use crate::{shader_bitstream::{self,Event,Record},shader_metadata,shader_types::{self,Kind,Table}};
const LIMIT:usize=256;
const NAME_LIMIT:usize=128;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Stream(shader_bitstream::Error),Types(shader_types::Error),Structure,Unsupported,Limit,Reference,Type,Entry,Version}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Value{Function{signature:u16,declaration:bool,cc:u64},Integer{ty:u16,bits:u64},Undef{ty:u16},Lane(u8),FloatExpr(u8),CbHandle,CbRow,TextureHandle,SamplerHandle,TextureRow{ x:u16,y:u16 },SampleRow{u:u8,v:u8,lod:Option<u8>},Other}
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
                (3,Kind::Pointer{address_space:0,opaque:false},[])=>Value::Undef{ty},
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
    fn typed_integer(&self,v:shader_metadata::TypedValue,width:u32)->Result<u64,Error>{
        let ty=self.type_id(v.ty)?;
        if self.types.get(ty).ok_or(Error::Type)?.kind!=Kind::Integer(width){return Err(Error::Type);}
        match self.value(v.value)?{Value::Integer{ty:t,bits} if t==ty=>Ok(bits),_=>Err(Error::Type)}
    }
    fn validate_signatures(&self,rows:&[shader_metadata::SignatureRow;2],sig:&crate::shader_signature::StageSignatures<'_>)->Result<(),Error>{
        sig.simple_float4().map_err(|_|Error::Unsupported)?;
        let [input]=sig.input.elements()else{return Err(Error::Unsupported);};
        let [output]=sig.output.elements()else{return Err(Error::Unsupported);};
        for (i,(row,element)) in rows.iter().zip([input,output]).enumerate(){
            let [id,component,semantic_ref,index,interp,height,width,start,col]=row.fields;
            let semantic=match element.system{0=>0,1=>3,64=>16,_=>return Err(Error::Unsupported)};
            let interpolation=match (sig.stage,i,element.system){(1,0,0)=>0,(1,1,1)|(0,0,1)=>4,(0,0,0)=>2,(0,1,64)=>0,_=>return Err(Error::Unsupported)};
            if element.register!=0||element.index!=0||element.mask!=15||
                !row.name().eq_ignore_ascii_case(element.name)||
                self.typed_integer(id,32)?!=0||self.typed_integer(component,8)?!=9||
                self.typed_integer(semantic_ref,8)?!=semantic||
                self.typed_integer(index,32)?!=0||self.typed_integer(interp,8)?!=interpolation||
                self.typed_integer(height,32)?!=1||self.typed_integer(width,8)?!=4||
                self.typed_integer(start,32)?!=0||self.typed_integer(col,8)?!=0{
                return Err(Error::Entry);
            }
            if let Some([tag,value])=row.extension{
                if self.typed_integer(tag,32)?!=3||self.typed_integer(value,32)?!=15{return Err(Error::Unsupported);}
            }
        }
        Ok(())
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
    fn cbv_intrinsics(&self,row:&shader_metadata::CBufferRow)->Result<[u64;2],Error>{
        let ty=self.type_id(row.symbol.ty)?;
        if self.value(row.symbol.value)?!=(Value::Undef{ty}){return Err(Error::Type);}
        let mut fields=[0;5];
        for (out,v) in fields.iter_mut().zip(row.fields){*out=self.typed_integer(v,32)?;}
        if fields!=[0,0,0,1,16]{return Err(Error::Unsupported);}
        let signature=|name:&[u8]|->Result<(u64,&[u16]),Error>{
            let id=self.symbols[..self.count].iter().position(|s|s.len!=0&&&s.bytes[..s.len]==name).ok_or(Error::Reference)?;
            let Value::Function{signature,declaration:true,cc:0}=self.values[id]else{return Err(Error::Entry);};
            let sig=self.types.get(signature).ok_or(Error::Type)?;
            if sig.kind!=(Kind::Function{variadic:false}){return Err(Error::Type);}
            Ok((id as u64,sig.references()))
        };
        let (create,create_sig)=signature(b"dx.op.createHandle")?;
        let (load,load_sig)=signature(b"dx.op.cbufferLoadLegacy.f32")?;
        let [handle,op,class,range,index,nonuniform]=create_sig else{return Err(Error::Type);};
        let [result,load_op,load_handle,reg]=load_sig else{return Err(Error::Type);};
        let kind=|id:u16|self.types.get(id).map(|t|t.kind).ok_or(Error::Type);
        for &id in [op,range,index,load_op,reg]{if kind(id)?!=Kind::Integer(32){return Err(Error::Type);}}
        if kind(*class)?!=Kind::Integer(8)||kind(*nonuniform)?!=Kind::Integer(1)||handle!=load_handle{return Err(Error::Type);}
        let h=self.types.get(*handle).ok_or(Error::Type)?;
        let ret=self.types.get(*result).ok_or(Error::Type)?;
        if h.kind!=(Kind::Struct{packed:false})||h.references().len()!=1||
            kind(h.references()[0])?!=(Kind::Pointer{address_space:0,opaque:false})||
            ret.kind!=(Kind::Struct{packed:false})||ret.references().len()!=4{return Err(Error::Type);}
        for &id in ret.references(){if kind(id)?!=Kind::Float(32){return Err(Error::Type);}}
        Ok([create,load])
    }
    fn texture_intrinsics(&self,sampled:bool)->Result<[u64;2],Error>{
        let signature=|name:&[u8]|->Result<(u64,&[u16]),Error>{
            let id=self.symbols[..self.count].iter().position(|s|s.len!=0&&&s.bytes[..s.len]==name).ok_or(Error::Reference)?;
            let Value::Function{signature,declaration:true,cc:0}=self.values[id]else{return Err(Error::Entry);};
            let sig=self.types.get(signature).ok_or(Error::Type)?;
            if sig.kind!=(Kind::Function{variadic:false}){return Err(Error::Type);}
            Ok((id as u64,sig.references()))
        };
        let (create,cs)=signature(b"dx.op.createHandle")?;
        let (load,ls)=signature(if sampled{b"dx.op.sampleLevel.f32"}else{b"dx.op.textureLoad.f32"})?;
        let [handle,op,class,range,index,nonuniform]=cs else{return Err(Error::Type);};
        let [result,load_op,load_handle,coords @ ..]=ls else{return Err(Error::Type);};
        let kind=|id:u16|self.types.get(id).map(|t|t.kind).ok_or(Error::Type);
        if handle!=load_handle||kind(*class)?!=Kind::Integer(8)||kind(*nonuniform)?!=Kind::Integer(1){return Err(Error::Type);}
        for &id in [op,range,index,load_op]{if kind(id)?!=Kind::Integer(32){return Err(Error::Type);}}
        if sampled{
            let [sampler,u,v,z,w,ox,oy,oz,lod]=coords else{return Err(Error::Type);};
            if sampler!=handle{return Err(Error::Type);}
            for &id in [u,v,z,w,lod]{if kind(id)?!=Kind::Float(32){return Err(Error::Type);}}
            for &id in [ox,oy,oz]{if kind(id)?!=Kind::Integer(32){return Err(Error::Type);}}
        }else{
            if coords.len()!=7{return Err(Error::Type);}
            for &id in coords{if kind(id)?!=Kind::Integer(32){return Err(Error::Type);}}
        }
        let h=self.types.get(*handle).ok_or(Error::Type)?;
        let ret=self.types.get(*result).ok_or(Error::Type)?;
        if h.kind!=(Kind::Struct{packed:false})||h.references().len()!=1||
            kind(h.references()[0])?!=(Kind::Pointer{address_space:0,opaque:false})||
            ret.kind!=(Kind::Struct{packed:false})||ret.references().len()!=5{return Err(Error::Type);}
        for &id in &ret.references()[..4]{if kind(id)?!=Kind::Float(32){return Err(Error::Type);}}
        if kind(ret.references()[4])?!=Kind::Integer(32){return Err(Error::Type);}
        Ok([create,load])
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
/// Offline resource declaration type inspection. Does not resolve the
/// metadata value IDs, authorize a binding, or execute resource instructions.
/// Inspect one t0/space0 Texture2D SRV with binary32 element metadata.
/// No descriptor heap, texture loads, sampling or native execution enabled.
pub fn inspect_texture_binding(bytes:&[u8],m:&shader_metadata::Summary,major:u8,minor:u8)->Result<(),Error>{
    if m.stage!=0||major!=6||minor!=0{return Err(Error::Unsupported);}
    inspect_texture_kind(bytes,m,major,minor,false)
}
fn inspect_texture_kind(bytes:&[u8],m:&shader_metadata::Summary,major:u8,minor:u8,sampled:bool)->Result<(),Error>{
    if m.stage!=0||major!=6||minor!=0{return Err(Error::Unsupported);}
    let (row,sampler)=if sampled{let (t,s)=shader_metadata::inspect_sampled_texture(bytes,m.stage).map_err(|_|Error::Entry)?;(t,Some(s))}else{(shader_metadata::inspect_texture(bytes,m.stage).map_err(|_|Error::Entry)?,None)};
    let types=shader_types::inspect(bytes).map_err(Error::Types)?;
    let mut state=State::new(&types);let mut error=None;
    shader_bitstream::inspect_events(bytes,|e|{if error.is_none(){error=state.event(e).err();}}).map_err(Error::Stream)?;
    if let Some(e)=error{return Err(e);}
    state.finish(m,major,minor)?;
    let ty=state.type_id(row.symbol.ty)?;
    if state.value(row.symbol.value)?!=(Value::Undef{ty}){return Err(Error::Type);}
    let ptr=types.get(ty).ok_or(Error::Type)?;
    if ptr.kind!=(Kind::Pointer{address_space:0,opaque:false})||ptr.references().len()!=1{return Err(Error::Type);}
    let shape=types.get(ptr.references()[0]).ok_or(Error::Type)?;
    if !matches!(shape.kind,Kind::Struct{packed:false}){return Err(Error::Type);}
    let mut fields=[0;8];
    for (out,v) in fields.iter_mut().zip(row.fields){*out=state.typed_integer(v,32)?;}
    // Resource class SRV (list slot 0), resource kind Texture2D (2),
    // one descriptor, non-MS (0), element type tag (0), F32 (9).
    if fields!=[0,0,0,1,2,0,0,9]{return Err(Error::Unsupported);}
    if let Some(s)=sampler{
        let ty=state.type_id(s.symbol.ty)?;
        if state.value(s.symbol.value)?!=(Value::Undef{ty}){return Err(Error::Type);}
        let ptr=types.get(ty).ok_or(Error::Type)?;
        if ptr.kind!=(Kind::Pointer{address_space:0,opaque:false})||ptr.references().len()!=1||types.get(ptr.references()[0]).ok_or(Error::Type)?.kind!=(Kind::Struct{packed:false}){return Err(Error::Type);}
        let mut fields=[0;5];for (out,v) in fields.iter_mut().zip(s.fields){*out=state.typed_integer(v,32)?;}
        if fields!=[0,0,0,1,0]{return Err(Error::Unsupported);}
    }
    Ok(())
}
pub fn inspect_cbuffer_types(bytes:&[u8],row:&shader_metadata::CBufferRow)->Result<(),Error>{
    let types=shader_types::inspect(bytes).map_err(Error::Types)?;
    let symbol=types.get(u16::try_from(row.symbol.ty).map_err(|_|Error::Type)?).ok_or(Error::Type)?;
    if symbol.kind!=(Kind::Pointer{address_space:0,opaque:false})||symbol.references().len()!=1{return Err(Error::Type);}
    let pointee=types.get(symbol.references()[0]).ok_or(Error::Type)?;
    if !matches!(pointee.kind,Kind::Struct{..}){return Err(Error::Type);}
    for field in row.fields{
        let ty=types.get(u16::try_from(field.ty).map_err(|_|Error::Type)?).ok_or(Error::Type)?;
        if ty.kind!=Kind::Integer(32){return Err(Error::Type);}
    }
    Ok(())
}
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

// Restricted SM6.0 single-block loadInput/storeOutput path. The caller must
// first enforce the one-input/one-output float4 container signature policy.
// This is an offline reference mapping, not a general DXIL evaluator.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct IoProgram{outputs:[u8;4],ops:[FloatOp;32],count:usize}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum FloatOp{SampleMip{u:u8,v:u8,lod:u8,lane:u8},Sample{u:u8,v:u8,lane:u8},Texture{ x:u16,y:u16,lane:u8 },CBuffer(u8),Constant(u32),Add(u8,u8),Sub(u8,u8),Mul(u8,u8)}
/// Explicit CPU-only, single-mip RGBA32F or RGBA8 UNORM image, row-major and bounded.
#[derive(Clone,Copy)]
pub struct TextureView<'a>{width:usize,height:usize,texels:TexturePixels<'a>}
#[derive(Clone,Copy)]
enum TexturePixels<'a>{Float(&'a [[f32;4]]),Unorm(&'a [u8],TextureFormat)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum TextureFormat{Rgba8,Bgra8,Rg8,R8}
impl TextureFormat{
    pub fn bytes(self)->usize{match self{Self::Rgba8|Self::Bgra8=>4,Self::Rg8=>2,Self::R8=>1}}
    pub fn dxgi(value:u32)->Option<Self>{match value{28=>Some(Self::Rgba8),87=>Some(Self::Bgra8),49=>Some(Self::Rg8),61=>Some(Self::R8),_=>None}}
}
/// Reference sampling policy only; not yet exposed through a D3D12 sampler.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum TextureFilter{Point,Linear}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum TextureAddress{Clamp,Wrap,Mirror,Border}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct TextureSampler{pub filter:TextureFilter,pub u:TextureAddress,pub v:TextureAddress,pub border:[f32;4]}
impl TextureSampler{
    pub fn clamp(filter:TextureFilter)->Self{Self{filter,u:TextureAddress::Clamp,v:TextureAddress::Clamp,border:[0.0;4]}}
}
// Reduce before scaling, preserving the signed fractional part even for
// negative coordinates near zero. At |c| >= 2^24 all finite binary32
// coordinates are even integers, so both repeat periods reduce to zero.
fn address_coordinate(c:f32,mode:TextureAddress)->f64{
    match mode{
        TextureAddress::Clamp=>f64::from(c.clamp(0.0,1.0)),
        TextureAddress::Border=>f64::from(c.clamp(-1.0,2.0)),
        TextureAddress::Wrap|TextureAddress::Mirror=>{
            if c.abs()>=16777216.0{return 0.0;}
            let whole=c as i32;
            let fraction=f64::from(c)-f64::from(whole);
            if mode==TextureAddress::Mirror{f64::from(whole.rem_euclid(2))+fraction}else{fraction}
        }
    }
}
fn floor_texel(x:f64)->i32{let i=x as i32;if x<f64::from(i){i-1}else{i}}
fn address_texel(i:i32,n:usize,mode:TextureAddress)->Option<u16>{
    let n=n as i32;
    let i=match mode{
        TextureAddress::Clamp=>i.clamp(0,n-1),
        TextureAddress::Wrap=>i.rem_euclid(n),
        TextureAddress::Mirror=>{let j=i.rem_euclid(2*n);if j<n{j}else{2*n-1-j}},
        TextureAddress::Border=>{if i<0||i>=n{return None;}i},
    };
    Some(i as u16)
}
impl<'a> TextureView<'a>{
    pub fn new(width:usize,height:usize,texels:&'a [[f32;4]])->Result<Self,Error>{
        if !(1..=64).contains(&width)||!(1..=64).contains(&height)||width.checked_mul(height)!=Some(texels.len()){return Err(Error::Limit);}
        Ok(Self{width,height,texels:TexturePixels::Float(texels)})
    }
    pub fn rgba8(width:usize,height:usize,bytes:&'a [u8])->Result<Self,Error>{
        Self::unorm(width,height,bytes,TextureFormat::Rgba8)
    }
    pub fn unorm(width:usize,height:usize,bytes:&'a [u8],format:TextureFormat)->Result<Self,Error>{
        if !(1..=64).contains(&width)||!(1..=64).contains(&height)||width.checked_mul(height).and_then(|n|n.checked_mul(format.bytes()))!=Some(bytes.len()){return Err(Error::Limit);}
        Ok(Self{width,height,texels:TexturePixels::Unorm(bytes,format)})
    }
    // Normalized mip-zero sampling with CLAMP addressing. Clamp before
    // scaling so even extreme finite UV inputs cannot overflow or wrap.
    // Point chooses floor(u*width); linear uses half-texel-centered weights.
    // No allocation, floor library dependency, implicit LOD, or derivatives.
    pub fn sample_clamp(&self,u:f32,v:f32,filter:TextureFilter)->Result<[f32;4],Error>{
        if !u.is_finite()||!v.is_finite(){return Err(Error::Unsupported);}
        let u=u.clamp(0.0,1.0);let v=v.clamp(0.0,1.0);
        let point=|c:f32,n:usize|((c*n as f32)as usize).min(n-1) as u16;
        let mut result=[0.0;4];
        if filter==TextureFilter::Point{
            for (i,out) in result.iter_mut().enumerate(){*out=self.load(point(u,self.width),point(v,self.height),i as u8)?;}
        }else{
            let axis=|c:f32,n:usize|{
                // Clamp in texel space after subtracting the half-texel.
                // Both endpoints collapse to the edge when outside.
                let f=(c*n as f32-0.5).clamp(0.0,(n-1)as f32);
                let i=f as usize; (i as u16,(i+1).min(n-1) as u16,f-i as f32)
            };
            let (x0,x1,tx)=axis(u,self.width);let (y0,y1,ty)=axis(v,self.height);
            for (i,out) in result.iter_mut().enumerate(){
                let lane=i as u8;
                let a=self.load(x0,y0,lane)?;
                let b=if tx==0.0{a}else{self.load(x1,y0,lane)?};
                let top=blend_texels(a,b,tx)?;
                *out=if ty==0.0{top}else{
                    let c=self.load(x0,y1,lane)?;
                    let d=if tx==0.0{c}else{self.load(x1,y1,lane)?};
                    blend_texels(top,blend_texels(c,d,tx)?,ty)?
                };
            }
        }
        if result.iter().any(|x|!x.is_finite()){return Err(Error::Unsupported);}
        Ok(result)
    }
    // Explicit per-axis addressing. Linear taps are addressed separately
    // so wrap blends across the seam, mirror repeats edge texels, and
    // border participates in interpolation without an out-of-bounds read.
    pub fn sample_addressed(&self,u:f32,v:f32,sampler:TextureSampler)->Result<[f32;4],Error>{
        if !u.is_finite()||!v.is_finite()||sampler.border.iter().any(|x|!x.is_finite()){return Err(Error::Unsupported);}
        if sampler.u==TextureAddress::Clamp&&sampler.v==TextureAddress::Clamp{return self.sample_clamp(u,v,sampler.filter);}
        let x=address_coordinate(u,sampler.u)*self.width as f64;
        let y=address_coordinate(v,sampler.v)*self.height as f64;
        let tap=|x:i32,y:i32,lane:u8|->Result<f32,Error>{
            match (address_texel(x,self.width,sampler.u),address_texel(y,self.height,sampler.v)){
                (Some(x),Some(y))=>self.load(x,y,lane),
                _=>Ok(sampler.border[lane as usize]),
            }
        };
        let mut out=[0.0;4];
        if sampler.filter==TextureFilter::Point{
            for (lane,value) in out.iter_mut().enumerate(){*value=tap(floor_texel(x),floor_texel(y),lane as u8)?;}
        }else{
            let x=x-0.5;let y=y-0.5;
            let x0=floor_texel(x);let y0=floor_texel(y);
            let tx=(x-f64::from(x0))as f32;let ty=(y-f64::from(y0))as f32;
            for (lane,value) in out.iter_mut().enumerate(){
                let lane=lane as u8;
                let row=|j:i32|->Result<f32,Error>{
                    if tx==1.0{return tap(x0+1,j,lane);}
                    let a=tap(x0,j,lane)?;
                    if tx==0.0{return Ok(a);}
                    blend_texels(a,tap(x0+1,j,lane)?,tx)
                };
                *value=if ty==0.0{row(y0)?}else if ty==1.0{row(y0+1)?}else{blend_texels(row(y0)?,row(y0+1)?,ty)?};
            }
        }
        if out.iter().any(|x|!x.is_finite()){return Err(Error::Unsupported);}
        Ok(out)
    }
    fn load(&self,x:u16,y:u16,lane:u8)->Result<f32,Error>{
        let (x,y)=(usize::from(x),usize::from(y));
        if lane>=4{return Err(Error::Reference);}
        // Deliberately refuse out-of-range coordinates in this restricted evaluator.
        if x>=self.width||y>=self.height{return Err(Error::Reference);}
        let index=y*self.width+x;
        Ok(match self.texels{TexturePixels::Float(texels)=>texels[index][lane as usize],TexturePixels::Unorm(bytes,format)=>{
            let lane=lane as usize;let base=index*format.bytes();
            let byte=match format{
                TextureFormat::Rgba8=>bytes[base+lane],
                TextureFormat::Bgra8=>bytes[base+[2,1,0,3][lane]],
                TextureFormat::Rg8|TextureFormat::R8=>if lane<format.bytes(){bytes[base+lane]}else if lane==3{255}else{0},
            };
            f32::from(byte)/255.0
        }})
    }
}
/// Explicit tightly packed mip chain, at most seven levels for 64x64.
/// A caller may provide a prefix, never more than a complete chain.
#[derive(Clone,Copy)]
pub struct TextureMipChain<'a>{width:usize,height:usize,levels:usize,format:TextureFormat,bytes:&'a [u8]}
impl<'a> TextureMipChain<'a>{
    pub fn new(width:usize,height:usize,levels:usize,format:TextureFormat,bytes:&'a [u8])->Result<Self,Error>{
        if !(1..=64).contains(&width)||!(1..=64).contains(&height)||!(1..=7).contains(&levels){return Err(Error::Limit);}
        let(mut w,mut h,mut total)=(width,height,0usize);
        for i in 0..levels{
            total=total.checked_add(w*h*format.bytes()).ok_or(Error::Limit)?;
            if w==1&&h==1&&i+1!=levels{return Err(Error::Limit);}
            w=(w/2).max(1);h=(h/2).max(1);
        }
        if total!=bytes.len(){return Err(Error::Limit);}
        Ok(Self{width,height,levels,format,bytes})
    }
    pub fn level(&self,index:usize)->Result<TextureView<'a>,Error>{
        if index>=self.levels{return Err(Error::Reference);}
        let(mut w,mut h,mut offset)=(self.width,self.height,0usize);
        for _ in 0..index{offset+=w*h*self.format.bytes();w=(w/2).max(1);h=(h/2).max(1);}
        TextureView::unorm(w,h,&self.bytes[offset..offset+w*h*self.format.bytes()],self.format)
    }
    pub fn sample_level(&self,u:f32,v:f32,lod:f32,sampler:TextureSampler)->Result<[f32;4],Error>{
        if !lod.is_finite(){return Err(Error::Unsupported);}
        let lod=lod.clamp(0.0,(self.levels-1)as f32);
        let lower=lod as usize;
        if sampler.filter==TextureFilter::Point{return self.level(((lod+0.5)as usize).min(self.levels-1))?.sample_addressed(u,v,sampler);}
        let a=self.level(lower)?.sample_addressed(u,v,sampler)?;let t=lod-lower as f32;
        if t==0.0{return Ok(a);}
        let b=self.level(lower+1)?.sample_addressed(u,v,sampler)?;
        let mut out=[0.0;4];for i in 0..4{out[i]=blend_texels(a[i],b[i],t)?;}Ok(out)
    }
}
// Only participating texels must be finite. A zero-weight neighbor is
// never loaded; use weighted sums instead of b-a to avoid overflow when
// interpolating between opposite finite extremes.
fn blend_texels(a:f32,b:f32,t:f32)->Result<f32,Error>{
    if !a.is_finite()||!b.is_finite(){return Err(Error::Unsupported);}
    if t==0.0||a==b{return Ok(a);}
    let value=a*(1.0-t)+b*t;
    if !value.is_finite(){return Err(Error::Unsupported);}
    Ok(value)
}
// Bounded offline TGSI text writer. No allocation or caller-supplied text.
// Only validated straight-line scalar operations can become device code.
struct TgsiWriter<'a>{bytes:&'a mut[u8],len:usize}
impl core::fmt::Write for TgsiWriter<'_>{
    fn write_str(&mut self,text:&str)->core::fmt::Result{
        let end=self.len.checked_add(text.len()).ok_or(core::fmt::Error)?;
        let out=self.bytes.get_mut(self.len..end).ok_or(core::fmt::Error)?;
        out.copy_from_slice(text.as_bytes());self.len=end;Ok(())
    }
}
#[derive(Clone,Copy)]
struct TgsiSource(u8);
impl core::fmt::Display for TgsiSource{
    fn fmt(&self,f:&mut core::fmt::Formatter<'_>)->core::fmt::Result{
        if self.0<4{
            let lane=b"xyzw"[self.0 as usize]as char;
            write!(f,"IN[0].{lane}{lane}{lane}{lane}")
        }else{write!(f,"TEMP[{}].xxxx",self.0-4)}
    }
}
impl IoProgram{
    /// Encode a resource-free verified float4 shader in the VirGL TGSI
    /// dialect. The caller must supply the verified stage, 0=fragment,
    /// 1=vertex. This is not a general DXIL compiler or a hardware driver.
    /// The returned length includes a terminal NUL; failures return no code.
    pub fn emit_tgsi(&self,stage:u16,dst:&mut[u8])->Result<usize,Error>{
        use core::fmt::Write;
        if self.count>self.ops.len()||self.outputs.iter().any(|&v|usize::from(v)>=self.count+4){return Err(Error::Reference);}
        // Validate the complete program before emitting any bytes.
        for (i,&op) in self.ops[..self.count].iter().enumerate(){
            match op{
                FloatOp::Constant(bits) if f32::from_bits(bits).is_finite()=>{},
                FloatOp::Add(a,b)|FloatOp::Sub(a,b)|FloatOp::Mul(a,b) if usize::from(a)<i+4&&usize::from(b)<i+4=>{},
                _=>return Err(Error::Unsupported),
            }
        }
        let header=match stage{
            1=>"VERT\nDCL IN[0]\nDCL OUT[0], POSITION\n",
            0=>"FRAG\nPROPERTY FS_COORD_ORIGIN UPPER_LEFT\nDCL IN[0], POSITION, LINEAR\nDCL OUT[0], COLOR\n",
            _=>return Err(Error::Unsupported),
        };
        let mut out=TgsiWriter{bytes:dst,len:0};
        let result=(||->core::fmt::Result{
            out.write_str(header)?;
            if self.count!=0{writeln!(out,"DCL TEMP[0..{}]",self.count-1)?;}
            let mut immediates=0usize;
            for &op in &self.ops[..self.count]{
                if let FloatOp::Constant(bits)=op{
                    writeln!(out,"IMM[{immediates}] FLT32 {{0x{bits:08x}, 0x00000000, 0x00000000, 0x00000000}}")?;
                    immediates+=1;
                }
            }
            immediates=0;
            for (i,&op) in self.ops[..self.count].iter().enumerate(){
                match op{
                    FloatOp::Constant(_)=>{writeln!(out,"{i}: MOV TEMP[{i}].x, IMM[{immediates}].xxxx")?;immediates+=1;}
                    FloatOp::Add(a,b)=>writeln!(out,"{i}: ADD TEMP[{i}].x, {}, {}",TgsiSource(a),TgsiSource(b))?,
                    FloatOp::Sub(a,b)=>writeln!(out,"{i}: ADD TEMP[{i}].x, {}, -{}",TgsiSource(a),TgsiSource(b))?,
                    FloatOp::Mul(a,b)=>writeln!(out,"{i}: MUL TEMP[{i}].x, {}, {}",TgsiSource(a),TgsiSource(b))?,
                    _=>return Err(core::fmt::Error),
                }
            }
            for (i,&v) in self.outputs.iter().enumerate(){
                let lane=b"xyzw"[i]as char;writeln!(out,"{}: MOV OUT[0].{lane}, {}",self.count+i,TgsiSource(v))?;
            }
            writeln!(out,"{}: END",self.count+4)?;
            out.write_char('\0')
        })();
        if result.is_err(){out.bytes.fill(0);return Err(Error::Limit);}
        Ok(out.len)
    }
    pub fn lanes(&self)->Option<[u8;4]>{self.outputs.iter().all(|&i|i<4).then_some(self.outputs)}
    pub fn run(&self,input:[f32;4])->Result<[f32;4],Error>{
        self.run_with_cbv(input,None)
    }
    pub fn run_with_cbv(&self,input:[f32;4],cbv:Option<[f32;4]>)->Result<[f32;4],Error>{
        self.run_resources(input,cbv,None,None,None,0.0,0.0)
    }
    pub fn run_with_texture(&self,input:[f32;4],texture:TextureView<'_>)->Result<[f32;4],Error>{
        self.run_resources(input,None,Some(texture),None,None,0.0,0.0)
    }
    pub fn run_with_sampler(&self,input:[f32;4],texture:TextureView<'_>,filter:TextureFilter)->Result<[f32;4],Error>{
        self.run_with_addressed_sampler(input,texture,TextureSampler::clamp(filter))
    }
    pub fn run_with_addressed_sampler(&self,input:[f32;4],texture:TextureView<'_>,sampler:TextureSampler)->Result<[f32;4],Error>{
        self.run_resources(input,None,Some(texture),Some(sampler),None,0.0,0.0)
    }
    pub fn run_with_mip_sampler(&self,input:[f32;4],texture:TextureMipChain<'_>,sampler:TextureSampler)->Result<[f32;4],Error>{
        self.run_with_mip_sampler_limit(input,texture,sampler,f32::MAX)
    }
    pub fn run_with_mip_sampler_limit(&self,input:[f32;4],texture:TextureMipChain<'_>,sampler:TextureSampler,max_lod:f32)->Result<[f32;4],Error>{
        self.run_with_mip_sampler_range(input,texture,sampler,0.0,max_lod)
    }
    pub fn run_with_mip_sampler_range(&self,input:[f32;4],texture:TextureMipChain<'_>,sampler:TextureSampler,min_lod:f32,max_lod:f32)->Result<[f32;4],Error>{
        if !min_lod.is_finite()||!max_lod.is_finite()||min_lod<0.0||min_lod>max_lod{return Err(Error::Unsupported);}
        self.run_resources(input,None,None,Some(sampler),Some(texture),min_lod,max_lod)
    }
    fn run_resources(&self,input:[f32;4],cbv:Option<[f32;4]>,texture:Option<TextureView<'_>>,filter:Option<TextureSampler>,mips:Option<TextureMipChain<'_>>,min_lod:f32,max_lod:f32)->Result<[f32;4],Error>{
        if input.iter().any(|v|!v.is_finite()){return Err(Error::Unsupported);}
        let mut values=[0.0f32;36];values[..4].copy_from_slice(&input);
        for (i,&op) in self.ops[..self.count].iter().enumerate(){
            let get=|id:u8|values.get(usize::from(id)).copied().filter(|_|usize::from(id)<i+4).ok_or(Error::Reference);
            let v=match op{
                FloatOp::SampleMip{u,v,lod,lane}=>*mips.as_ref().ok_or(Error::Unsupported)?.sample_level(get(u)?,get(v)?,get(lod)?.clamp(min_lod,max_lod),filter.ok_or(Error::Unsupported)?)?.get(lane as usize).ok_or(Error::Reference)?,
                FloatOp::Sample{u,v,lane}=>*texture.as_ref().ok_or(Error::Unsupported)?.sample_addressed(get(u)?,get(v)?,filter.ok_or(Error::Unsupported)?)?.get(lane as usize).ok_or(Error::Reference)?,
                FloatOp::Texture{x,y,lane}=>texture.as_ref().ok_or(Error::Unsupported)?.load(x,y,lane)?,
                FloatOp::CBuffer(lane)=>*cbv.as_ref().ok_or(Error::Unsupported)?.get(lane as usize).ok_or(Error::Reference)?,
                FloatOp::Constant(bits)=>f32::from_bits(bits),
                FloatOp::Add(a,b)=>get(a)?+get(b)?,
                FloatOp::Sub(a,b)=>get(a)?-get(b)?,
                FloatOp::Mul(a,b)=>get(a)?*get(b)?,
            };
            if !v.is_finite(){return Err(Error::Unsupported);}
            values[i+4]=v;
        }
        Ok(self.outputs.map(|i|values[i as usize]))
    }
}
struct Body<'a,'t>{
    state:&'a mut State<'t>,io:StageIo,active:bool,seen:bool,declared:bool,
    local:bool,local_seen:bool,ty:Option<u16>,calls:usize,returned:bool,
    outputs:[u8;4],written:u8,ops:[FloatOp;32],op_count:usize,
    cbv:Option<[u64;2]>,texture:Option<[u64;2]>,sampled:bool,mipped:bool,precise:Option<shader_metadata::Precise>,attachment:bool,attachment_seen:bool,instructions:usize,attached:u64,
}
impl<'a,'t> Body<'a,'t>{
    fn new(state:&'a mut State<'t>,io:StageIo,precise:Option<shader_metadata::Precise>)->Self{
        Self{state,io,active:false,seen:false,declared:false,local:false,local_seen:false,
            cbv:None,texture:None,sampled:false,mipped:false,ty:None,calls:0,returned:false,outputs:[0;4],written:0,ops:[FloatOp::Constant(0);32],op_count:0,precise,attachment:false,attachment_seen:false,instructions:0,attached:0}
    }
    fn relative(&self,distance:u64)->Result<Value,Error>{
        if distance==0{return Err(Error::Reference);}
        let id=(self.state.count as u64).checked_sub(distance).ok_or(Error::Reference)?;
        self.state.value(id)
    }
    fn integer(&self,distance:u64,width:u32)->Result<u64,Error>{
        let Value::Integer{ty,bits}=self.relative(distance)? else{return Err(Error::Type);};
        if self.state.types.get(ty).ok_or(Error::Type)?.kind!=Kind::Integer(width){return Err(Error::Type);}
        Ok(bits)
    }
    fn event(&mut self,event:Event<'_>)->Result<(),Error>{
        match event{
            Event::Enter{block:12,parent:Some(8)}=>{
                if self.seen{return Err(Error::Structure);}
                self.seen=true;self.active=true;
            }
            Event::Exit{block:12} if self.active=>{
                if !self.returned||self.local||self.attachment{return Err(Error::Structure);}
                self.active=false;
            }
            Event::Enter{block:11,parent:Some(12)} if self.active=>{
                if !self.declared||self.local_seen||self.calls!=0||self.returned{return Err(Error::Structure);}
                self.local_seen=true;self.local=true;
            }
            Event::Exit{block:11} if self.local=>self.local=false,
            Event::Enter{block:16,parent:Some(12)} if self.active=>{
                if !self.returned||self.local||self.attachment_seen||self.precise.is_none(){return Err(Error::Unsupported);}
                self.attachment=true;self.attachment_seen=true;
            }
            Event::Exit{block:16} if self.attachment=>self.attachment=false,
            Event::Enter{..} if self.active=>return Err(Error::Unsupported),
            Event::Record(r) if self.active=>{
                if r.blob.is_some(){return Err(Error::Unsupported);}
                if self.attachment&&r.block==16{self.attach(r)?;}
                else if self.local&&r.block==11{self.constant(r)?;}
                else if r.block==12&&!self.local{self.instruction(r)?;}
                else{return Err(Error::Structure);}
            }
            _=>{}
        }
        Ok(())
    }
    fn constant(&mut self,r:Record<'_>)->Result<(),Error>{
        let a=r.operands;
        if r.code==1{
            if a.len()!=1{return Err(Error::Structure);}
            let ty=self.state.type_id(a[0])?;
            if !matches!(self.state.types.get(ty).unwrap().kind,Kind::Integer(1|8|32)|Kind::Float(32)){return Err(Error::Type);}
            self.ty=Some(ty);return Ok(());
        }
        let ty=self.ty.ok_or(Error::Structure)?;
        let kind=self.state.types.get(ty).ok_or(Error::Type)?.kind;
        if kind==Kind::Float(32){
            if r.code==3&&a.is_empty()&&self.sampled{return self.state.push(Value::Undef{ty});}
            let bits=match(r.code,a){(2,[])=>0,(6,[bits])=>u32::try_from(*bits).map_err(|_|Error::Type)?,_=>return Err(Error::Unsupported)};
            if !f32::from_bits(bits).is_finite(){return Err(Error::Unsupported);}
            let id=self.emit(FloatOp::Constant(bits))?;
            return self.state.push(Value::FloatExpr(id));
        }
        let Kind::Integer(w)=kind else{return Err(Error::Type);};
        let v=match(r.code,a){
            (2,[])=>Value::Integer{ty,bits:0},
            (3,[])=>Value::Undef{ty},
            (4,[raw]) if raw&1==0&&*raw>>w==0=>Value::Integer{ty,bits:raw>>1},
            _=>return Err(Error::Unsupported),
        };
        self.state.push(v)
    }
    fn emit(&mut self,op:FloatOp)->Result<u8,Error>{
        if self.op_count==self.ops.len(){return Err(Error::Limit);}
        let id=(self.op_count+4)as u8;self.ops[self.op_count]=op;self.op_count+=1;Ok(id)
    }
    fn float_ref(&self,distance:u64)->Result<u8,Error>{
        match self.relative(distance)?{Value::Lane(i)|Value::FloatExpr(i)=>Ok(i),_=>Err(Error::Type)}
    }
    fn attach(&mut self,r:Record<'_>)->Result<(),Error>{
        let [instruction,kind,node]=r.operands else{return Err(Error::Unsupported);};
        let p=self.precise.ok_or(Error::Unsupported)?;
        if r.code!=11||*kind!=p.kind||*node!=p.node||*instruction>=self.instructions as u64||*instruction>=64{return Err(Error::Unsupported);}
        let mask=1u64<<instruction;
        if self.attached&mask!=0{return Err(Error::Structure);}
        self.attached|=mask;Ok(())
    }
    fn instruction(&mut self,r:Record<'_>)->Result<(),Error>{
        let a=r.operands;
        if self.returned{return Err(Error::Structure);}
        if !self.declared{
            if r.code!=1||a!=[1]{return Err(Error::Unsupported);}
            self.declared=true;return Ok(());
        }
        self.instructions+=1;
        if r.code==10&&a.is_empty(){self.returned=true;return Ok(());}
        if r.code==2{
            // Accept strict binary32 operations only; no fast-math flags.
            let [left,right,op]=a else{return Err(Error::Unsupported);};
            let l=self.float_ref(*left)?;let r=self.float_ref(*right)?;
            let op=match op{0=>FloatOp::Add(l,r),1=>FloatOp::Sub(l,r),2=>FloatOp::Mul(l,r),_=>return Err(Error::Unsupported)};
            let id=self.emit(op)?;
            return self.state.push(Value::FloatExpr(id));
        }
        if r.code==26&&self.texture.is_some(){
            let [aggregate,lane]=a else{return Err(Error::Unsupported);};
            if *lane>=4{return Err(Error::Unsupported);}
            let op=match self.relative(*aggregate)?{
                Value::TextureRow{x,y} if !self.sampled=>FloatOp::Texture{x,y,lane:*lane as u8},
                Value::SampleRow{u,v,lod:None} if self.sampled=>FloatOp::Sample{u,v,lane:*lane as u8},
                Value::SampleRow{u,v,lod:Some(lod)} if self.mipped=>FloatOp::SampleMip{u,v,lod,lane:*lane as u8},
                _=>return Err(Error::Type),
            };
            let id=self.emit(op)?;
            return self.state.push(Value::FloatExpr(id));
        }
        if r.code==26&&self.cbv.is_some(){
            let [aggregate,lane]=a else{return Err(Error::Unsupported);};
            if *lane>=4||self.relative(*aggregate)?!=Value::CbRow{return Err(Error::Type);}
            let id=self.emit(FloatOp::CBuffer(*lane as u8))?;
            return self.state.push(Value::FloatExpr(id));
        }
        if r.code!=34||a.len()<5||a[0]!=0||a[1]!=32768{return Err(Error::Unsupported);}
        if self.calls>=32{return Err(Error::Limit);}
        self.calls+=1;
        let callee=(self.state.count as u64).checked_sub(a[3]).ok_or(Error::Reference)?;
        if a[3]==0{return Err(Error::Reference);}
        let Value::Function{signature,declaration:true,cc:0}=self.state.value(callee)? else{return Err(Error::Type);};
        if u64::from(signature)!=a[2]{return Err(Error::Type);}
        let opcode=self.integer(a[4],32)?;
        if let Some([create,load])=self.texture{
            if callee==create{
                if a.len()!=9||opcode!=57||self.integer(a[6],32)?!=0||
                    self.integer(a[7],32)?!=0||self.integer(a[8],1)?!=0{return Err(Error::Unsupported);}
                return self.state.push(match self.integer(a[5],8)?{0=>Value::TextureHandle,3 if self.sampled=>Value::SamplerHandle,_=>return Err(Error::Unsupported)});
            }
            if callee==load&&self.sampled{
                if a.len()!=15||opcode!=62||self.relative(a[5])?!=Value::TextureHandle||self.relative(a[6])?!=Value::SamplerHandle{return Err(Error::Unsupported);}
                let u=self.float_ref(a[7])?;let v=self.float_ref(a[8])?;
                for &operand in &a[9..11]{
                    let Value::Undef{ty}=self.relative(operand)?else{return Err(Error::Unsupported);};
                    if self.state.types.get(ty).ok_or(Error::Type)?.kind!=Kind::Float(32){return Err(Error::Type);}
                }
                for &operand in &a[11..14]{match self.relative(operand)?{
                    Value::Undef{ty} if self.state.types.get(ty).ok_or(Error::Type)?.kind==Kind::Integer(32)=>{},
                    _ if self.integer(operand,32)?==0=>{},_=>return Err(Error::Unsupported),
                }}
                let lod=self.float_ref(a[14])?;
                if self.mipped{return self.state.push(Value::SampleRow{u,v,lod:Some(lod)});}
                if lod<4||self.ops.get(usize::from(lod)-4)!=Some(&FloatOp::Constant(0)){return Err(Error::Unsupported);}
                return self.state.push(Value::SampleRow{u,v,lod:None});
            }
            if callee==load{
                if a.len()!=13||opcode!=66||self.relative(a[5])?!=Value::TextureHandle||self.integer(a[6],32)?!=0{return Err(Error::Unsupported);}
                let x=u16::try_from(self.integer(a[7],32)?).map_err(|_|Error::Unsupported)?;
                let y=u16::try_from(self.integer(a[8],32)?).map_err(|_|Error::Unsupported)?;
                for &operand in &a[9..]{
                    let Value::Undef{ty}=self.relative(operand)?else{return Err(Error::Unsupported);};
                    if self.state.types.get(ty).ok_or(Error::Type)?.kind!=Kind::Integer(32){return Err(Error::Type);}
                }
                return self.state.push(Value::TextureRow{x,y});
            }
        }
        if let Some([create,load])=self.cbv{
            if callee==create{
                if a.len()!=9||opcode!=57||self.integer(a[5],8)?!=2||self.integer(a[6],32)?!=0||
                    self.integer(a[7],32)?!=0||self.integer(a[8],1)?!=0{return Err(Error::Unsupported);}
                return self.state.push(Value::CbHandle);
            }
            if callee==load{
                if a.len()!=7||opcode!=59||self.relative(a[5])?!=Value::CbHandle||self.integer(a[6],32)?!=0{return Err(Error::Unsupported);}
                return self.state.push(Value::CbRow);
            }
        }
        if a.len()!=9{return Err(Error::Unsupported);}
        if self.integer(a[5],32)?!=0||self.integer(a[6],32)?!=0{return Err(Error::Unsupported);}
        let column=self.integer(a[7],8)?;
        if column>=4{return Err(Error::Reference);}
        if callee==self.io.load&&opcode==4{
            let Value::Undef{ty}=self.relative(a[8])? else{return Err(Error::Unsupported);};
            if self.state.types.get(ty).ok_or(Error::Type)?.kind!=Kind::Integer(32){return Err(Error::Type);}
            self.state.push(Value::Lane(column as u8))?;
        }else if callee==self.io.store&&opcode==5{
            let input=self.float_ref(a[8])?;
            let bit=1u8<<column;
            if self.written&bit!=0{return Err(Error::Structure);}
            self.outputs[column as usize]=input;self.written|=bit;
        }else{return Err(Error::Unsupported);}
        Ok(())
    }
    fn finish(&self)->Result<IoProgram,Error>{
        if !self.seen||self.active||!self.declared||!self.returned||self.written!=15{return Err(Error::Structure);}
        Ok(IoProgram{outputs:self.outputs,ops:self.ops,count:self.op_count})
    }
}
pub fn compile_stage_io(bytes:&[u8],m:&shader_metadata::Summary,major:u8,minor:u8,sig:&crate::shader_signature::StageSignatures<'_>)->Result<IoProgram,Error>{
    compile_io(bytes,m,major,minor,sig,false,false,false,false)
}
pub fn compile_stage_cbv(bytes:&[u8],m:&shader_metadata::Summary,major:u8,minor:u8,sig:&crate::shader_signature::StageSignatures<'_>)->Result<IoProgram,Error>{
    if m.stage!=0{return Err(Error::Unsupported);}
    compile_io(bytes,m,major,minor,sig,true,false,false,false)
}
pub fn compile_stage_texture(bytes:&[u8],m:&shader_metadata::Summary,major:u8,minor:u8,sig:&crate::shader_signature::StageSignatures<'_>)->Result<IoProgram,Error>{
    inspect_texture_binding(bytes,m,major,minor)?;
    compile_io(bytes,m,major,minor,sig,false,true,false,false)
}
pub fn compile_stage_sampled(bytes:&[u8],m:&shader_metadata::Summary,major:u8,minor:u8,sig:&crate::shader_signature::StageSignatures<'_>)->Result<IoProgram,Error>{
    inspect_texture_kind(bytes,m,major,minor,true)?;
    compile_io(bytes,m,major,minor,sig,false,true,true,false)
}
/// Offline mip-enabled shader compiler. Native PSO construction retains
/// compile_stage_sampled and its strict mip-zero instruction policy.
pub fn compile_stage_mipped(bytes:&[u8],m:&shader_metadata::Summary,major:u8,minor:u8,sig:&crate::shader_signature::StageSignatures<'_>)->Result<IoProgram,Error>{
    inspect_texture_kind(bytes,m,major,minor,true)?;
    compile_io(bytes,m,major,minor,sig,false,true,true,true)
}
fn compile_io(bytes:&[u8],m:&shader_metadata::Summary,major:u8,minor:u8,sig:&crate::shader_signature::StageSignatures<'_>,cbv:bool,texture:bool,sampled:bool,mipped:bool)->Result<IoProgram,Error>{
    if major!=6||minor!=0{return Err(Error::Unsupported);}
    let types=shader_types::inspect(bytes).map_err(Error::Types)?;
    let mut state=State::new(&types);let mut error=None;
    shader_bitstream::inspect_events(bytes,|e|{if error.is_none(){error=state.event(e).err();}}).map_err(Error::Stream)?;
    if let Some(e)=error{return Err(e);}
    state.finish(m,major,minor)?;
    let rows=if sampled{shader_metadata::inspect_sampled_signatures(bytes,m.stage)}else if texture{shader_metadata::inspect_texture_signatures(bytes,m.stage)}else if cbv{shader_metadata::inspect_cbuffer_signatures(bytes,m.stage)}else{shader_metadata::inspect_signatures(bytes,m.stage)}.map_err(|_|Error::Entry)?;
    let cbv_intrinsics=if cbv{
        let row=shader_metadata::inspect_cbuffer(bytes,m.stage).map_err(|_|Error::Entry)?;
        inspect_cbuffer_types(bytes,&row)?;
        Some(state.cbv_intrinsics(&row)?)
    }else{None};
    state.validate_signatures(&rows,sig)?;
    let io=state.stage_io()?;
    if let Some(p)=m.precise{if state.integer32(p.value,p.ty)?!=1{return Err(Error::Unsupported);}}
    let mut body=Body::new(&mut state,io,m.precise);
    body.cbv=cbv_intrinsics;
    body.sampled=sampled;body.mipped=mipped;
    if texture{body.texture=Some(body.state.texture_intrinsics(sampled)?);}
    shader_bitstream::inspect_events(bytes,|e|{if error.is_none(){error=body.event(e).err();}}).map_err(Error::Stream)?;
    if let Some(e)=error{return Err(e);}
    body.finish()
}
#[cfg(test)]
mod io_tests{
    use super::*;
    #[test]fn texture_view_is_bounded_row_major_and_finite(){
        let mut ops=[FloatOp::Constant(0);32];
        for i in 0..4{ops[i]=FloatOp::Texture{x:1,y:2,lane:i as u8};ops[4+i]=FloatOp::Add(i as u8,4+i as u8);}
        let p=IoProgram{outputs:[8,9,10,11],ops,count:8};
        let mut texels=[[0.0;4];6];texels[5]=[0.5,1.0,2.0,4.0];
        assert_eq!(p.run([1.0,2.0,3.0,4.0]),Err(Error::Unsupported));
        assert_eq!(p.run_with_texture([1.0,2.0,3.0,4.0],TextureView::new(2,3,&texels).unwrap()),Ok([1.5,3.0,5.0,8.0]));
        assert_eq!(p.run_with_texture([1.0;4],TextureView::new(3,2,&texels).unwrap()),Err(Error::Reference));
        assert!(TextureView::new(0,3,&texels).is_err());
        assert!(TextureView::new(2,2,&texels).is_err());
        texels[5][0]=f32::NAN;
        assert_eq!(p.run_with_texture([1.0;4],TextureView::new(2,3,&texels).unwrap()),Err(Error::Unsupported));
    }
    #[test]fn sampled_operations_require_an_explicit_sampler(){
        let mut ops=[FloatOp::Constant(0);32];for i in 0..4{ops[i]=FloatOp::Sample{u:0,v:1,lane:i as u8};}
        let p=IoProgram{outputs:[4,5,6,7],ops,count:4};let image=[[0.0;4],[1.0;4]];let t=TextureView::new(2,1,&image).unwrap();
        assert_eq!(p.run_with_texture([0.5;4],t),Err(Error::Unsupported));
        assert_eq!(p.run_with_sampler([0.5;4],t,TextureFilter::Point),Ok([1.0;4]));
        assert_eq!(p.run_with_sampler([0.5;4],t,TextureFilter::Linear),Ok([0.5;4]));
    }
    #[test]fn point_and_linear_clamp_have_exact_texel_center_oracles(){
        use TextureFilter::{Point,Linear};
        let pixels=[[0.0,0.0,0.0,1.0],[1.0,0.0,0.0,1.0],[0.0,1.0,0.0,1.0],[1.0,1.0,1.0,1.0]];
        let t=TextureView::new(2,2,&pixels).unwrap();
        for (u,v,i) in [(0.25,0.25,0),(0.75,0.25,1),(0.25,0.75,2),(0.75,0.75,3)]{
            assert_eq!(t.sample_clamp(u,v,Point),Ok(pixels[i]));
            assert_eq!(t.sample_clamp(u,v,Linear),Ok(pixels[i]));
        }
        assert_eq!(t.sample_clamp(0.5,0.5,Point),Ok(pixels[3]));
        assert_eq!(t.sample_clamp(0.5,0.5,Linear),Ok([0.5,0.5,0.25,1.0]));
        assert_eq!(t.sample_clamp(0.5,0.25,Linear),Ok([0.5,0.0,0.0,1.0]));
        assert_eq!(t.sample_clamp(-f32::MAX,f32::MAX,Linear),Ok(pixels[2]));
        assert_eq!(t.sample_clamp(1.0,1.0,Point),Ok(pixels[3]));
        assert_eq!(t.sample_clamp(f32::NAN,0.0,Point),Err(Error::Unsupported));
        assert_eq!(t.sample_clamp(0.0,f32::INFINITY,Linear),Err(Error::Unsupported));
    }
    #[test]fn addressing_modes_handle_seams_and_signed_coordinates(){
        use TextureAddress::{Clamp,Wrap,Mirror,Border};
        use TextureFilter::{Point,Linear};
        let pixels=[[0.0;4],[1.0;4]];
        let t=TextureView::new(2,1,&pixels).unwrap();
        let sample=|u,mode,filter|t.sample_addressed(u,0.5,TextureSampler{filter,u:mode,v:Clamp,border:[0.25;4]});
        assert_eq!(sample(1.25,Wrap,Point),Ok([0.0;4]));
        assert_eq!(sample(-0.25,Wrap,Point),Ok([1.0;4]));
        assert_eq!(sample(-f32::from_bits(1),Wrap,Point),Ok([1.0;4]));
        for c in [0.0,1.0,-1.0,2.0,f32::MAX,-f32::MAX]{
            assert_eq!(sample(c,Wrap,Linear),Ok([0.5;4]));
        }
        assert_eq!(sample(1.25,Mirror,Point),Ok([1.0;4]));
        assert_eq!(sample(-0.25,Mirror,Point),Ok([0.0;4]));
        assert_eq!(sample(1.0,Mirror,Linear),Ok([1.0;4]));
        assert_eq!(sample(2.0,Mirror,Linear),Ok([0.0;4]));
        assert_eq!(sample(16777215.0,Mirror,Point),Ok([1.0;4]));
        assert_eq!(sample(f32::MAX,Mirror,Point),Ok([0.0;4]));
        assert_eq!(sample(1.0,Border,Point),Ok([0.25;4]));
        assert_eq!(sample(-2.0,Border,Linear),Ok([0.25;4]));
        assert_eq!(sample(0.0,Border,Linear),Ok([0.125;4]));
        assert_eq!(sample(1.0,Border,Linear),Ok([0.625;4]));
        assert_eq!(sample(f32::NAN,Wrap,Point),Err(Error::Unsupported));
    }
    #[test]fn addressed_shader_sampling_is_per_axis_and_bounded(){
        use TextureAddress::{Wrap,Border,Mirror};
        use TextureFilter::{Point,Linear};
        let image=TextureView::rgba8(2,2,&[0,0,0,255,255,0,0,255,0,255,0,255,255,255,255,255]).unwrap();
        let sampler=TextureSampler{filter:Linear,u:Wrap,v:Border,border:[0.0;4]};
        assert_eq!(image.sample_addressed(0.0,0.0,sampler),Ok([0.25,0.0,0.0,0.5]));
        let mut ops=[FloatOp::Constant(0);32];
        for i in 0..4{ops[i]=FloatOp::Sample{u:0,v:1,lane:i as u8};}
        let p=IoProgram{outputs:[4,5,6,7],ops,count:4};
        assert_eq!(p.run_with_addressed_sampler([0.0,0.0,0.0,1.0],image,sampler),Ok([0.25,0.0,0.0,0.5]));
        let one=TextureView::new(1,1,&[[1.0;4]]).unwrap();
        let repeat=TextureSampler{filter:Linear,u:Mirror,v:Wrap,border:[0.0;4]};
        assert_eq!(one.sample_addressed(-100.75,5.25,repeat),Ok([1.0;4]));
        let invalid=TextureSampler{filter:Point,border:[f32::NAN;4],..repeat};
        assert_eq!(one.sample_addressed(0.5,0.5,invalid),Err(Error::Unsupported));
    }
    #[test]fn tgsi_lowering_validates_operations_and_output_budget(){
        let mut ops=[FloatOp::Constant(0);32];
        ops[0]=FloatOp::Constant(0.5f32.to_bits());ops[1]=FloatOp::Mul(0,4);ops[2]=FloatOp::Sub(5,1);ops[3]=FloatOp::Add(6,2);
        let p=IoProgram{outputs:[7,1,2,3],ops,count:4};
        let mut text=[0u8;1024];let n=p.emit_tgsi(0,&mut text).unwrap();
        assert_eq!(text[n-1],0);
        let code=core::str::from_utf8(&text[..n-1]).unwrap();
        assert!(code.starts_with("FRAG\n"));assert!(code.contains("0x3f000000"));
        assert!(code.contains("MUL TEMP[1].x, IN[0].xxxx, TEMP[0].xxxx"));
        assert!(code.contains("ADD TEMP[2].x, TEMP[1].xxxx, -IN[0].yyyy"));
        assert!(code.contains("MOV OUT[0].x, TEMP[3].xxxx"));
        let mut short=[0xa5u8;32];assert_eq!(p.emit_tgsi(0,&mut short),Err(Error::Limit));assert_eq!(short,[0;32]);
        assert!(p.emit_tgsi(2,&mut text).is_err());
        let mut bad=p;bad.ops[0]=FloatOp::CBuffer(0);assert!(bad.emit_tgsi(0,&mut text).is_err());
        bad=p;bad.ops[0]=FloatOp::Add(4,0);assert!(bad.emit_tgsi(1,&mut text).is_err());
        bad=p;bad.outputs[0]=36;assert!(bad.emit_tgsi(0,&mut text).is_err());
    }
    #[test]fn explicit_mip_chain_sizes_and_lod_are_bounded(){
        let mut pixels=[0u8;27];pixels[24]=255;pixels[25]=128;pixels[26]=64;
        // 4x5 = 20, 2x2 = 4, 1x1 = 1, so use exactly 25 bytes.
        let chain=TextureMipChain::new(4,5,3,TextureFormat::R8,&pixels[..25]).unwrap();
        let point=TextureSampler::clamp(TextureFilter::Point);let linear=TextureSampler::clamp(TextureFilter::Linear);
        assert_eq!(chain.sample_level(0.5,0.5,1.0,point),Ok([0.0,0.0,0.0,1.0]));
        assert_eq!(chain.sample_level(0.5,0.5,1.5,point),Ok([1.0,0.0,0.0,1.0]));
        assert_eq!(chain.sample_level(0.5,0.5,1.5,linear),Ok([0.5,0.0,0.0,1.0]));
        assert_eq!(chain.sample_level(0.5,0.5,f32::MAX,linear),Ok([1.0,0.0,0.0,1.0]));
        assert_eq!(chain.sample_level(0.5,0.5,f32::NAN,linear),Err(Error::Unsupported));
        let mut ops=[FloatOp::Constant(0);32];for i in 0..4{ops[i]=FloatOp::SampleMip{u:0,v:1,lod:2,lane:i as u8};}
        let program=IoProgram{outputs:[4,5,6,7],ops,count:4};
        assert_eq!(program.run_with_mip_sampler([0.5,0.5,1.5,1.0],chain,linear),Ok([0.5,0.0,0.0,1.0]));
        assert_eq!(program.run_with_mip_sampler_range([0.5,0.5,0.0,1.0],chain,linear,1.5,2.0),Ok([0.5,0.0,0.0,1.0]));
        assert_eq!(program.run_with_mip_sampler_range([0.5,0.5,2.0,1.0],chain,linear,0.0,1.5),Ok([0.5,0.0,0.0,1.0]));
        assert!(program.run_with_mip_sampler_range([0.5;4],chain,linear,2.0,1.0).is_err());
        assert_eq!(program.run_with_sampler([0.5,0.5,1.5,1.0],chain.level(0).unwrap(),TextureFilter::Linear),Err(Error::Unsupported));
        assert!(chain.level(3).is_err());assert!(TextureMipChain::new(4,5,3,TextureFormat::R8,&pixels).is_err());
        assert!(TextureMipChain::new(1,1,2,TextureFormat::R8,&[0;2]).is_err());
    }
    #[test]fn unorm_formats_decode_without_out_of_bounds_reads(){
        let sampler=TextureSampler::clamp(TextureFilter::Point);
        for (format,raw,expected) in [
            (TextureFormat::Bgra8,&[64,128,255,0][..],[1.0,128.0/255.0,64.0/255.0,0.0]),
            (TextureFormat::Rg8,&[255,128][..],[1.0,128.0/255.0,0.0,1.0]),
            (TextureFormat::R8,&[128][..],[128.0/255.0,0.0,0.0,1.0]),
        ]{
            assert_eq!(TextureView::unorm(1,1,raw,format).unwrap().sample_addressed(0.5,0.5,sampler),Ok(expected));
            assert!(TextureView::unorm(1,1,&raw[..raw.len()-1],format).is_err());
        }
        assert_eq!(TextureFormat::dxgi(87),Some(TextureFormat::Bgra8));assert_eq!(TextureFormat::dxgi(0),None);
    }
    #[test]fn filtering_unorm_non_square_and_degenerate_images(){
        use TextureFilter::{Point,Linear};
        let bytes=[0,0,0,255,255,0,0,255,0,255,0,255,255,255,255,255,0,0,255,255,255,0,255,255];
        let t=TextureView::rgba8(2,3,&bytes).unwrap();
        assert_eq!(t.sample_clamp(0.75,5.0/6.0,Point),Ok([1.0,0.0,1.0,1.0]));
        assert_eq!(t.sample_clamp(0.5,0.5,Linear),Ok([0.5,1.0,0.5,1.0]));
        assert_eq!(t.sample_clamp(0.5,1.0,Linear),Ok([0.5,0.0,1.0,1.0]));
        assert!(TextureView::rgba8(2,3,&bytes[..23]).is_err());
        let one=TextureView::rgba8(1,1,&[64,128,255,0]).unwrap();
        for filter in [Point,Linear]{
            assert_eq!(one.sample_clamp(0.3,0.9,filter),Ok([64.0/255.0,128.0/255.0,1.0,0.0]));
        }
        let row=[[0.0;4],[1.0;4]];
        assert_eq!(TextureView::new(1,2,&row).unwrap().sample_clamp(0.8,0.5,Linear),Ok([0.5;4]));
    }
    #[test]fn filtering_rejects_only_participating_nonfinite_values(){
        use TextureFilter::{Point,Linear};
        let texels=[[1.0;4],[f32::NAN;4]];
        let t=TextureView::new(2,1,&texels).unwrap();
        assert_eq!(t.sample_clamp(0.25,0.5,Linear),Ok([1.0;4]));
        assert_eq!(t.sample_clamp(0.5,0.5,Linear),Err(Error::Unsupported));
        assert_eq!(t.sample_clamp(0.75,0.5,Point),Err(Error::Unsupported));
        let extremes=[[f32::MAX;4],[-f32::MAX;4]];
        let t=TextureView::new(2,1,&extremes).unwrap();
        assert_eq!(t.sample_clamp(0.5,0.5,Linear),Ok([0.0;4]));
    }
    #[test]fn cbv_values_are_explicit_bounded_and_finite(){
        let mut ops=[FloatOp::Constant(0);32];
        for i in 0..4{ops[i]=FloatOp::CBuffer(i as u8);ops[4+i]=FloatOp::Mul(i as u8,4+i as u8);}
        let p=IoProgram{outputs:[8,9,10,11],ops,count:8};
        assert_eq!(p.run([2.0,3.0,4.0,1.0]),Err(Error::Unsupported));
        assert_eq!(p.run_with_cbv([2.0,3.0,4.0,1.0],Some([0.5,2.0,3.0,1.0])),Ok([1.0,6.0,12.0,1.0]));
        assert_eq!(p.run_with_cbv([2.0,3.0,4.0,1.0],Some([f32::NAN,2.0,3.0,1.0])),Err(Error::Unsupported));
    }
    #[test]fn arithmetic_is_ordered_and_finite(){
        let mut ops=[FloatOp::Constant(0);32];
        ops[0]=FloatOp::Add(0,1);ops[1]=FloatOp::Mul(4,2);ops[2]=FloatOp::Sub(5,3);
        let p=IoProgram{outputs:[4,5,6,3],ops,count:3};
        assert_eq!(p.run([2.0,3.0,4.0,1.0]),Ok([5.0,20.0,19.0,1.0]));
        assert_eq!(p.run([f32::MAX,f32::MAX,4.0,1.0]),Err(Error::Unsupported));
        assert_eq!(p.lanes(),None);
    }
    #[test]fn float4_mapping_is_finite_and_ordered(){
        let p=IoProgram{outputs:[1,0,2,3],ops:[FloatOp::Constant(0);32],count:0};
        assert_eq!(p.run([0.25,0.5,0.75,1.0]),Ok([0.5,0.25,0.75,1.0]));
        assert_eq!(p.run([0.0,f32::NAN,0.0,1.0]),Err(Error::Unsupported));
    }
}
