//! Restricted legacy DXIL module metadata graph reader.
//! LLVM bitcode metadata records 1/2/3 allocate IDs; NAME/NAMED_NODE
//! and KIND records do not. Node operands are one-based (zero is null);
//! named-node operands are zero-based. Unknown encodings are refused.
//! No LLVM value/type resolution or shader execution is claimed.
use crate::shader_bitstream::{self,Event,Record};
const MAX_NODES:usize=256;
const MAX_FIELDS:usize=32;
const MAX_STRING:usize=128;
const MAX_NAMES:usize=32;
const MAX_BLOCKS:usize=8;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Bitstream(shader_bitstream::Error),Budget,Structure,Encoding,Reference,Missing,Stage}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Item{String,Value,Node}
#[derive(Clone,Copy)]
struct Entry{kind:Item,fields:[u64;MAX_STRING],len:usize}
const EMPTY:Entry=Entry{kind:Item::Node,fields:[0;MAX_STRING],len:0};
impl Entry{
    fn new(kind:Item,fields:&[u64])->Result<Self,Error>{
        if fields.len()>MAX_STRING{return Err(Error::Budget);}
        let mut e=EMPTY;e.kind=kind;e.len=fields.len();e.fields[..e.len].copy_from_slice(fields);Ok(e)
    }
    fn fields(&self)->&[u64]{&self.fields[..self.len]}
    fn is_text(&self,text:&[u8])->bool{
        self.kind==Item::String&&self.len==text.len()&&self.fields().iter().zip(text).all(|(&a,&b)|a==u64::from(b))
    }
}
#[derive(Clone,Copy)]
struct Named{name:Entry,refs:[u64;MAX_FIELDS],len:usize}
const EMPTY_NAME:Named=Named{name:EMPTY,refs:[0;MAX_FIELDS],len:0};
struct Graph{
    items:[Entry;MAX_NODES],count:usize,names:[Named;MAX_NAMES],name_count:usize,
    pending:Option<Entry>,active:bool,blocks:usize,kinds:[bool;256],precise_kind:Option<u64>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct TypedValue{pub ty:u64,pub value:u64}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct SignatureRow{pub name:[u8;MAX_STRING],pub len:usize,pub fields:[TypedValue;9],pub extension:Option<[TypedValue;2]>}
impl SignatureRow{pub fn name(&self)->&str{core::str::from_utf8(&self.name[..self.len]).unwrap_or("")}}
/// Unresolved typed metadata operands. This does not authorize a resource read.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct CBufferRow{
    pub symbol:TypedValue,
    pub name:[u8;MAX_STRING],pub len:usize,
    // Resource ID, register space, first register, range size, byte size.
    pub fields:[TypedValue;5],
}
/// Single typed SRV declaration, with all numeric values still unresolved.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct TextureRow{
    pub symbol:TypedValue,
    pub name:[u8;MAX_STRING],pub len:usize,
    // Resource ID, space, first register, range, shape, samples, tag, component.
    pub fields:[TypedValue;8],
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct SamplerRow{pub symbol:TypedValue,pub fields:[TypedValue;5]}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Precise{pub kind:u64,pub node:u64,pub ty:u64,pub value:u64}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Summary{
    pub nodes:usize,pub named_nodes:usize,pub stage:u16,
    pub entry_name:[u8;MAX_STRING],pub entry_name_len:usize,
    pub function_type_id:u64,pub function_value_id:u64,
    pub model_major_value_id:u64,pub model_minor_value_id:u64,
    pub model_major_type_id:u64,pub model_minor_type_id:u64,
    pub precise:Option<Precise>,
}
impl Summary{
    pub fn entry_name(&self)->&str{core::str::from_utf8(&self.entry_name[..self.entry_name_len]).unwrap_or("")}
}
impl Graph{
    fn new()->Self{Self{items:[EMPTY;MAX_NODES],count:0,names:[EMPTY_NAME;MAX_NAMES],name_count:0,pending:None,active:false,blocks:0,kinds:[false;256],precise_kind:None}}
    fn event(&mut self,event:Event<'_>)->Result<(),Error>{
        match event{
            Event::Enter{block:15,parent:Some(8)}=>{
                if self.active{return Err(Error::Structure);}
                if self.blocks==MAX_BLOCKS{return Err(Error::Budget);}
                self.blocks+=1;self.active=true;
            }
            Event::Enter{..} if self.active=>return Err(Error::Structure),
            Event::Exit{block:15} if self.active=>{
                if self.pending.is_some(){return Err(Error::Structure);}
                self.active=false;
            }
            Event::Record(r) if self.active&&r.block==15=>self.record(r)?,
            _=>{}
        }
        Ok(())
    }
    fn record(&mut self,r:Record<'_>)->Result<(),Error>{
        if r.blob.is_some(){return Err(Error::Encoding);}
        if self.pending.is_some()&&r.code!=10{return Err(Error::Structure);}
        let f=r.operands;
        let text_ok=|s:&[u64]|!s.is_empty()&&s.len()<=MAX_STRING&&s.iter().all(|&c|(32..=126).contains(&c));
        let kind=match r.code{
            1 if f.is_empty()||text_ok(f)=>Item::String,
            2 if f.len()==2=>Item::Value,
            3 if f.len()<=MAX_FIELDS=>Item::Node,
            4 if text_ok(f)=>{
                let e=Entry::new(Item::String,f)?;
                if self.names[..self.name_count].iter().any(|n|n.name.fields()==f){return Err(Error::Structure);}
                self.pending=Some(e);return Ok(());
            }
            10=>{
                let name=self.pending.take().ok_or(Error::Structure)?;
                if self.name_count>=MAX_NAMES||f.len()>MAX_FIELDS{return Err(Error::Budget);}
                let mut n=EMPTY_NAME;n.name=name;n.len=f.len();n.refs[..n.len].copy_from_slice(f);
                self.names[self.name_count]=n;self.name_count+=1;return Ok(());
            }
            6 if f.len()>=2&&text_ok(&f[1..])=>{
                let id=usize::try_from(f[0]).map_err(|_|Error::Budget)?;
                let seen=self.kinds.get_mut(id).ok_or(Error::Budget)?;
                if *seen{return Err(Error::Structure);}
                *seen=true;
                if f[1..].iter().copied().eq(b"dx.precise".iter().map(|&b|u64::from(b))){
                    if self.precise_kind.replace(f[0]).is_some(){return Err(Error::Structure);}
                }
                return Ok(());
            },
            _=>return Err(Error::Encoding),
        };
        if self.count>=MAX_NODES{return Err(Error::Budget);}
        self.items[self.count]=Entry::new(kind,f)?;self.count+=1;Ok(())
    }
    fn item(&self,id:u64,kind:Item)->Result<&Entry,Error>{
        let id=usize::try_from(id).map_err(|_|Error::Reference)?;
        let e=self.items[..self.count].get(id).ok_or(Error::Reference)?;
        if e.kind!=kind{return Err(Error::Reference);}
        Ok(e)
    }
    fn operand(&self,id:u64,kind:Item)->Result<&Entry,Error>{self.item(id.checked_sub(1).ok_or(Error::Reference)?,kind)}
    fn named(&self,name:&[u8])->Result<&Entry,Error>{
        let n=self.names[..self.name_count].iter().find(|n|n.name.is_text(name)).ok_or(Error::Missing)?;
        if n.len!=1{return Err(Error::Structure);}
        self.item(n.refs[0],Item::Node)
    }
    fn typed(&self,id:u64)->Result<TypedValue,Error>{
        let v=self.operand(id,Item::Value)?;
        Ok(TypedValue{ty:v.fields[0],value:v.fields[1]})
    }
    fn signature_row(&self,id:u64)->Result<SignatureRow,Error>{
        let list=self.operand(id,Item::Node)?;
        let [row]=list.fields()else{return Err(Error::Structure);};
        let row=self.operand(*row,Item::Node)?;
        let [element,name,component,semantic,indices,interp,rows,cols,start,col,extension]=row.fields()else{return Err(Error::Structure);};
        let name=self.operand(*name,Item::String)?;
        let mut bytes=[0;MAX_STRING];
        for (out,&c) in bytes.iter_mut().zip(name.fields()){*out=c as u8;}
        let indices=self.operand(*indices,Item::Node)?;
        let [index]=indices.fields()else{return Err(Error::Structure);};
        let fields=[*element,*component,*semantic,*index,*interp,*rows,*cols,*start,*col].map(|id|self.typed(id));
        let [a,b,c,d,e,f,g,h,i]=fields;
        let extension=if *extension==0{None}else{
            let ext=self.operand(*extension,Item::Node)?;
            let [tag,value]=ext.fields()else{return Err(Error::Structure);};
            Some([self.typed(*tag)?,self.typed(*value)?])
        };
        Ok(SignatureRow{name:bytes,len:name.len,fields:[a?,b?,c?,d?,e?,f?,g?,h?,i?],extension})
    }
    fn single_cbuffer(&self)->Result<CBufferRow,Error>{
        let entry=self.named(b"dx.entryPoints")?;
        let [_,_,_,resources,_]=entry.fields()else{return Err(Error::Structure);};
        let root=self.operand(*resources,Item::Node)?;
        // Require the same resource node in the entry and module metadata.
        let named=self.names[..self.name_count].iter().find(|n|n.name.is_text(b"dx.resources")).ok_or(Error::Missing)?;
        if named.len!=1||named.refs[0].checked_add(1)!=Some(*resources){return Err(Error::Structure);}
        let [0,0,cbvs,0]=root.fields()else{return Err(Error::Structure);};
        let list=self.operand(*cbvs,Item::Node)?;
        let [row]=list.fields()else{return Err(Error::Structure);};
        let row=self.operand(*row,Item::Node)?;
        let [id,symbol,name,space,first,count,size,0]=row.fields()else{return Err(Error::Structure);};
        let name=self.operand(*name,Item::String)?;
        let mut bytes=[0;MAX_STRING];
        for (out,&c) in bytes.iter_mut().zip(name.fields()){*out=c as u8;}
        Ok(CBufferRow{symbol:self.typed(*symbol)?,name:bytes,len:name.len,
            fields:[self.typed(*id)?,self.typed(*space)?,self.typed(*first)?,self.typed(*count)?,self.typed(*size)?]})
    }
    fn single_texture(&self)->Result<TextureRow,Error>{Ok(self.texture_resources(false)?.0)}
    fn texture_resources(&self,sampled:bool)->Result<(TextureRow,Option<SamplerRow>),Error>{
        let entry=self.named(b"dx.entryPoints")?;
        let [_,_,_,resources,_]=entry.fields()else{return Err(Error::Structure);};
        let root=self.operand(*resources,Item::Node)?;
        let named=self.names[..self.name_count].iter().find(|n|n.name.is_text(b"dx.resources")).ok_or(Error::Missing)?;
        if named.len!=1||named.refs[0].checked_add(1)!=Some(*resources){return Err(Error::Structure);}
        let [srvs,0,0,samplers]=root.fields()else{return Err(Error::Structure);};
        if sampled!=(*samplers!=0){return Err(Error::Structure);}
        let sampler=if sampled{
            let list=self.operand(*samplers,Item::Node)?;
            let [row]=list.fields()else{return Err(Error::Structure);};
            let row=self.operand(*row,Item::Node)?;
            let [id,symbol,name,space,first,count,kind,0]=row.fields()else{return Err(Error::Structure);};
            self.operand(*name,Item::String)?;
            Some(SamplerRow{symbol:self.typed(*symbol)?,fields:[self.typed(*id)?,self.typed(*space)?,self.typed(*first)?,self.typed(*count)?,self.typed(*kind)?]})
        }else{None};
        let list=self.operand(*srvs,Item::Node)?;
        let [row]=list.fields()else{return Err(Error::Structure);};
        let row=self.operand(*row,Item::Node)?;
        let [id,symbol,name,space,first,count,shape,samples,extension]=row.fields()else{return Err(Error::Structure);};
        let ext=self.operand(*extension,Item::Node)?;
        let [tag,component]=ext.fields()else{return Err(Error::Structure);};
        let name=self.operand(*name,Item::String)?;
        let mut bytes=[0;MAX_STRING];
        for (out,&c) in bytes.iter_mut().zip(name.fields()){*out=c as u8;}
        Ok((TextureRow{symbol:self.typed(*symbol)?,name:bytes,len:name.len,
            fields:[self.typed(*id)?,self.typed(*space)?,self.typed(*first)?,self.typed(*count)?,
                self.typed(*shape)?,self.typed(*samples)?,self.typed(*tag)?,self.typed(*component)?]},sampler))
    }
    fn texture_signatures(&self)->Result<[SignatureRow;2],Error>{self.texture_signature_kind(false)}
    fn texture_signature_kind(&self,sampled:bool)->Result<[SignatureRow;2],Error>{
        self.texture_resources(sampled)?;
        let entry=self.named(b"dx.entryPoints")?;
        let [_,_,sig,_,0]=entry.fields()else{return Err(Error::Structure);};
        let signatures=self.operand(*sig,Item::Node)?;
        let [input,output,0]=signatures.fields()else{return Err(Error::Structure);};
        Ok([self.signature_row(*input)?,self.signature_row(*output)?])
    }
    fn cbuffer_signatures(&self)->Result<[SignatureRow;2],Error>{
        self.single_cbuffer()?;
        let entry=self.named(b"dx.entryPoints")?;
        let [_,_,sig,_,0]=entry.fields()else{return Err(Error::Structure);};
        let signatures=self.operand(*sig,Item::Node)?;
        let [input,output,0]=signatures.fields()else{return Err(Error::Structure);};
        Ok([self.signature_row(*input)?,self.signature_row(*output)?])
    }
    fn signatures(&self)->Result<[SignatureRow;2],Error>{
        let entry=self.named(b"dx.entryPoints")?;
        let [_,_,sig,resources,properties]=entry.fields()else{return Err(Error::Structure);};
        if *resources!=0||*properties!=0{return Err(Error::Structure);}
        // Do not treat an entry as resource-free if module metadata declares
        // otherwise. A canonical all-null resource list is harmless.
        if self.names[..self.name_count].iter().any(|n|n.name.is_text(b"dx.resources")){
            let root=self.named(b"dx.resources")?;
            if root.fields()!=[0,0,0,0]{return Err(Error::Structure);}
        }
        let signatures=self.operand(*sig,Item::Node)?;
        let [input,output,0]=signatures.fields()else{return Err(Error::Structure);};
        Ok([self.signature_row(*input)?,self.signature_row(*output)?])
    }
    fn finish(&self,stage:u16)->Result<Summary,Error>{
        if self.active||self.pending.is_some()||self.blocks==0{return Err(Error::Structure);}
        for e in &self.items[..self.count]{
            if e.kind==Item::Node&&e.fields().iter().any(|&v|v>self.count as u64){return Err(Error::Reference);}
        }
        for n in &self.names[..self.name_count]{
            for &id in &n.refs[..n.len]{self.item(id,Item::Node)?;}
        }
        let model=self.named(b"dx.shaderModel")?;
        let [kind,major,minor]=model.fields()else{return Err(Error::Structure);};
        let kind=self.operand(*kind,Item::String)?;
        if !(stage==1&&kind.is_text(b"vs")||stage==0&&kind.is_text(b"ps")){return Err(Error::Stage);}
        let major=self.operand(*major,Item::Value)?;let minor=self.operand(*minor,Item::Value)?;
        let entry=self.named(b"dx.entryPoints")?;
        let [function,name,signatures,resources,properties]=entry.fields()else{return Err(Error::Structure);};
        let function=self.operand(*function,Item::Value)?;
        let name=self.operand(*name,Item::String)?;
        if name.len==0||!name.fields().iter().all(|&c|matches!(c,48..=57|65..=90|97..=122|95))||matches!(name.fields()[0],48..=57){return Err(Error::Structure);}
        self.operand(*signatures,Item::Node)?;
        for &id in [resources,properties]{if id!=0{self.operand(id,Item::Node)?;}}
        // DXC precise metadata is a singleton node containing i32 1.
        // Identify its candidate by the shared DXIL version-major operand;
        // the module-value binder must verify its actual integer type/value.
        let mut precise=None;
        if let Some(kind)=self.precise_kind{
            if let Ok(version)=self.named(b"dx.version"){
                if let [one,_]=version.fields(){
                    if let Ok(value)=self.operand(*one,Item::Value){
                        for (id,e) in self.items[..self.count].iter().enumerate(){
                            if e.kind==Item::Node&&e.fields()==[*one]{
                                if precise.is_some(){return Err(Error::Structure);}
                                precise=Some(Precise{kind,node:id as u64,ty:value.fields[0],value:value.fields[1]});
                            }
                        }
                    }
                }
            }
        }
        let mut entry_name=[0;MAX_STRING];
        for (out,&c) in entry_name.iter_mut().zip(name.fields()){*out=c as u8;}
        Ok(Summary{nodes:self.count,named_nodes:self.name_count,stage,entry_name,entry_name_len:name.len,
            function_type_id:function.fields[0],function_value_id:function.fields[1],
            model_major_value_id:major.fields[1],model_minor_value_id:minor.fields[1],
            model_major_type_id:major.fields[0],model_minor_type_id:minor.fields[0],precise})
    }
}
fn read_graph(bytes:&[u8])->Result<Graph,Error>{
    let mut graph=Graph::new();let mut failure=None;
    shader_bitstream::inspect_events(bytes,|e|{
        if failure.is_none(){if let Err(err)=graph.event(e){failure=Some(err);}}
    }).map_err(Error::Bitstream)?;
    if let Some(e)=failure{return Err(e);}
    Ok(graph)
}
pub fn inspect(bytes:&[u8],stage:u16)->Result<Summary,Error>{read_graph(bytes)?.finish(stage)}
pub fn inspect_cbuffer(bytes:&[u8],stage:u16)->Result<CBufferRow,Error>{
    let graph=read_graph(bytes)?;graph.finish(stage)?;graph.single_cbuffer()
}
pub fn inspect_texture(bytes:&[u8],stage:u16)->Result<TextureRow,Error>{
    let graph=read_graph(bytes)?;graph.finish(stage)?;graph.single_texture()
}
pub fn inspect_sampled_texture(bytes:&[u8],stage:u16)->Result<(TextureRow,SamplerRow),Error>{
    let graph=read_graph(bytes)?;graph.finish(stage)?;let (texture,sampler)=graph.texture_resources(true)?;Ok((texture,sampler.ok_or(Error::Structure)?))
}
pub fn inspect_sampled_signatures(bytes:&[u8],stage:u16)->Result<[SignatureRow;2],Error>{
    let graph=read_graph(bytes)?;graph.finish(stage)?;graph.texture_signature_kind(true)
}
pub fn inspect_texture_signatures(bytes:&[u8],stage:u16)->Result<[SignatureRow;2],Error>{
    let graph=read_graph(bytes)?;graph.finish(stage)?;graph.texture_signatures()
}
pub fn inspect_cbuffer_signatures(bytes:&[u8],stage:u16)->Result<[SignatureRow;2],Error>{
    let graph=read_graph(bytes)?;graph.finish(stage)?;graph.cbuffer_signatures()
}
pub fn inspect_signatures(bytes:&[u8],stage:u16)->Result<[SignatureRow;2],Error>{
    let graph=read_graph(bytes)?;graph.finish(stage)?;graph.signatures()
}
#[cfg(test)]
mod tests{
    use super::*;
    fn record(g:&mut Graph,code:u64,operands:&[u64])->Result<(),Error>{g.record(Record{block:15,code,operands,blob:None})}
    fn fixture()->Graph{
        let mut g=Graph::new();g.event(Event::Enter{block:15,parent:Some(8)}).unwrap();
        for (code,f) in [(1,&[118,115][..]),(2,&[4,6]),(2,&[4,4]),(3,&[1,2,3]),(2,&[2,0]),(1,&[109,97,105,110]),(3,&[0,0,0]),(3,&[5,6,7,0,0])]{
            record(&mut g,code,f).unwrap();
        }
        for (name,id) in [(b"dx.shaderModel".as_slice(),3),(b"dx.entryPoints".as_slice(),7)]{
            let f:Vec<u64>=name.iter().map(|&b|u64::from(b)).collect();
            record(&mut g,4,&f).unwrap();record(&mut g,10,&[id]).unwrap();
        }
        g.event(Event::Exit{block:15}).unwrap();g
    }
    #[test]fn single_texture_metadata_rejects_mixed_resources_and_invalid_tags(){
        let mut g=fixture();
        for (kind,fields) in [(Item::Value,&[4,10][..]),(Item::Value,&[8,11]),(Item::String,&[]),
            (Item::Value,&[4,12]),(Item::Value,&[4,13]),(Item::Value,&[4,14]),
            (Item::Value,&[4,15]),(Item::Value,&[4,16]),(Item::Value,&[4,17]),
            (Item::Value,&[4,18]),(Item::Node,&[17,18]),
            (Item::Node,&[9,10,11,12,13,14,15,16,19]),(Item::Node,&[20]),
            (Item::Node,&[21,0,0,0])]{
            g.items[g.count]=Entry::new(kind,fields).unwrap();g.count+=1;
        }
        g.items[7].fields[3]=22;
        let name:Vec<u64>=b"dx.resources".iter().map(|&c|u64::from(c)).collect();
        g.event(Event::Enter{block:15,parent:Some(8)}).unwrap();
        record(&mut g,4,&name).unwrap();record(&mut g,10,&[21]).unwrap();
        g.event(Event::Exit{block:15}).unwrap();
        let row=g.single_texture().unwrap();
        assert_eq!(row.fields.map(|v|v.value),[10,12,13,14,15,16,17,18]);
        assert!(g.signatures().is_err());
        assert!(g.single_cbuffer().is_err());
        for field in 1..4{
            g.items[21].fields[field]=21;
            assert!(g.single_texture().is_err());
            g.items[21].fields[field]=0;
        }
        g.items[18].len=1;
        assert!(g.single_texture().is_err());
        g.items[18].len=2;
        g.names[2].refs[0]=20;
        assert!(g.single_texture().is_err());
    }
    #[test]fn single_cbuffer_metadata_requires_same_entry_and_module_resource_list(){
        let mut g=fixture();
        // All numeric operands are unresolved typed references here.
        for (kind,fields) in [(Item::Value,&[4,10][..]),(Item::Value,&[8,11]),(Item::String,&[]),
            (Item::Value,&[4,12]),(Item::Value,&[4,13]),(Item::Value,&[4,14]),
            (Item::Value,&[4,15]),(Item::Node,&[9,10,11,12,13,14,15,0]),
            (Item::Node,&[16]),(Item::Node,&[0,0,17,0])]{
            g.items[g.count]=Entry::new(kind,fields).unwrap();g.count+=1;
        }
        g.items[7].fields[3]=18;
        let name:Vec<u64>=b"dx.resources".iter().map(|&c|u64::from(c)).collect();
        g.event(Event::Enter{block:15,parent:Some(8)}).unwrap();
        record(&mut g,4,&name).unwrap();record(&mut g,10,&[17]).unwrap();
        g.event(Event::Exit{block:15}).unwrap();
        let row=g.single_cbuffer().unwrap();
        assert_eq!(row.len,0);
        assert_eq!(row.symbol,TypedValue{ty:8,value:11});
        assert_eq!(row.fields.map(|v|v.value),[10,12,13,14,15]);
        assert!(g.signatures().is_err(),"existing resource-free execution must reject");
        for field in [0,1,3]{
            g.items[17].fields[field]=17;
            assert!(g.single_cbuffer().is_err());
            g.items[17].fields[field]=0;
        }
        g.items[15].fields[7]=17;
        assert!(g.single_cbuffer().is_err());
        g.items[15].fields[7]=0;
        g.names[2].refs[0]=16;
        assert!(g.single_cbuffer().is_err());
    }
    #[test]fn resolves_named_nodes_and_stage(){
        let g=fixture();let s=g.finish(1).unwrap();assert_eq!(s.entry_name(),"main");
        assert_eq!((s.nodes,s.named_nodes,s.function_type_id,s.function_value_id),(8,2,2,0));
        assert_eq!(g.finish(0),Err(Error::Stage));
    }
    #[test]fn refuses_bad_references_and_shapes(){
        let mut g=fixture();g.items[7].fields[0]=0;assert_eq!(g.finish(1),Err(Error::Reference));
        let mut g=fixture();g.items[7].fields[2]=99;assert_eq!(g.finish(1),Err(Error::Reference));
        let mut g=fixture();g.names[1].refs[0]=6;assert_eq!(g.finish(1),Err(Error::Structure));
        let mut g=fixture();g.names[0].refs[0]=0;assert_eq!(g.finish(1),Err(Error::Reference));
        let mut g=fixture();g.items[7].fields[1]=5;assert_eq!(g.finish(1),Err(Error::Reference));
    }
    #[test]fn separate_module_metadata_kind_block_preserves_ids(){
        let mut g=fixture();
        g.event(Event::Enter{block:15,parent:Some(8)}).unwrap();
        record(&mut g,6,&[0,100,98,103]).unwrap();
        g.event(Event::Exit{block:15}).unwrap();
        assert_eq!(g.finish(1).unwrap().entry_name(),"main");
        assert_eq!(g.finish(1).unwrap().nodes,8);
        for _ in 2..MAX_BLOCKS{
            g.event(Event::Enter{block:15,parent:Some(8)}).unwrap();
            g.event(Event::Exit{block:15}).unwrap();
        }
        assert_eq!(g.event(Event::Enter{block:15,parent:Some(8)}),Err(Error::Budget));
    }
    #[test]fn rejects_unknown_and_unpaired_records(){
        let mut g=Graph::new();assert_eq!(record(&mut g,35,&[]),Err(Error::Encoding));
        assert_eq!(record(&mut g,10,&[1]),Err(Error::Structure));
        record(&mut g,4,&[120]).unwrap();assert_eq!(record(&mut g,1,&[120]),Err(Error::Structure));
    }
}
