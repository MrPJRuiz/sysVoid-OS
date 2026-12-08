//! Opt-in standard DXIL command experiment and bounded public PSO entry.
//! No guest address survives pipeline creation or draw recording.
use super::*;
use crate::software_gpu::dxil_draw::Pipeline;
const MAX_SHADER:usize=8192;
const MAGIC:&[u8;8]=b"SVDXIL01";
const DRAW_LIMIT:usize=4;

pub(super) fn draw_state(viewport:Region,scissor:Region)->crate::software_gpu::dxil_draw::DrawState{
    use crate::software_gpu::dxil_draw::{DrawState,Viewport,Scissor};
    DrawState{viewport:Viewport{x:viewport.left,y:viewport.top,width:viewport.right-viewport.left,height:viewport.bottom-viewport.top,min_depth:0.0,max_depth:1.0},
        scissor:Scissor{left:scissor.left,top:scissor.top,right:scissor.right,bottom:scissor.bottom},..DrawState::DEFAULT}
}
// Root-signature-only DXBC container; no arbitrary shader or resource bindings.
// Format reference: https://llvm.org/docs/DirectX/DXContainer.html#root-signature-rts0-part
fn empty_root(bytes:&[u8])->Option<u32>{
    let c=crate::shader_container::Container::parse(bytes).ok()?;
    let mut parts=c.parts();let p=parts.next()?;
    if p.kind!=*b"RTS0"||p.data.len()!=24||parts.next().is_some()||bytes.len()!=68{return None;}
    let w=|i:usize|u32::from_le_bytes(p.data[i..i+4].try_into().unwrap());
    let version=w(0);
    if !matches!(version,1|2)||w(4)!=0||w(12)!=0||!matches!(w(8),0|24)||!matches!(w(16),0|24)||w(20)!=1{return None;}
    Some(version)
}
// First resource-binding slice: one root CBV at b0, space0, visible
// to all stages. Only canonical contiguous RTS0 layouts are supported.
// Version 1.1 accepts explicit DATA_VOLATILE, matching synchronous reads.
fn single_cbv_root(bytes:&[u8])->Option<u32>{
    let c=crate::shader_container::Container::parse(bytes).ok()?;
    let mut parts=c.parts();let p=parts.next()?;
    if p.kind!=*b"RTS0"||parts.next().is_some()||p.data.len()<24{return None;}
    let w=|i:usize|->Option<u32>{Some(u32::from_le_bytes(p.data.get(i..i+4)?.try_into().ok()?))};
    let version=w(0)?;
    let end=match version{1=>44,2=>48,_=>return None};
    if p.data.len()!=end||bytes.len()!=44+end||w(4)?!=1||w(8)?!=24||w(12)?!=0||
        !matches!(w(16)?,0)||w(20)?!=1{
        // Some serializers encode the empty sampler array at the end.
        if p.data.len()!=end||bytes.len()!=44+end||w(4)?!=1||w(8)?!=24||w(12)?!=0||
            w(16)?!=end as u32||w(20)?!=1{return None;}
    }
    if w(24)?!=2||w(28)?!=0||w(32)?!=36||w(36)?!=0||w(40)?!=0{return None;}
    if version==2&&w(44)?!=2{return None;}
    Some(version)
}
// Independent supervisor-owned shader-visible heap, separate from the RTV
// heap. Tokens are task-local; they are not CPU pointers or real GPU VAs.
// Until public heap methods are wired, only the qualification uses them.
const SRV_CPU_BASE:u64=0x400000000000;
const SRV_GPU_BASE:u64=0x500000000000;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct SrvEntry{resource:Resource,revision:u64}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) struct SrvCapture{root:u64,heap:u64,slot:usize,entry:SrvEntry}
impl SrvCapture{pub(super) fn resource(self)->Resource{self.entry.resource}}
pub(super) struct SrvHeap{generation:u64,count:usize,revision:u64,entries:[Option<SrvEntry>;8],bound:bool,table:Option<SrvCapture>}
impl SrvHeap{
    pub(super) const EMPTY:Self=Self{generation:0,count:0,revision:0,entries:[None;8],bound:false,table:None};
    pub(super) fn clear_binding(&mut self){self.bound=false;self.table=None;}
    pub(super) fn clear_table(&mut self){self.table=None;}
    fn create(&mut self,count:usize)->bool{
        if self.count!=0||!(1..=8).contains(&count){return false;}
        let Some(generation)=self.generation.checked_add(1).filter(|&v|v<=MAX_GENERATION)else{return false;};
        *self=Self{generation,count,..Self::EMPTY};true
    }
    pub(super) fn release(&mut self)->bool{
        if self.count==0{return false;}
        *self=Self{generation:self.generation,..Self::EMPTY};true
    }
    pub(super) fn base(&self,gpu:bool)->Option<u64>{
        (self.count!=0).then_some((if gpu{SRV_GPU_BASE}else{SRV_CPU_BASE})+256*self.generation)
    }
    fn slot(&self,handle:u64,gpu:bool)->Option<usize>{
        let offset=handle.checked_sub(self.base(gpu)?)?;
        if offset%32!=0||offset/32>=self.count as u64{return None;}
        Some((offset/32)as usize)
    }
    fn write(&mut self,slot:usize,resource:Resource)->bool{
        if slot>=self.count{return false;}
        let Some(revision)=self.revision.checked_add(1)else{return false;};
        self.revision=revision;self.entries[slot]=Some(SrvEntry{resource,revision});true
    }
}
// A separate sampler descriptor address space. No guest-pointer
// dereference or public COM dispatch is enabled by this foundation.
const SAMPLER_CPU_BASE:u64=0x600000000000;
const SAMPLER_GPU_BASE:u64=0x610000000000;
use crate::shader_module_values::{TextureFilter,TextureAddress,TextureSampler};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct SamplerDesc{filter:TextureFilter,u:TextureAddress,v:TextureAddress,w:TextureAddress,border:[u32;4],min_lod:u32,max_lod:u32}
impl SamplerDesc{
    fn parse(raw:&[u8])->Option<Self>{
        if raw.len()!=52{return None;}
        let word=|i:usize|u32::from_le_bytes(raw[i*4..i*4+4].try_into().unwrap());
        let filter=match word(0){0=>TextureFilter::Point,0x15=>TextureFilter::Linear,_=>return None};
        // D3D12_SAMPLER_DESC: ordinary point/linear, no bias or comparison,
        // one mip, finite border components. Store raw bits for exact
        // descriptor identity; the evaluator receives only validated floats.
        let address=|i|match word(i){1=>Some(TextureAddress::Wrap),2=>Some(TextureAddress::Mirror),3=>Some(TextureAddress::Clamp),4=>Some(TextureAddress::Border),_=>None};
        let (u,v,w)=(address(1)?,address(2)?,address(3)?);
        let border=[word(7),word(8),word(9),word(10)];
        let min_lod=f32::from_bits(word(11));let max_lod=f32::from_bits(word(12));
        if word(4)!=0||word(5)!=1||word(6)!=8||!min_lod.is_finite()||!max_lod.is_finite()||min_lod<0.0||min_lod>max_lod||
            border.iter().any(|&b|!f32::from_bits(b).is_finite()){return None;}
        Some(Self{filter,u,v,w,border,min_lod:word(11),max_lod:word(12)})
    }
    fn sampler(self)->TextureSampler{TextureSampler{filter:self.filter,u:self.u,v:self.v,border:self.border.map(f32::from_bits)}} 
    fn clamp(filter:TextureFilter)->Self{
        Self{filter,u:TextureAddress::Clamp,v:TextureAddress::Clamp,w:TextureAddress::Clamp,border:[0;4],min_lod:0,max_lod:0}
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct SamplerEntry{desc:SamplerDesc,revision:u64}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) struct SamplerCapture{heap:u64,slot:usize,entry:SamplerEntry}
impl SamplerCapture{pub(super) fn sampler(self)->(TextureSampler,f32,f32){(self.entry.desc.sampler(),f32::from_bits(self.entry.desc.min_lod),f32::from_bits(self.entry.desc.max_lod))}}
pub(super) struct SamplerHeap{generation:u64,count:usize,revision:u64,entries:[Option<SamplerEntry>;8],bound:bool,table:Option<SamplerCapture>}
impl SamplerHeap{
    pub(super) const EMPTY:Self=Self{generation:0,count:0,revision:0,entries:[None;8],bound:false,table:None};
    pub(super) fn clear_binding(&mut self){self.bound=false;self.clear_table();}
    pub(super) fn clear_table(&mut self){self.table=None;}
    fn create(&mut self,count:usize)->bool{
        if self.count!=0||!(1..=8).contains(&count){return false;}
        let Some(generation)=self.generation.checked_add(1).filter(|&g|g<=MAX_GENERATION)else{return false;};
        *self=Self{generation,count,..Self::EMPTY};true
    }
    pub(super) fn release(&mut self)->bool{
        if self.count==0{return false;}
        *self=Self{generation:self.generation,..Self::EMPTY};true
    }
    pub(super) fn base(&self,gpu:bool)->Option<u64>{
        (self.count!=0).then_some((if gpu{SAMPLER_GPU_BASE}else{SAMPLER_CPU_BASE})+256*self.generation)
    }
    fn slot(&self,handle:u64,gpu:bool)->Option<usize>{
        let offset=handle.checked_sub(self.base(gpu)?)?;
        if offset%32!=0||offset/32>=self.count as u64{return None;}
        Some((offset/32)as usize)
    }
    fn write(&mut self,handle:u64,raw:&[u8])->bool{
        let (Some(slot),Some(desc))=(self.slot(handle,false),SamplerDesc::parse(raw))else{return false;};
        let Some(revision)=self.revision.checked_add(1)else{return false;};
        self.revision=revision;self.entries[slot]=Some(SamplerEntry{desc,revision});true
    }
    fn capture(&self,handle:u64)->Option<SamplerCapture>{
        let slot=self.slot(handle,true)?;let entry=self.entries[slot]?;
        Some(SamplerCapture{heap:self.generation,slot,entry})
    }
    fn valid(&self,capture:SamplerCapture)->bool{
        self.count!=0&&capture.heap==self.generation&&capture.slot<self.count&&
            self.entries[capture.slot]==Some(capture.entry)
    }
}
fn sampler_heap_case()->bool{
    let mut heap=SamplerHeap::EMPTY;
    let mut raw=[0u8;52];
    for (i,v) in [0u32,3,3,3,0,1,8,0,0,0,0,0,0].into_iter().enumerate(){
        raw[4*i..4*i+4].copy_from_slice(&v.to_le_bytes());
    }
    if SamplerDesc::parse(&raw)!=Some(SamplerDesc::clamp(TextureFilter::Point)){return false;}
    for n in 0..52{if SamplerDesc::parse(&raw[..n]).is_some(){return false;}}
    for i in 0..13{
        let mut bad=raw;bad[4*i..4*i+4].copy_from_slice(&u32::MAX.to_le_bytes());
        if SamplerDesc::parse(&bad).is_some(){return false;}
    }
    let mut range=raw;range[44..48].copy_from_slice(&0.5f32.to_bits().to_le_bytes());
    if SamplerDesc::parse(&range).is_some(){return false;}
    range[48..52].copy_from_slice(&1.0f32.to_bits().to_le_bytes());
    if SamplerDesc::parse(&range).is_none_or(|d|d.min_lod!=0.5f32.to_bits()||d.max_lod!=1.0f32.to_bits()){return false;}
    // Verify each public addressing enum and the exact finite border color.
    for (mode,expected) in [(1u32,TextureAddress::Wrap),(2,TextureAddress::Mirror),(3,TextureAddress::Clamp),(4,TextureAddress::Border)]{
        let mut addressed=raw;
        addressed[4..8].copy_from_slice(&mode.to_le_bytes());
        addressed[8..12].copy_from_slice(&4u32.to_le_bytes());
        addressed[28..32].copy_from_slice(&0.25f32.to_bits().to_le_bytes());
        let Some(desc)=SamplerDesc::parse(&addressed)else{return false;};
        let s=desc.sampler();
        if s.u!=expected||s.v!=TextureAddress::Border||s.border!=[0.25,0.0,0.0,0.0]{return false;}
    }
    if heap.create(0)||heap.create(9)||!heap.create(2)||heap.create(1){return false;}
    let cpu=heap.base(false).unwrap();let gpu=heap.base(true).unwrap();
    if cpu==gpu||heap.write(gpu,&raw)||heap.write(cpu+1,&raw)||heap.write(cpu+64,&raw)||
        heap.capture(cpu).is_some()||heap.capture(gpu).is_some(){return false;}
    let mut srv=SrvHeap::EMPTY;if !srv.create(2){return false;}
    if heap.write(srv.base(false).unwrap(),&raw)||heap.capture(srv.base(true).unwrap()).is_some()||
        srv.slot(cpu,false).is_some()||srv.slot(gpu,true).is_some(){return false;}
    if !heap.write(cpu,&raw)||!heap.write(cpu+32,&raw){return false;}
    let Some(first)=heap.capture(gpu)else{return false;};
    let Some(second)=heap.capture(gpu+32)else{return false;};
    raw[..4].copy_from_slice(&0x15u32.to_le_bytes());
    if !heap.write(cpu,&raw)||heap.valid(first)||!heap.valid(second){return false;}
    let Some(linear)=heap.capture(gpu)else{return false;};
    if linear.entry.desc.filter!=TextureFilter::Linear{return false;}
    raw[4..8].copy_from_slice(&5u32.to_le_bytes());
    if heap.write(cpu,&raw)||!heap.valid(linear){return false;}
    raw[4..8].copy_from_slice(&3u32.to_le_bytes());
    if !heap.release()||heap.valid(linear)||heap.valid(second)||!heap.create(2)||
        heap.capture(gpu).is_some()||heap.write(cpu,&raw){return false;}
    let next_cpu=heap.base(false).unwrap();let next_gpu=heap.base(true).unwrap();
    if !heap.write(next_cpu,&raw)||heap.capture(next_gpu).is_none(){return false;}
    heap.revision=u64::MAX;
    if heap.write(next_cpu,&raw){return false;}
    if !heap.release(){return false;}heap.generation=MAX_GENERATION;
    !heap.create(1)
}
fn static_sampler(policy:crate::shader_container::StaticSamplerPolicy)->TextureSampler{
    let address=|mode|match mode{1=>TextureAddress::Wrap,2=>TextureAddress::Mirror,4=>TextureAddress::Border,_=>TextureAddress::Clamp};
    TextureSampler{
        filter:match policy.filter{crate::shader_container::StaticFilter::Point=>TextureFilter::Point,crate::shader_container::StaticFilter::Linear=>TextureFilter::Linear},
        u:address(policy.address[0]),v:address(policy.address[1]),
        border:match policy.border{1=>[0.0,0.0,0.0,1.0],2=>[1.0;4],_=>[0.0;4]},
    }
}
impl Objects{
    pub(super) fn create_sampler_heap(&mut self,mem:&mut impl ResourceMemory,count:u32,iid:u64,out:u64)->u64{
        if self.removed{return REMOVED;}
        if !(1..=8).contains(&count){return INVALID;}
        if self.sampler_heap.count!=0||self.sampler_heap.generation>=MAX_GENERATION{return FAIL;}
        let status=self.create_child(mem,14,iid,out);
        if status==OK{let created=self.sampler_heap.create(count as usize);debug_assert!(created);}
        status
    }
    pub(super) fn create_sampler(&mut self,mem:&impl ResourceMemory,desc:u64,handle:u64)->u64{
        if self.removed{return REMOVED;}
        let mut raw=[0u8;52];
        if !mem.copy_in(desc,&mut raw){self.removed=true;return POINTER;}
        if !self.sampler_heap.write(handle,&raw){self.removed=true;return INVALID;}
        OK
    }
    pub(super) fn create_srv_heap(&mut self,mem:&mut impl ResourceMemory,count:u32,iid:u64,out:u64)->u64{
        if self.removed{return REMOVED;}
        if !(1..=8).contains(&count){return INVALID;}
        if self.srv_heap.count!=0||self.srv_heap.generation>=MAX_GENERATION{return FAIL;}
        let status=self.create_child(mem,13,iid,out);
        if status==OK{debug_assert!(self.srv_heap.count==0);let created=self.srv_heap.create(count as usize);debug_assert!(created);}
        status
    }
    // Null descriptor selects the resource's default single-mip RGBA8 view.
    // Explicit formats, swizzles, arrays and null resources are unsupported.
    pub(super) fn create_srv_view(&mut self,address:u64,desc:u64,handle:u64)->u64{
        if self.removed{return REMOVED;}
        let Some(resource)=self.resource(address)else{self.removed=true;return INVALID;};
        if desc!=0||!self.write_srv(handle,resource){self.removed=true;return INVALID;}
        OK
    }
    pub(super) fn bind_srv_heap(&mut self,mem:&impl ResourceMemory,count:u64,heaps:u64)->u64{
        if !self.recordable(){return self.bind_error();}
        if count>2{return self.bind_error();}
        let mut raw=[0u8;16];
        if count!=0&&!mem.copy_in(heaps,&mut raw[..count as usize*8]){return self.bind_error();}
        let mut srv=false;let mut sampler=false;
        for bytes in raw[..count as usize*8].chunks_exact(8){
            match self.live(u64::from_le_bytes(bytes.try_into().unwrap())){
                Some(13) if !srv=>srv=true,Some(14) if !sampler=>sampler=true,_=>return self.bind_error(),
            }
        }
        self.srv_heap.clear_binding();self.sampler_heap.clear_binding();
        self.srv_heap.bound=srv;self.sampler_heap.bound=sampler;OK
    }
    pub(super) fn bind_srv_table(&mut self,index:u64,handle:u64)->u64{
        if index==1{
            if !self.recordable()||!self.sampler_heap.bound||self.refs[8]==0||self.binding.generation!=self.root_generation||self.root.is_none_or(|r|r.count!=2||r.kinds!=[3,6,0,0]){return self.bind_error();}
            let Some(capture)=self.sampler_heap.capture(handle)else{return self.bind_error();};
            self.sampler_heap.table=Some(capture);return OK;
        }
        if !self.recordable()||index!=0||!self.srv_heap.bound||self.refs[8]==0||
            self.binding.generation!=self.root_generation||
            self.root.is_none_or(|r|!((r.count==1&&matches!(r.kinds,[3,0,0,0]|[4,0,0,0]|[5,0,0,0]))||(r.count==2&&r.kinds==[3,6,0,0]))){return self.bind_error();}
        let Some(slot)=self.srv_heap.slot(handle,true)else{return self.bind_error();};
        let Some(entry)=self.srv_heap.entries[slot]else{return self.bind_error();};
        if !self.srv_texture_valid(entry.resource){return self.bind_error();}
        self.srv_heap.table=Some(SrvCapture{root:self.root_generation,heap:self.srv_heap.generation,slot,entry});OK
    }
    fn srv_texture_valid(&self,resource:Resource)->bool{
        if !self.current(resource){return false;}
        let b=self.buffers[resource.slot];
        let Some(format)=crate::shader_module_values::TextureFormat::dxgi(b.format)else{return false;};
        b.texture&&b.heap==1&&b.mapped==0&&b.maps==0&&
            (1..=64).contains(&b.width)&&(1..=64).contains(&b.height)&&
            self.storage[resource.slot].get(..b.size).is_some_and(|bytes|crate::shader_module_values::TextureMipChain::new(b.width.into(),b.height.into(),self.mip_levels[resource.slot].into(),format,bytes).is_ok())
    }
    fn write_srv(&mut self,handle:u64,resource:Resource)->bool{
        if self.removed||!self.srv_texture_valid(resource){return false;}
        let Some(slot)=self.srv_heap.slot(handle,false)else{return false;};
        self.srv_heap.write(slot,resource)
    }
    fn capture_srv(&self,handle:u64,target:Resource)->Option<SrvCapture>{
        if self.removed||!self.current(target)||self.refs[8]==0||
            self.root.is_none_or(|r|!((r.count==1&&matches!(r.kinds,[3,0,0,0]|[4,0,0,0]|[5,0,0,0]))||(r.count==2&&r.kinds==[3,6,0,0]))){return None;}
        let slot=self.srv_heap.slot(handle,true)?;
        let entry=self.srv_heap.entries[slot]?;
        if entry.resource.slot==target.slot||!self.srv_texture_valid(entry.resource){return None;}
        Some(SrvCapture{root:self.root_generation,heap:self.srv_heap.generation,slot,entry})
    }
    fn srv_capture_valid(&self,capture:SrvCapture,target:Resource)->bool{
        if self.srv_heap.generation!=capture.heap{return false;}
        let Some(base)=self.srv_heap.base(true)else{return false;};
        if capture.slot>=self.srv_heap.count{return false;}
        self.capture_srv(base+32*capture.slot as u64,target)==Some(capture)
    }
    pub(super) fn create_dxil_serialized_root(&mut self,mem:&mut impl ResourceMemory,blob:u64,len:u64,iid:u64,out:u64)->u64{
        if !Self::output(mem,out,0){return POINTER;}
        if self.removed{return REMOVED;}
        if len==0||len>8192{return INVALID;}
        let mut raw=[0u8;8192];
        if !mem.copy_in(blob,&mut raw[..len as usize]){return POINTER;}
        let bytes=&raw[..len as usize];
        let sampler=crate::shader_container::single_srv_addressed_sampler(bytes).map(|(_,s)|s);
        let layout=if empty_root(bytes).is_some(){RootLayout{count:0,kinds:[0;4]}}
            else if single_cbv_root(bytes).is_some(){RootLayout{count:1,kinds:[1,0,0,0]}}
            else if crate::shader_container::single_srv_root_table(bytes).is_some(){RootLayout{count:1,kinds:[3,0,0,0]}}
            else if let Some(policy)=sampler{
                RootLayout{count:1,kinds:[match policy.filter{crate::shader_container::StaticFilter::Point=>4,crate::shader_container::StaticFilter::Linear=>5},0,0,0]}
            }else if crate::shader_container::srv_dynamic_sampler_tables(bytes).is_some(){RootLayout{count:2,kinds:[3,6,0,0]}}
            else{return NOT_IMPL;};
        let Some(g)=self.root_generation.checked_add(1).filter(|&g|g<=MAX_GENERATION)else{return FAIL;};
        let status=self.create_child(mem,8,iid,out);
        if status==OK{self.root=Some(layout);self.root_generation=g;self.static_sampler=sampler;}
        status
    }
    pub(super) fn dxil_view_valid(&self,view:View,target:Resource)->bool{
        if !self.current(view.resource)||view.resource.slot==target.slot||view.len!=48{return false;}
        let b=self.buffers[view.resource.slot];
        !b.texture&&b.heap==2&&view.offset%4==0&&view.offset.checked_add(view.len).is_some_and(|end|end<=b.size)
    }
    pub(super) fn dxil_cbv_valid(&self,cbv:Option<View>,target:Resource)->bool{
        let Some(p)=self.dxil_pipeline.as_ref()else{return false;};
        if p.needs_cbv()!=cbv.is_some(){return false;}
        let Some(v)=cbv else{return true;};
        if !self.current(v.resource)||v.resource.slot==target.slot||v.offset%256!=0||v.len!=256{return false;}
        let b=self.buffers[v.resource.slot];
        !b.texture&&b.heap==2&&v.offset.checked_add(v.len).is_some_and(|end|end<=b.size)
    }
    pub(super) fn dxil_srv_valid(&self,srv:Option<SrvCapture>,target:Resource)->bool{
        let Some(p)=self.dxil_pipeline.as_ref()else{return false;};
        p.needs_texture()==srv.is_some()&&srv.is_none_or(|s|self.srv_capture_valid(s,target))
    }
    pub(super) fn dxil_sampler_valid(&self,sampler:Option<SamplerCapture>)->bool{
        let Some(p)=self.dxil_pipeline.as_ref()else{return false;};
        p.needs_dynamic_sampler()==sampler.is_some()&&sampler.is_none_or(|s|self.sampler_heap.valid(s))
    }
    pub(super) fn record_dxil_bound_draw(&mut self,args:[u64;4])->u64{
        let (Some(target),Some(view))=(self.target,self.dxil_vertex_view)else{return self.bind_error();};
        if !self.recordable()||self.topology!=4||args!=[3,1,0,0]||self.depth_bound.is_some()||
            !self.dxil_draw_valid(target,self.pipeline_bound)||view.len<48||
            (self.pipeline_root!=0&&self.binding.generation!=self.pipeline_root){return self.bind_error();}
        let view=View{len:48,..view};
        if !self.dxil_view_valid(view,target){return self.bind_error();}
        if self.work[..self.count].iter().filter(|w|matches!(w,Work::Dxil{..}|Work::DxilBuffer{..})).count()>=DRAW_LIMIT{return self.bind_error();}
        let cbv=if self.dxil_pipeline.as_ref().is_some_and(|p|p.needs_cbv()){
            let Binding::Cbv(v)=self.binding.bindings[0]else{return self.bind_error();};Some(v)
        }else{None};
        if !self.dxil_cbv_valid(cbv,target){return self.bind_error();}
        let srv=if self.dxil_pipeline.as_ref().is_some_and(|p|p.needs_texture()){
            if !self.srv_heap.bound{return self.bind_error();}self.srv_heap.table
        }else{None};
        if !self.dxil_srv_valid(srv,target){return self.bind_error();}
        let sampler=if self.dxil_pipeline.as_ref().is_some_and(|p|p.needs_dynamic_sampler()){
            if !self.sampler_heap.bound{return self.bind_error();}self.sampler_heap.table
        }else{None};
        if !self.dxil_sampler_valid(sampler){return self.bind_error();}
        self.record(Work::DxilBuffer{target,pipeline:self.pipeline_bound,view,cbv,srv,sampler,viewport:self.viewport,scissor:self.scissor})
    }
    pub(super) fn dxil_draw_valid(&self,target:Resource,pipeline:u64)->bool{
        if self.refs[9]==0||pipeline==0||pipeline!=self.pipeline_generation||self.dxil_pipeline.is_none()||!self.current(target){return false;}
        if self.pipeline_root!=0&&(self.refs[8]==0||self.root_generation!=self.pipeline_root||self.root.is_none_or(|r|if self.dxil_pipeline.as_ref().is_some_and(|p|p.needs_cbv()){r.count!=1||r.kinds!=[1,0,0,0]}else if let Some(p)=self.dxil_pipeline.as_ref().filter(|p|p.needs_texture()){
            if p.needs_dynamic_sampler(){return r.count!=2||r.kinds!=[3,6,0,0];}
            let kind=match p.sampler_filter(){None=>3,Some(crate::shader_module_values::TextureFilter::Point)=>4,Some(crate::shader_module_values::TextureFilter::Linear)=>5};
            r.count!=1||r.kinds!=[kind,0,0,0]
        }else{r.count!=0})){return false;}
        let b=self.buffers[target.slot];
        b.texture&&b.rt_allowed&&b.width==32&&b.height==32&&b.format==28&&b.size==4096&&b.heap==1&&b.mapped==0&&b.maps==0
    }
    pub(super) fn create_dxil_guest_pipeline(&mut self,mem:&mut impl ResourceMemory,descriptor:u64,iid:u64,out:u64)->u64{
        if !Self::output(mem,out,0){return POINTER;}
        if self.removed{return REMOVED;}
        if self.refs[9]!=0{return FAIL;}
        let mut raw=[0;40];
        if !mem.copy_in(descriptor,&mut raw){return POINTER;}
        if &raw[..8]!=MAGIC{return INVALID;}
        let word=|i:usize|u64::from_le_bytes(raw[i..i+8].try_into().unwrap());
        let (va,vl,pa,pl)=(word(8),word(16),word(24),word(32));
        self.install_dxil_pipeline(mem,[va,vl,pa,pl],0,iid,out)
    }
    // Win64 D3D12_GRAPHICS_PIPELINE_STATE_DESC: 656 bytes, natural
    // alignment. Read only meaningful fields; never interpret padding.
    // Supported slice: one POSITION float4, triangle list, solid/no cull,
    // no depth/stencil/blend/stream output and one single-sample RGBA8 RTV.
    pub(super) fn create_dxil_public_pipeline(&mut self,mem:&mut impl ResourceMemory,descriptor:u64,iid:u64,out:u64)->u64{
        if !Self::output(mem,out,0){return POINTER;}
        if self.removed{return REMOVED;}
        if self.refs[9]!=0{return FAIL;}
        let mut raw=[0u8;656];
        if !mem.copy_in(descriptor,&mut raw){return POINTER;}
        let w=|i:usize|u32::from_le_bytes(raw[i..i+4].try_into().unwrap());
        let q=|i:usize|u64::from_le_bytes(raw[i..i+8].try_into().unwrap());
        if self.live(q(0))!=Some(8)||self.root.is_none_or(|r|!(r.count==0||r.count==1&&matches!(r.kinds,[1,0,0,0]|[3,0,0,0]|[4,0,0,0]|[5,0,0,0])||r.count==2&&r.kinds==[3,6,0,0])){return INVALID;}
        if [40,48,56,64,72,80,88,104,632,640].into_iter().any(|i|q(i)!=0)||
            [96,112,116,120,124,128,132,464,468,472,480,484,488,492,496,508,568,612,620,624,648].into_iter().any(|i|w(i)!=0)||
            w(448)!=u32::MAX||w(452)!=3||w(456)!=1||w(460)>1||w(476)!=1||
            raw[164]!=15||w(560)!=1||w(572)!=3||w(576)!=1||w(580)!=28||w(616)!=1||
            (584..612).step_by(4).any(|i|w(i)!=0){return NOT_IMPL;}
        let mut element=[0u8;32];
        if !mem.copy_in(q(552),&mut element){return POINTER;}
        let ew=|i:usize|u32::from_le_bytes(element[i..i+4].try_into().unwrap());
        if ew(8)!=0||ew(12)!=2||[16,20,24,28].into_iter().any(|i|ew(i)!=0){return NOT_IMPL;}
        let mut name=[0u8;9];
        if !mem.copy_in(u64::from_le_bytes(element[..8].try_into().unwrap()),&mut name){return POINTER;}
        if &name!=b"POSITION\0"{return NOT_IMPL;}
        self.install_dxil_pipeline(mem,[q(8),q(16),q(24),q(32)],self.root_generation,iid,out)
    }
    fn install_dxil_pipeline(&mut self,mem:&mut impl ResourceMemory,shaders:[u64;4],root:u64,iid:u64,out:u64)->u64{
        let [va,vl,pa,pl]=shaders;
        if va==0||pa==0||!(1..=MAX_SHADER as u64).contains(&vl)||!(1..=MAX_SHADER as u64).contains(&pl){return INVALID;}
        let mut vertex=[0;MAX_SHADER];let mut pixel=[0;MAX_SHADER];
        let (v,p)=(&mut vertex[..vl as usize],&mut pixel[..pl as usize]);
        if !mem.copy_in(va,v)||!mem.copy_in(pa,p){return POINTER;}
        if root!=0{
            use crate::{shader_container::Container,shader_signature::StageSignatures};
            let Ok(container)=Container::parse(v)else{return INVALID;};
            let Ok(signature)=StageSignatures::inspect(&container)else{return INVALID;};
            let [input]=signature.input.elements()else{return INVALID;};
            if !input.name.eq_ignore_ascii_case("POSITION")||input.index!=0||input.system!=0||
                input.component!=3||input.mask!=15||input.register!=0{return INVALID;}
        }
        let resource=if root!=0{self.root.map_or(0,|r|if r.count==2&&r.kinds==[3,6,0,0]{6}else{r.kinds[0]})}else{0};
        let Ok(program)=(match resource{1=>Pipeline::compile_cbv(v,p),3=>Pipeline::compile_texture(v,p),4|5=>{let Some(s)=self.static_sampler else{return INVALID;};Pipeline::compile_addressed_sampled(v,p,static_sampler(s))},6=>Pipeline::compile_dynamic_sampled(v,p),_=>Pipeline::compile(v,p)})else{return INVALID;};
        let Some(g)=self.pipeline_generation.checked_add(1).filter(|&g|g<=MAX_GENERATION)else{return FAIL;};
        let status=self.create_child(mem,9,iid,out);
        if status==OK{self.dxil_pipeline=Some(program);self.pipeline_generation=g;self.pipeline_root=root;}
        status
    }
    pub(super) fn record_dxil_guest_draw(&mut self,mem:&mut impl ResourceMemory,target:u64,positions:u64,pso:u64,reserved:u64)->u64{
        if !self.recordable()||reserved!=0||self.live(pso)!=Some(9){return self.bind_error();}
        let Some(target)=self.resource(target)else{return self.bind_error();};
        let pipeline=self.pipeline_generation;
        if self.pipeline_root!=0||!self.dxil_draw_valid(target,pipeline){return self.bind_error();}
        if self.work[..self.count].iter().filter(|w|matches!(w,Work::Dxil{..}|Work::DxilBuffer{..})).count()>=DRAW_LIMIT{return self.bind_error();}
        let mut raw=[0u8;48];
        if !mem.copy_in(positions,&mut raw){return self.bind_error();}
        let positions:[[u32;4];3]=core::array::from_fn(|i|core::array::from_fn(|j|u32::from_le_bytes(raw[16*i+4*j..16*i+4*j+4].try_into().unwrap())));
        if positions.iter().flatten().any(|&v|!f32::from_bits(v).is_finite()){return self.bind_error();}
        self.record(Work::Dxil{target,pipeline,positions})
    }
}

// Shared host/native qualification. Synthetic guest memory, actual DXC
// containers, real object dispatch and transactional backing store.
const VA:usize=512;
const PA:usize=VA+MAX_SHADER;
const DESC:usize=PA+MAX_SHADER;
const ELEMENT:usize=DESC+656;
const SEMANTIC:usize=ELEMENT+32;
const ROOT_BLOB:usize=SEMANTIC+16;
const SIZE:usize=ROOT_BLOB+8192;
const OUT:usize=96;
const REGS:usize=128;
const LIST:usize=192;
const OBJECT_BASE:u64=256;
const OBJECT_END:u64=OBJECT_BASE+8*OBJECT_SLOTS as u64;
const BG:u32=0x40201008;
const TRI:[[f32;4];3]=[[-1.0,1.0,0.25,1.0],[0.0,1.0,0.25,1.0],[-1.0,0.0,0.25,1.0]];
struct Memory([u8;SIZE]);
impl UserMemory for Memory{
    fn validate(&self,address:u64,len:usize,write:bool)->bool{
        address>=16&&address.checked_add(len as u64).is_some_and(|end|end<=SIZE as u64&&(!write||end<=OBJECT_BASE||address>=OBJECT_END))
    }
    fn copy_in(&self,address:u64,out:&mut[u8])->bool{
        if !self.validate(address,out.len(),false){return false;}
        out.copy_from_slice(&self.0[address as usize..address as usize+out.len()]);true
    }
    fn copy_out(&mut self,address:u64,bytes:&[u8])->bool{
        if !self.validate(address,bytes.len(),true){return false;}
        self.0[address as usize..address as usize+bytes.len()].copy_from_slice(bytes);true
    }
}
impl ResourceMemory for Memory{}
impl Memory{
    fn put(&mut self,at:usize,v:u64){self.0[at..at+8].copy_from_slice(&v.to_le_bytes());}
    fn descriptor(&mut self,vs:&[u8],ps:&[u8])->bool{
        if vs.len()>MAX_SHADER||ps.len()>MAX_SHADER{return false;}
        self.0[16..32].copy_from_slice(&PSO);self.0[32..40].copy_from_slice(MAGIC);
        self.put(40,VA as u64);self.put(48,vs.len() as u64);
        self.put(56,PA as u64);self.put(64,ps.len() as u64);
        self.0[VA..VA+vs.len()].copy_from_slice(vs);
        self.0[PA..PA+ps.len()].copy_from_slice(ps);true
    }
    fn vertices(&mut self,positions:[[f32;4];3]){
        for (i,v) in positions.iter().flatten().enumerate(){self.0[REGS+4*i..REGS+4*i+4].copy_from_slice(&v.to_bits().to_le_bytes());}
    }
}
fn object()->Option<Objects>{
    let mut d=Objects::new(OBJECT_BASE,OBJECT_BASE+8);
    d.refs[0]=4;d.refs[2]=1;d.refs[4]=1;d.refs[5]=1;
    d.open=true;d.list_epoch=d.epoch;
    d.buffers[0]=Buffer{size:4096,generation:1,texture:true,state:RENDER_TARGET,..Buffer::EMPTY};
    let span=d.storage.plan(0,4096)?;d.storage.install(0,span);
    for raw in d.storage[0][..4096].chunks_exact_mut(4){raw.copy_from_slice(&BG.to_le_bytes());}
    Some(d)
}
fn create(d:&mut Objects,m:&mut Memory)->u64{
    d.call(m,173,[d.address(0),32,16,OUT as u64,0])
}
fn draw(d:&mut Objects,m:&mut Memory)->u64{
    d.call(m,174,[d.address(4),d.address(5),REGS as u64,d.address(9),0])
}
fn execute(d:&mut Objects,m:&mut Memory)->u64{
    let list=d.address(4);let queue=d.address(2);
    if d.call(m,123,[list,0,0,0,0])!=OK{return FAIL;}
    m.put(LIST,list);d.call(m,125,[queue,1,LIST as u64,0,0])
}
fn unchanged(d:&Objects)->bool{d.storage[0][..4096].chunks_exact(4).all(|raw|raw==BG.to_le_bytes())}
fn valid_case(vs:&[u8],ps:&[u8])->bool{
    let Some(mut d)=object()else{return false;};
    let mut m=Memory([0;SIZE]);
    // The object-address region is readable but not guest-writable; the
    // descriptor, vertex data and output pointers lie outside it.
    if !m.validate(d.address(9),8,false)||m.validate(d.address(9),8,true)||!m.validate(OUT as u64,8,true){return false;}
    if !m.descriptor(ps,vs)||create(&mut d,&mut m)!=INVALID||d.dxil_pipeline.is_some()||d.pipeline_generation!=0{return false;}
    if !m.descriptor(vs,ps)||create(&mut d,&mut m)!=OK||u64::from_le_bytes(m.0[OUT..OUT+8].try_into().unwrap())!=d.address(9){return false;}
    m.0[VA..].fill(0);m.vertices(TRI);
    if draw(&mut d,&mut m)!=OK||!unchanged(&d){return false;}
    m.0[REGS..REGS+48].fill(0xff);
    if execute(&mut d,&mut m)!=OK||d.submitted!=1{return false;}
    for y in 0..32{for x in 0..32{
        let expected=if x+y<15{
            u32::from_le_bytes([if y==0{128}else{255},if x==0{128}else{255},64,255])
        }else{BG};
        let i=4*(y*32+x);
        if d.storage[0][i..i+4]!=expected.to_le_bytes(){return false;}
    }}
    let saved=d.storage[0][..4096].try_into().map(|a:&[u8;4096]|*a).unwrap();
    let pso=d.address(9);let queue=d.address(2);
    if d.call(&mut m,110,[pso,0,0,0,0])!=0||d.dxil_pipeline.is_some(){return false;}
    // A new pipeline in the same object slot must not authorize old work.
    if !m.descriptor(vs,ps)||create(&mut d,&mut m)!=OK||d.pipeline_generation!=2{return false;}
    d.call(&mut m,125,[queue,1,LIST as u64,0,0])==REMOVED&&d.submitted==1&&d.storage[0][..4096]==saved
}
fn failure_case(vs:&[u8],ps:&[u8])->bool{
    let Some(mut d)=object()else{return false;};let mut m=Memory([0;SIZE]);
    if !m.descriptor(vs,ps)||create(&mut d,&mut m)!=OK{return false;}
    let target=Resource{slot:0,generation:1};
    if d.record(Work::Clear{target,color:0x11223344})!=OK{return false;}
    m.vertices(TRI);
    if draw(&mut d,&mut m)!=OK{return false;}
    // The clear and the first covered fragment precede the overflow.
    execute(&mut d,&mut m)==REMOVED&&d.submitted==0&&unchanged(&d)&&d.buffers[0].state==RENDER_TARGET
}
fn public_create(d:&mut Objects,m:&mut Memory,vs:&[u8],ps:&[u8],root:&[u8])->bool{
    if !m.descriptor(vs,ps){return false;}
    if empty_root(root).is_none()&&single_cbv_root(root).is_none()&&crate::shader_container::single_srv_root_table(root).is_none()&&crate::shader_container::single_srv_addressed_sampler(root).is_none()&&crate::shader_container::srv_dynamic_sampler_tables(root).is_none(){return false;}
    m.0[16..32].copy_from_slice(&ROOT);
    let device=d.address(0);
    m.0[ROOT_BLOB..ROOT_BLOB+root.len()].copy_from_slice(root);
    let args=[device,ROOT_BLOB as u64,root.len() as u64,16,104];
    // All meaningful header fields: reject an unknown version, nonempty
    // parameter/sampler declarations, bad offsets and incompatible flags.
    for (at,value) in [(44usize,99u32),(48,99),(52,25),(56,2),(60,25),(64,0)]{
        let prior:[u8;4]=m.0[ROOT_BLOB+at..ROOT_BLOB+at+4].try_into().unwrap();
        m.0[ROOT_BLOB+at..ROOT_BLOB+at+4].copy_from_slice(&value.to_le_bytes());
        let status=d.call(m,176,args);
        m.0[ROOT_BLOB+at..ROOT_BLOB+at+4].copy_from_slice(&prior);
        if status!=NOT_IMPL||d.root_generation!=0||d.refs[8]!=0{return false;}
    }
    if d.call(m,176,[device,SIZE as u64,68,16,104])!=POINTER{return false;}
    if d.call(m,176,[device,ROOT_BLOB as u64,8193,16,104])!=INVALID{return false;}
    if d.call(m,176,args)!=OK||d.root_generation!=1{return false;}
    m.0[ROOT_BLOB..ROOT_BLOB+root.len()].fill(0);

    m.0[16..32].copy_from_slice(&PSO);
    m.put(DESC,d.address(8));
    m.put(DESC+8,VA as u64);m.put(DESC+16,vs.len() as u64);
    m.put(DESC+24,PA as u64);m.put(DESC+32,ps.len() as u64);
    for (offset,value) in [(448,u32::MAX),(452,3),(456,1),(476,1),(560,1),(572,3),(576,1),(580,28),(616,1)]{
        m.0[DESC+offset..DESC+offset+4].copy_from_slice(&value.to_le_bytes());
    }
    m.0[DESC+164]=15;m.put(DESC+552,ELEMENT as u64);
    m.put(ELEMENT,SEMANTIC as u64);
    m.0[ELEMENT+12..ELEMENT+16].copy_from_slice(&2u32.to_le_bytes());
    m.0[SEMANTIC..SEMANTIC+9].copy_from_slice(b"POSITION\0");
    // Reject unsupported states, malformed pointers and missing root without
    // allocating a pipeline or changing the generation.
    for offset in [40usize,120,128,496,508,568,584,620,648]{
        let old=m.0[DESC+offset];m.0[DESC+offset]=1;
        let status=d.call(m,175,[device,DESC as u64,16,OUT as u64,0]);
        m.0[DESC+offset]=old;
        if status!=NOT_IMPL||d.pipeline_generation!=0||d.refs[9]!=0{return false;}
    }
    m.put(DESC,0);
    if d.call(m,175,[device,DESC as u64,16,OUT as u64,0])!=INVALID{return false;}
    m.put(DESC,d.address(8));
    m.put(DESC+552,SIZE as u64);
    if d.call(m,175,[device,DESC as u64,16,OUT as u64,0])!=POINTER{return false;}
    m.put(DESC+552,ELEMENT as u64);
    m.0[SEMANTIC]=b'X';
    if d.call(m,175,[device,DESC as u64,16,OUT as u64,0])!=NOT_IMPL{return false;}
    m.0[SEMANTIC]=b'P';
    if d.call(m,175,[device,DESC as u64,16,OUT as u64,0])!=OK||d.pipeline_generation!=1||d.pipeline_root!=d.root_generation{return false;}
    if d.call(m,144,[d.address(4),d.address(8),0,0,0])!=OK{return false;}
    // Shader containers, descriptor and input semantic no longer needed.
    m.0[VA..].fill(0);
    true
}
// Public IA/OM method dispatch, with either PSO constructor.
// Descriptor and scissor are captured; upload contents are read at execution.
fn bound_case(vs:&[u8],ps:&[u8],stale:bool,root:Option<&[u8]>)->bool{
    let Some(mut d)=object()else{return false;};let mut m=Memory([0;SIZE]);
    if let Some(root)=root{if !public_create(&mut d,&mut m,vs,ps,root){return false;}}else if !m.descriptor(vs,ps)||create(&mut d,&mut m)!=OK{return false;}
    d.refs[7]=1;d.refs[6]=1;d.refs[0]+=2;
    d.buffers[1]=Buffer{size:256,generation:1,heap:2,state:GENERIC_READ,..Buffer::EMPTY};
    let Some(span)=d.storage.plan(1,256)else{return false;};d.storage.install(1,span);
    d.heap_kind=2;d.heap_generation=1;d.descriptors=1;
    let device=d.address(0);let list=d.address(4);let target=d.address(5);let pso=d.address(9);
    let heap=d.heap_base();
    // Public CPU-handle getter uses the hidden Win64 return address.
    let heap_object=d.address(6);
    if d.call(&mut m,177,[heap_object,200,0,0,0])!=200||
        m.0[200..208]!=heap.to_le_bytes()||
        d.call(&mut m,177,[heap_object,OBJECT_BASE,0,0,0])!=0||
        d.call(&mut m,177,[heap_object,SIZE as u64,0,0,0])!=0{return false;}
    if d.call(&mut m,155,[device,target,0,heap,0])!=OK{return false;}
    m.put(200,heap);
    if d.call(&mut m,156,[list,1,200,0,0])!=OK||d.call(&mut m,149,[list,pso,0,0,0])!=OK||
        d.call(&mut m,150,[list,4,0,0,0])!=OK{return false;}
    // Offset 16, size 48, stride 16. Descriptor is not retained by reference.
    m.put(208,d.va(1)+16);m.put(216,(16u64<<32)|48);
    if d.call(&mut m,158,[list,0,1,208,0])!=OK{return false;}
    for (i,v) in [2u32,3,16,16].into_iter().enumerate(){m.0[224+4*i..228+4*i].copy_from_slice(&v.to_le_bytes());}
    if d.call(&mut m,160,[list,1,224,0,0])!=OK{return false;}
    m.vertices(TRI);
    let vertex=d.address(7);
    if d.call(&mut m,133,[vertex,16,REGS as u64,48,0])!=OK||d.call(&mut m,152,[list,3,1,0,0])!=OK||!unchanged(&d){return false;}
    m.0[208..240].fill(0xff);
    // Update upload data after recording and before execution. All three Z
    // values change from .25 to .5; the old descriptor/scissor must survive.
    let mut shifted=TRI;for v in &mut shifted{v[2]=0.5;}
    m.vertices(shifted);
    if d.call(&mut m,133,[vertex,16,REGS as u64,48,0])!=OK{return false;}
    if stale{
        if d.call(&mut m,110,[vertex,0,0,0,0])!=0{return false;}
        return execute(&mut d,&mut m)==REMOVED&&d.submitted==0&&unchanged(&d)&&d.scratch.empty();
    }
    if execute(&mut d,&mut m)!=OK||d.submitted!=1||!d.scratch.empty(){return false;}
    for y in 0..32{for x in 0..32{
        let expected=if x>=2&&y>=3&&x+y<15{0xff80ffffu32}else{BG};
        let i=4*(y*32+x);if d.storage[0][i..i+4]!=expected.to_le_bytes(){return false;}
    }}
    true
}
fn device_case()->bool{
    let mut d=Objects::new(OBJECT_BASE,OBJECT_BASE+8);
    let mut peer=Objects::new(OBJECT_BASE,OBJECT_BASE+8);
    let mut m=Memory([0;SIZE]);
    m.0[16..32].copy_from_slice(&DEVICE);
    m.put(OUT,123);
    let out=OUT as u64;
    if d.call(&mut m,95,[0,0xc000,16,out,0])!=0x887a0004||m.0[OUT..OUT+8]!=[0;8]||d.refs[0]!=0{return false;}
    if d.call(&mut m,95,[1,0xb000,16,out,0])!=0x887a0004||d.refs[0]!=0{return false;}
    if d.call(&mut m,95,[0,0,16,out,0])!=INVALID||d.refs[0]!=0{return false;}
    if d.call(&mut m,95,[0,0xb000,SIZE as u64,out,0])!=POINTER||d.refs[0]!=0{return false;}
    if d.call(&mut m,95,[0,0xb000,16,OBJECT_BASE,0])!=POINTER||d.refs[0]!=0{return false;}
    m.0[16..32].copy_from_slice(&PSO);
    if d.call(&mut m,95,[0,0xb000,16,out,0])!=NO_INTERFACE||d.refs[0]!=0{return false;}
    m.0[16..32].copy_from_slice(&DEVICE);
    if d.call(&mut m,95,[0,0xb000,16,0,0])!=1||d.refs[0]!=0{return false;}
    for count in [1,2]{
        if d.call(&mut m,95,[0,0xb000,16,out,0])!=OK||d.refs[0]!=count||
            m.0[OUT..OUT+8]!=OBJECT_BASE.to_le_bytes(){return false;}
    }
    if peer.call(&mut m,109,[OBJECT_BASE,0,0,0,0])!=0||peer.refs[0]!=0{return false;}
    if d.call(&mut m,110,[OBJECT_BASE,0,0,0,0])!=1||d.call(&mut m,110,[OBJECT_BASE,0,0,0,0])!=0{return false;}
    d.removed=true;
    d.call(&mut m,95,[0,0xb000,16,out,0])==REMOVED&&d.refs[0]==0&&m.0[OUT..OUT+8]==[0;8]
}
// Synthetic serialized root and real resource generation/lifetime checks.
// The separate compiler harness qualifies genuine RTS0 blobs.
fn srv_heap_case()->bool{
    let Some(mut d)=object()else{return false;};let mut m=Memory([0;SIZE]);
    let mut root=[0u8;112];root[..4].copy_from_slice(b"DXBC");root[36..40].copy_from_slice(b"RTS0");
    for (at,v) in [(20,1u32),(24,112),(28,1),(32,36),(40,68),(44,2),(48,1),(52,24),
        (56,0),(60,68),(64,1),(68,0),(72,5),(76,36),(80,1),(84,44),(88,0),(92,1),
        (96,0),(100,0),(104,3),(108,u32::MAX)]{
        root[at..at+4].copy_from_slice(&v.to_le_bytes());
    }
    m.0[16..32].copy_from_slice(&ROOT);
    m.0[ROOT_BLOB..ROOT_BLOB+root.len()].copy_from_slice(&root);
    let device=d.address(0);
    if d.call(&mut m,176,[device,ROOT_BLOB as u64,112,16,OUT as u64])!=OK||
        d.root.is_none_or(|r|!((r.count==1&&matches!(r.kinds,[3,0,0,0]|[4,0,0,0]|[5,0,0,0]))||(r.count==2&&r.kinds==[3,6,0,0]))){return false;}
    // Existing RTV heap coexists with the independent shader heap.
    d.refs[6]=1;d.refs[0]+=1;d.heap_kind=2;d.heap_generation=1;d.descriptors=1;
    let rtv=d.heap_base();
    let target=Resource{slot:0,generation:1};
    d.rtvs[0]=Some(target);
    d.refs[7]=1;d.refs[0]+=1;
    d.buffers[1]=Buffer{size:24,generation:1,texture:true,width:2,height:3,format:28,rt_allowed:false,..Buffer::EMPTY};
    let Some(span)=d.storage.plan(1,24)else{return false;};d.storage.install(1,span);
    let texture=Resource{slot:1,generation:1};
    if d.srv_heap.create(0)||d.srv_heap.create(9)||!d.srv_heap.create(2)||d.srv_heap.create(1){return false;}
    let (Some(cpu),Some(gpu))=(d.srv_heap.base(false),d.srv_heap.base(true))else{return false;};
    if d.capture_srv(gpu,target).is_some()||d.write_srv(gpu,texture)||
        d.write_srv(cpu+1,texture)||d.write_srv(cpu+64,texture)||
        d.write_srv(rtv,texture)||d.write_srv(cpu,Resource{slot:1,generation:2}){return false;}
    if !d.write_srv(cpu+32,texture)||d.capture_srv(cpu+32,target).is_some()||
        d.capture_srv(gpu+32,texture).is_some(){return false;}
    let Some(first)=d.capture_srv(gpu+32,target)else{return false;};
    if !d.srv_capture_valid(first,target)||d.rtv(rtv)!=Some(target){return false;}
    // Overwriting even with the same resource invalidates the old capture.
    if !d.write_srv(cpu+32,texture)||d.srv_capture_valid(first,target){return false;}
    let Some(second)=d.capture_srv(gpu+32,target)else{return false;};
    if d.call(&mut m,110,[d.address(7),0,0,0,0])!=0||d.srv_capture_valid(second,target){return false;}
    d.refs[7]=1;d.refs[0]+=1;
    d.buffers[1]=Buffer{size:24,generation:2,texture:true,width:2,height:3,format:28,rt_allowed:false,..Buffer::EMPTY};
    let Some(span)=d.storage.plan(1,24)else{return false;};d.storage.install(1,span);
    if d.capture_srv(gpu+32,target).is_some(){return false;}
    let new_texture=Resource{slot:1,generation:2};
    if !d.write_srv(cpu+32,new_texture){return false;}
    let Some(third)=d.capture_srv(gpu+32,target)else{return false;};
    if !d.srv_heap.release()||d.srv_capture_valid(third,target)||!d.srv_heap.create(2)||
        d.write_srv(cpu+32,new_texture)||d.capture_srv(gpu+32,target).is_some(){return false;}
    let (Some(cpu2),Some(gpu2))=(d.srv_heap.base(false),d.srv_heap.base(true))else{return false;};
    if !d.write_srv(cpu2,new_texture){return false;}
    let Some(last)=d.capture_srv(gpu2,target)else{return false;};
    if d.call(&mut m,110,[d.address(8),0,0,0,0])!=0||d.srv_capture_valid(last,target){return false;}
    d.rtv(rtv)==Some(target)&&d.srv_heap.release()&&!d.srv_heap.release()
}
fn srv_public_case()->bool{
    let Some(mut d)=object()else{return false;};let mut m=Memory([0;SIZE]);
    let device=d.address(0);let list=d.address(4);
    d.refs[6]=1;d.refs[0]+=1;d.heap_kind=2;d.heap_generation=1;d.descriptors=1;
    d.refs[7]=1;d.refs[0]+=1;
    d.buffers[1]=Buffer{size:24,generation:1,texture:true,width:2,height:3,format:28,rt_allowed:false,..Buffer::EMPTY};
    let Some(span)=d.storage.plan(1,24)else{return false;};d.storage.install(1,span);
    m.0[16..32].copy_from_slice(&HEAP);
    m.0[32..48].fill(0);m.0[36..40].copy_from_slice(&2u32.to_le_bytes());m.0[40..44].copy_from_slice(&1u32.to_le_bytes());
    if d.call(&mut m,130,[device,32,16,OUT as u64,0])!=OK||d.refs[13]!=1{return false;}
    let heap=d.address(13);
    if m.0[OUT..OUT+8]!=heap.to_le_bytes()||d.call(&mut m,130,[device,32,16,OUT as u64,0])!=FAIL{return false;}
    if d.call(&mut m,177,[heap,200,0,0,0])!=200||d.call(&mut m,178,[heap,208,0,0,0])!=208||
        d.call(&mut m,178,[heap,OBJECT_BASE,0,0,0])!=0{return false;}
    let cpu=u64::from_le_bytes(m.0[200..208].try_into().unwrap());
    let gpu=u64::from_le_bytes(m.0[208..216].try_into().unwrap());
    if cpu==gpu||cpu==d.heap_base()||d.call(&mut m,179,[device,d.address(7),0,cpu+32,0])!=OK{return false;}
    d.refs[8]=1;d.refs[0]+=1;d.root_generation=1;d.root=Some(RootLayout{count:1,kinds:[3,0,0,0]});
    if d.call(&mut m,144,[list,d.address(8),0,0,0])!=OK{return false;}
    m.put(LIST,heap);
    if d.call(&mut m,180,[list,1,LIST as u64,0,0])!=OK{return false;}
    m.put(LIST,0);
    if d.call(&mut m,181,[list,0,gpu+32,0,0])!=OK{return false;}
    let Some(capture)=d.srv_heap.table else{return false;};
    let target=Resource{slot:0,generation:1};
    if !d.srv_capture_valid(capture,target){return false;}
    if d.call(&mut m,180,[list,0,0,0,0])!=OK||d.srv_heap.table.is_some()||d.srv_heap.bound{return false;}
    if d.call(&mut m,110,[heap,0,0,0,0])!=0||d.srv_capture_valid(capture,target)||d.refs[6]!=1{return false;}
    if d.call(&mut m,130,[device,32,16,OUT as u64,0])!=OK{return false;}
    if d.srv_heap.slot(gpu,true).is_some()||d.srv_heap.slot(cpu,false).is_some(){return false;}
    // A GPU handle cannot be used for a CPU descriptor write.
    d.call(&mut m,179,[device,d.address(7),0,d.srv_heap.base(true).unwrap(),0])==INVALID&&d.removed
}
fn sampler_public_case()->bool{
    let Some(mut d)=object()else{return false;};let mut m=Memory([0;SIZE]);
    let device=d.address(0);let list=d.address(4);
    m.0[16..32].copy_from_slice(&HEAP);m.0[32..48].fill(0);
    m.0[32..36].copy_from_slice(&1u32.to_le_bytes());m.0[36..40].copy_from_slice(&2u32.to_le_bytes());m.0[40..44].copy_from_slice(&1u32.to_le_bytes());
    if d.call(&mut m,131,[device,1,0,0,0])!=32||d.call(&mut m,130,[device,32,16,OUT as u64,0])!=OK||d.refs[14]!=1{return false;}
    let heap=d.address(14);
    if m.0[OUT..OUT+8]!=heap.to_le_bytes()||d.call(&mut m,130,[device,32,16,OUT as u64,0])!=FAIL{return false;}
    if d.call(&mut m,177,[heap,200,0,0,0])!=200||d.call(&mut m,178,[heap,208,0,0,0])!=208||d.call(&mut m,177,[heap,OBJECT_BASE,0,0,0])!=0{return false;}
    let cpu=u64::from_le_bytes(m.0[200..208].try_into().unwrap());let gpu=u64::from_le_bytes(m.0[208..216].try_into().unwrap());
    for (i,v) in [0x15u32,3,3,3,0,1,8,0,0,0,0,0,0].into_iter().enumerate(){m.0[VA+4*i..VA+4*i+4].copy_from_slice(&v.to_le_bytes());}
    if d.call(&mut m,182,[device,VA as u64,cpu+32,0,0])!=OK{return false;}
    let Some(capture)=d.sampler_heap.capture(gpu+32)else{return false;};
    if capture.entry.desc.filter!=TextureFilter::Linear{return false;}
    m.0[VA..VA+52].fill(0xff);
    if !d.sampler_heap.valid(capture){return false;}
    m.0[32..36].fill(0);
    if d.call(&mut m,130,[device,32,16,OUT as u64,0])!=OK{return false;}
    let srv=d.address(13);m.put(200,srv);m.put(208,heap);
    if d.call(&mut m,180,[list,2,200,0,0])!=OK||!d.srv_heap.bound||!d.sampler_heap.bound{return false;}
    m.put(200,heap);m.put(208,srv);
    if d.call(&mut m,180,[list,2,200,0,0])!=OK||!d.srv_heap.bound||!d.sampler_heap.bound{return false;}
    m.put(200,0);m.put(208,0);
    if d.call(&mut m,180,[list,0,0,0,0])!=OK||d.srv_heap.bound||d.sampler_heap.bound{return false;}
    if d.call(&mut m,110,[heap,0,0,0,0])!=0||d.sampler_heap.valid(capture)||d.refs[13]!=1{return false;}
    m.0[32..36].copy_from_slice(&1u32.to_le_bytes());
    if d.call(&mut m,130,[device,32,16,OUT as u64,0])!=OK||d.sampler_heap.capture(gpu+32).is_some(){return false;}
    m.put(200,heap);m.put(208,heap);
    d.call(&mut m,180,[list,2,200,0,0])==INVALID&&d.poisoned&&!d.sampler_heap.bound
}
pub(super) fn qualification(vs:&[u8],ps:&[u8],overflow:&[u8],root10:&[u8],root11:&[u8])->bool{
    sampler_heap_case()&&sampler_public_case()&&srv_heap_case()&&srv_public_case()&&device_case()&&empty_root(root10)==Some(1)&&empty_root(root11)==Some(2)&&valid_case(vs,ps)&&failure_case(vs,overflow)&&bound_case(vs,ps,false,None)&&bound_case(vs,ps,true,None)&&bound_case(vs,ps,false,Some(root10))&&bound_case(vs,ps,true,Some(root11))
}

 // Qualify actual serialized root CBV binding without claiming shader reads.
 // The public PSO compiler must still refuse a resource-bearing root.
pub(super) fn cbv_qualification(root10:&[u8],root11:&[u8])->bool{
    if single_cbv_root(root10)!=Some(1)||single_cbv_root(root11)!=Some(2){return false;}
    for root in [root10,root11]{
        for n in 0..root.len(){if single_cbv_root(&root[..n]).is_some(){return false;}}
        for (at,value) in [(48usize,2u32),(52,28),(56,1),(64,0),(68,3),(72,5),(76,24),(80,1),(84,1)]{
            let mut bad=[0u8;92];bad[..root.len()].copy_from_slice(root);
            bad[at..at+4].copy_from_slice(&value.to_le_bytes());
            if single_cbv_root(&bad[..root.len()]).is_some(){return false;}
        }
        let Some(mut d)=object()else{return false;};let mut m=Memory([0;SIZE]);
        m.0[16..32].copy_from_slice(&ROOT);
        m.0[ROOT_BLOB..ROOT_BLOB+root.len()].copy_from_slice(root);
        let device=d.address(0);let list=d.address(4);
        if d.call(&mut m,176,[device,ROOT_BLOB as u64,root.len() as u64,16,OUT as u64])!=OK{return false;}
        if d.root.is_none_or(|r|r.count!=1||r.kinds!=[1,0,0,0]){return false;}
        m.0[ROOT_BLOB..ROOT_BLOB+root.len()].fill(0);
        // Slot one: upload buffer with two aligned constant-buffer windows.
        d.refs[7]=1;d.refs[0]+=1;
        d.buffers[1]=Buffer{size:512,generation:1,heap:2,state:GENERIC_READ,..Buffer::EMPTY};
        let Some(span)=d.storage.plan(1,512)else{return false;};d.storage.install(1,span);
        if d.call(&mut m,144,[list,d.address(8),0,0,0])!=OK{return false;}
        let va=d.va(1);
        if d.binding_valid(d.binding)||d.call(&mut m,145,[list,0,va+256,0,0])!=OK||!d.binding_valid(d.binding){return false;}
        let Binding::Cbv(view)=d.binding.bindings[0]else{return false;};
        if view.resource.slot!=1||view.offset!=256||view.len!=256{return false;}
        // Captured binding becomes invalid after release. Reallocation at
        // the same object address must not revive the old resource token.
        if d.call(&mut m,110,[d.address(7),0,0,0,0])!=0||d.binding_valid(d.binding){return false;}
        d.refs[7]=1;d.refs[0]+=1;
        d.buffers[1]=Buffer{size:512,generation:2,heap:2,state:GENERIC_READ,..Buffer::EMPTY};
        let Some(span)=d.storage.plan(1,512)else{return false;};d.storage.install(1,span);
        if d.binding_valid(d.binding)||d.call(&mut m,145,[list,0,d.va(1),0,0])!=OK||!d.binding_valid(d.binding){return false;}
        // Incomplete pipeline descriptors still cannot create a pipeline.
        m.0[16..32].copy_from_slice(&PSO);m.put(DESC,d.address(8));
        if d.call(&mut m,175,[device,DESC as u64,16,OUT as u64,0])!=NOT_IMPL||d.refs[9]!=0{return false;}
        if d.call(&mut m,145,[list,0,d.va(1)+1,0,0])==OK{return false;}
    }
    true
}

 // Separate upload slots exercise a captured CBV independently of vertex
 // resource lifetime. Mode 1 releases the CBV; mode 2 overflows mid-draw.
fn cbv_draw_case(vs:&[u8],ps:&[u8],root:&[u8],mode:u8)->bool{
    let Some(mut d)=object()else{return false;};let mut m=Memory([0;SIZE]);
    if !public_create(&mut d,&mut m,vs,ps,root){return false;}
    d.refs[6]=1;d.refs[7]=1;d.refs[12]=1;d.refs[0]+=3;
    for (slot,size) in [(1,256),(2,512)]{
        d.buffers[slot]=Buffer{size,generation:1,heap:2,state:GENERIC_READ,..Buffer::EMPTY};
        let Some(span)=d.storage.plan(slot,size)else{return false;};d.storage.install(slot,span);
    }
    d.heap_kind=2;d.heap_generation=1;d.descriptors=1;
    let device=d.address(0);let list=d.address(4);let target=d.address(5);let pso=d.address(9);
    let heap=d.heap_base();m.put(200,heap);
    if d.call(&mut m,155,[device,target,0,heap,0])!=OK||
        d.call(&mut m,156,[list,1,200,0,0])!=OK||
        d.call(&mut m,149,[list,pso,0,0,0])!=OK||
        d.call(&mut m,150,[list,4,0,0,0])!=OK{return false;}
    m.put(208,d.va(1));m.put(216,(16u64<<32)|48);
    if d.call(&mut m,158,[list,0,1,208,0])!=OK{return false;}
    m.vertices(TRI);
    if d.call(&mut m,133,[d.address(7),0,REGS as u64,48,0])!=OK{return false;}
    let cbv=d.va(2)+256;
    if d.call(&mut m,145,[list,0,cbv,0,0])!=OK{return false;}
    if mode==2&&d.record(Work::Clear{target:Resource{slot:0,generation:1},color:0x12345678})!=OK{return false;}
    if d.call(&mut m,152,[list,3,1,0,0])!=OK||!unchanged(&d){return false;}
    // Rebinding after recording cannot change the captured 256-byte window.
    if d.call(&mut m,145,[list,0,d.va(2),0,0])!=OK{return false;}
    let values=if mode==2{[3.0e38f32,0.5,2.0,0.5]}else{[0.25f32,0.5,2.0,0.5]};
    for (i,v) in values.iter().enumerate(){m.0[REGS+4*i..REGS+4*i+4].copy_from_slice(&v.to_le_bytes());}
    if d.call(&mut m,133,[d.address(12),256,REGS as u64,16,0])!=OK{return false;}
    if mode==1&&d.call(&mut m,110,[d.address(12),0,0,0,0])!=0{return false;}
    if mode!=0{return execute(&mut d,&mut m)==REMOVED&&d.submitted==0&&unchanged(&d)&&d.buffers[0].state==RENDER_TARGET&&d.scratch.empty();}
    if execute(&mut d,&mut m)!=OK||d.submitted!=1||!d.scratch.empty(){return false;}
    for y in 0..32{for x in 0..32{
        let expected=if x+y<15{
            // p * [.25,.5,2,.5], independently quantized from pixel centers.
            u32::from_le_bytes([(((2*x+1)*255+4)/8).min(255)as u8,(((2*y+1)*255+2)/4).min(255)as u8,128,128])
        }else{BG};
        let i=4*(y*32+x);if d.storage[0][i..i+4]!=expected.to_le_bytes(){return false;}
    }}
    true
}
pub(super) fn cbv_draw_qualification(vs:&[u8],ps:&[u8],root10:&[u8],root11:&[u8])->bool{
    cbv_draw_case(vs,ps,root10,0)&&cbv_draw_case(vs,ps,root11,0)&&
    cbv_draw_case(vs,ps,root11,1)&&cbv_draw_case(vs,ps,root11,2)
}

// Actual DXC pixel shader plus upload-copy/barrier/draw transaction. The
// same three resource slots carry RTV, upload vertices/texels and SRV.
pub(super) fn srv_draw_qualification(vs:&[u8],ps:&[u8],root:&[u8])->bool{
    if crate::shader_container::srv_dynamic_sampler_tables(root).is_some(){
        return srv_draw_case(vs,ps,root,Some(crate::shader_container::StaticFilter::Point),true,3,28,None)&&srv_draw_case(vs,ps,root,Some(crate::shader_container::StaticFilter::Linear),true,3,28,None)&&srv_draw_case(vs,ps,root,Some(crate::shader_container::StaticFilter::Point),true,1,28,None)&&srv_draw_case(vs,ps,root,Some(crate::shader_container::StaticFilter::Point),true,2,28,None)&&srv_draw_case(vs,ps,root,Some(crate::shader_container::StaticFilter::Point),true,4,28,None);
    }
    let policy=crate::shader_container::single_srv_addressed_sampler(root).map(|(_,p)|p);
    // Existing independent pixel oracle supports uniform U/V and black border.
    if policy.is_some_and(|p|p.address[0]!=p.address[1]||p.border!=0){return false;}
    if !srv_draw_case(vs,ps,root,policy.map(|p|p.filter),false,policy.map_or(3,|p|p.address[0]),28,None){return false;}
    if policy.is_none(){
        for format in [87,49,61]{if !srv_draw_case(vs,ps,root,None,false,3,format,None){return false;}}
    }
    true
}
pub(super) fn mip_draw_qualification(vs:&[u8],ps:&[u8],root:&[u8])->bool{
    if crate::shader_container::srv_dynamic_sampler_tables(root).is_none(){return false;}
    use crate::shader_container::StaticFilter::{Point,Linear};
    srv_draw_case(vs,ps,root,Some(Point),true,3,28,Some(1.0))&&
        srv_draw_case(vs,ps,root,Some(Linear),true,3,28,Some(1.0))&&
        srv_draw_case(vs,ps,root,Some(Point),true,3,28,Some(0.0))&&
        srv_draw_case(vs,ps,root,Some(Linear),true,3,28,Some(0.5))
}
fn srv_draw_case(vs:&[u8],ps:&[u8],root:&[u8],filter:Option<crate::shader_container::StaticFilter>,dynamic:bool,address:u32,format:u32,mip:Option<f32>)->bool{
    let Some(bpp)=texel_bytes(format)else{return false;};
    for mode in 0..if address!=3||format!=28{1}else if dynamic{6}else if filter.is_some(){3}else{4}{
        let Some(mut d)=object()else{return false;};let mut m=Memory([0;SIZE]);
        if !public_create(&mut d,&mut m,vs,ps,root){return false;}
        if d.dxil_pipeline.as_ref().is_none_or(|p|p.needs_mips()!=dynamic){return false;}
        d.refs[6]=1;d.refs[7]=1;d.refs[12]=1;d.refs[0]+=3;
        d.buffers[1]=Buffer{size:1536,generation:1,heap:2,state:GENERIC_READ,..Buffer::EMPTY};
        let width=if mode==3&&!dynamic{1}else{2};
        d.buffers[2]=Buffer{size:usize::from(width)*3*bpp+if mip.is_some(){4}else{0},generation:1,texture:true,width,height:3,format,rt_allowed:false,..Buffer::EMPTY};
        if mip.is_some(){d.mip_levels[2]=2;}
        for slot in 1..3{let Some(span)=d.storage.plan(slot,d.buffers[slot].size)else{return false;};d.storage.install(slot,span);}
        d.heap_kind=2;d.heap_generation=1;d.descriptors=1;
        let device=d.address(0);let list=d.address(4);let target=d.address(5);let pso=d.address(9);
        let heap=d.heap_base();m.put(200,heap);
        if d.call(&mut m,155,[device,target,0,heap,0])!=OK||
            d.call(&mut m,156,[list,1,200,0,0])!=OK||
            d.call(&mut m,149,[list,pso,0,0,0])!=OK||
            d.call(&mut m,150,[list,4,0,0,0])!=OK{return false;}
        m.put(208,d.va(1));m.put(216,(16u64<<32)|48);
        if d.call(&mut m,158,[list,0,1,208,0])!=OK{return false;}
        m.vertices(TRI);
        if d.call(&mut m,133,[d.address(7),0,REGS as u64,48,0])!=OK{return false;}
        let image=Resource{slot:2,generation:1};
        let upload=Resource{slot:1,generation:1};
        let src=CopyLocation{resource:upload,offset:512,pitch:256,width,height:3,format,buffer:true};
        let Some(dst)=d.texture_location(image)else{return false;};
        let sample:&[u8]=match format{28=>&[64,128,128,0],87=>&[128,128,64,0],49=>&[64,128],61=>&[64],_=>return false};
        d.storage[1][1024+bpp..1024+2*bpp].copy_from_slice(sample);
        if filter.is_some(){d.storage[1][772..776].copy_from_slice(&[64,128,128,0]);}
        if d.record(Work::Barrier{resource:image,before:COMMON,after:COPY_DEST})!=OK||
            d.record(Work::BufferTextureCopy{dst,src,region:Region{left:0,top:0,right:width,bottom:3},x:0,y:0})!=OK{return false;}
        if mip.is_some(){
            // Public CopyTextureRegion consumes subresource 1 and a separate
            // upload footprint at 0x100. Use offset 0 (512-aligned) instead,
            // away from the 48-byte vertex data by moving the footprint to 0x600.
            // Existing upload allocation ends at 0x600; use its unused tail
            // row at 0x400 only after the base copy via another aligned region.
            // Offset zero is the vertex prefix; place level 1 at 0x200 and
            // choose its first texel, a base-row texel that remains unused
            // by the mip-zero sample oracle (clamp samples rows 1 and 2).
            d.storage[1][512..516].copy_from_slice(&[0,0,255,0]);
            let mut raw=[0u8;48];raw[..8].copy_from_slice(&d.address(12).to_le_bytes());
            raw[16..20].copy_from_slice(&1u32.to_le_bytes());m.0[VA..VA+48].copy_from_slice(&raw);
            raw.fill(0);raw[..8].copy_from_slice(&d.address(7).to_le_bytes());raw[8..12].copy_from_slice(&1u32.to_le_bytes());raw[16..24].copy_from_slice(&512u64.to_le_bytes());
            for (i,v) in [28u32,1,1,1,256].into_iter().enumerate(){raw[24+4*i..28+4*i].copy_from_slice(&v.to_le_bytes());}
            m.0[VA+48..VA+96].copy_from_slice(&raw);
            if d.call(&mut m,166,[list,VA as u64,0,(VA+48)as u64,0])!=OK{return false;}
        }
        if mode!=1&&d.record(Work::Barrier{resource:image,before:COPY_DEST,after:PIXEL_SHADER_RESOURCE})!=OK{return false;}
        m.0[16..32].copy_from_slice(&HEAP);m.0[32..48].fill(0);m.0[36..40].copy_from_slice(&1u32.to_le_bytes());m.0[40..44].copy_from_slice(&1u32.to_le_bytes());
        if d.call(&mut m,130,[device,32,16,OUT as u64,0])!=OK{return false;}
        let shader_heap=d.address(13);let cpu=d.srv_heap.base(false).unwrap();let gpu=d.srv_heap.base(true).unwrap();
        if d.call(&mut m,179,[device,d.address(12),0,cpu,0])!=OK{return false;}
        m.put(LIST,shader_heap);
        let mut sampler_cpu=0;
        if dynamic{
            m.0[32..36].copy_from_slice(&1u32.to_le_bytes());
            if d.call(&mut m,130,[device,32,16,OUT as u64,0])!=OK{return false;}
            sampler_cpu=d.sampler_heap.base(false).unwrap();let sampler_gpu=d.sampler_heap.base(true).unwrap();
            let f=if filter==Some(crate::shader_container::StaticFilter::Linear){0x15}else{0};
            for (i,v) in [f,address,address,3,0,1,8,0,0,0,0,0,mip.unwrap_or(0.0).to_bits()].into_iter().enumerate(){m.0[VA+4*i..VA+4*i+4].copy_from_slice(&v.to_le_bytes());}
            if d.call(&mut m,182,[device,VA as u64,sampler_cpu,0,0])!=OK{return false;}
            m.put(LIST+8,d.address(14));
            if d.call(&mut m,180,[list,2,LIST as u64,0,0])!=OK||d.call(&mut m,181,[list,0,gpu,0,0])!=OK{return false;}
            if mode==5{
                if d.call(&mut m,152,[list,3,1,0,0])!=INVALID||!unchanged(&d){return false;}
                continue;
            }
            if d.call(&mut m,181,[list,1,sampler_gpu,0,0])!=OK{return false;}
        }else if d.call(&mut m,180,[list,1,LIST as u64,0,0])!=OK||d.call(&mut m,181,[list,0,gpu,0,0])!=OK{return false;}
        if d.call(&mut m,152,[list,3,1,0,0])!=OK||!unchanged(&d){return false;}
        if dynamic&&mode==3&&d.call(&mut m,182,[device,VA as u64,sampler_cpu,0,0])!=OK{return false;}
        if dynamic&&mode==4&&d.call(&mut m,110,[d.address(14),0,0,0,0])!=0{return false;}
        if mode==2&&d.call(&mut m,179,[device,d.address(12),0,cpu,0])!=OK{return false;}
        if mode!=0{
            if execute(&mut d,&mut m)!=REMOVED||d.submitted!=0||!unchanged(&d)||d.buffers[2].state!=COMMON||
                d.storage[2][..d.buffers[2].size].iter().any(|&b|b!=0)||!d.scratch.empty(){return false;}
        }else{
            if execute(&mut d,&mut m)!=OK||d.submitted!=1||d.buffers[2].state!=PIXEL_SHADER_RESOURCE||!d.scratch.empty(){return false;}
            for y in 0..32{for x in 0..32{
                let expected=if x+y<15{
                    let linear=filter==Some(crate::shader_container::StaticFilter::Linear)&&x==0;
                    // Independent oracle for p.xy at half-integer pixels:
                    // wrap always chooses the right middle texel; mirror
                    // alternates columns; border is outside except at (0,0).
                    let colored=match address{1=>true,2=>x%2==0,4=>x==0&&y==0,_=>true};
                    if mip==Some(1.0){u32::from_le_bytes([if x==0{128}else{255},if y==0{128}else{255},255,255])}
                    else if mip==Some(0.5){u32::from_le_bytes([if x==0{144}else{255},if y==0{if x==0{160}else{192}}else{255},if x==0{223}else{255},255])}
                    else if format==49||format==61{u32::from_le_bytes([if x==0{192}else{255},if format==61&&y==0{128}else{255},64,255])}
                    else if !colored{u32::from_le_bytes([if x==0{128}else{255},if y==0{128}else{255},64,255])}
                    else{u32::from_le_bytes([if x==0{if linear{160}else{192}}else{255},if linear&&y==0{192}else{255},if linear{128}else{192},255])}
                }else{BG};
                let i=4*(y*32+x);if d.storage[0][i..i+4]!=expected.to_le_bytes(){return false;}
            }}
        }
    }
    true
}
