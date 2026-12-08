//! Opt-in D3D12-shaped COM object experiment. Never advertises a feature level.
use crate::file_calls::UserMemory;
#[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
#[path="dxil_guest_commands.rs"]
mod dxil_guest_commands;
#[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
pub fn dxil_guest_qualification(vs:&[u8],ps:&[u8],overflow:&[u8],root10:&[u8],root11:&[u8])->bool{dxil_guest_commands::qualification(vs,ps,overflow,root10,root11)}
#[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
pub fn dxil_cbv_qualification(root10:&[u8],root11:&[u8])->bool{dxil_guest_commands::cbv_qualification(root10,root11)}
#[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
pub fn dxil_srv_draw_qualification(vs:&[u8],ps:&[u8],root:&[u8])->bool{dxil_guest_commands::srv_draw_qualification(vs,ps,root)}
#[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
pub fn dxil_mip_draw_qualification(vs:&[u8],ps:&[u8],root:&[u8])->bool{dxil_guest_commands::mip_draw_qualification(vs,ps,root)}
#[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
pub fn dxil_cbv_draw_qualification(vs:&[u8],ps:&[u8],root10:&[u8],root11:&[u8])->bool{dxil_guest_commands::cbv_draw_qualification(vs,ps,root10,root11)}
#[cfg(any(feature="win32-d3d12-object-self-test",shader_draw_host))]
#[path="programmed_commands.rs"]
mod programmed_commands;
#[cfg(any(feature="win32-d3d12-object-self-test",shader_draw_host))]
pub fn programmed_commands_qualification(frame:&mut[u32;1024])->bool{programmed_commands::qualification(frame)}

const OK:u64=0;
const INVALID:u64=0x80070057;
const NO_INTERFACE:u64=0x80004002;
const POINTER:u64=0x80004003;
const NOT_IMPL:u64=0x80004001;
const FAIL:u64=0x80004005;
const UNKNOWN:[u8;16]=[0,0,0,0,0,0,0,0,0xc0,0,0,0,0,0,0,0x46];
const OBJECT:[u8;16]=[0x8f,0xc2,0xfe,0xc4,0x66,0x79,0x95,0x4e,0x9f,0x94,0xf4,0x31,0xcb,0x56,0xc3,0xb8];
const DEVICE:[u8;16]=[0xf1,0x19,0x98,0x18,0xb6,0x1d,0x57,0x4b,0xbe,0x54,0x18,0x21,0x33,0x9b,0x85,0xf7];
const CHILD:[u8;16]=[0x4b,0xb9,0x5d,0x90,0x0c,0xa0,0x40,0x41,0x9d,0xf5,0x2b,0x64,0xca,0x9e,0xa3,0x57];
const PAGEABLE:[u8;16]=[0xfb,0x58,0xee,0x63,0x68,0x12,0x35,0x48,0x86,0xda,0xf0,0x08,0xce,0x62,0xf0,0xd6];
const FENCE:[u8;16]=[0xcf,0x3d,0x75,0x0a,0xd8,0xc4,0x91,0x4b,0xad,0xf6,0xbe,0x5a,0x60,0xd9,0x5a,0x76];
const QUEUE:[u8;16]=[0xa6,0x70,0xc8,0x0e,0x7e,0x5d,0x22,0x4c,0x8c,0xfc,0x5b,0xaa,0xe0,0x76,0x16,0xed];
const ALLOC:[u8;16]=[0xe4,0xde,0x02,0x61,0x59,0xaf,0x09,0x4b,0xb9,0x99,0xb4,0x4d,0x73,0xf0,0x9b,0x24];
const LIST:[u8;16]=[0x0f,0x0d,0x16,0x5b,0x1b,0xac,0x85,0x41,0x8b,0xa8,0xb3,0xae,0x42,0xa5,0xa4,0x55];
const BASE_LIST:[u8;16]=[0x1c,0xd9,0x16,0x71,0xe4,0xe7,0xce,0x47,0xb8,0xc6,0xec,0x81,0x68,0xf4,0x37,0xe5];
const RESOURCE:[u8;16]=[0xbe,0x42,0x64,0x69,0x2e,0xa7,0x59,0x40,0xbc,0x79,0x5b,0x5c,0x98,0x04,0x0f,0xad];
const HEAP:[u8;16]=[0x1d,0x47,0xfb,0x8e,0x6c,0x61,0x49,0x4f,0x90,0xf7,0x12,0x7b,0xb7,0x63,0xfa,0x51];
const ROOT:[u8;16]=[0x66,0x6b,0x4a,0xc5,0xdf,0x72,0xe8,0x4e,0x8b,0xe5,0xa9,0x46,0xa1,0x42,0x92,0x14];
const PSO:[u8;16]=[0xf3,0x30,0x5a,0x76,0x24,0xf6,0x6f,0x4c,0xa8,0x28,0xac,0xe9,0x48,0x62,0x24,0x45];
const REMOVED:u64=0x887a0005;
const COMMON:u32=0;
const GENERIC_READ:u32=0xac3;
const RENDER_TARGET:u32=4;
const DEPTH_WRITE:u32=16;
const DSV_BASE:u64=0x300000000000;
const COPY_DEST:u32=0x400;
const PIXEL_SHADER_RESOURCE:u32=0x80;
const COPY_SOURCE:u32=0x800;
const COMMANDS:usize=16;
#[cfg(any(feature="win32-d3d12-object-self-test",shader_draw_host))]
const SHADER_CAPACITY:usize=1024;
#[cfg(any(feature="win32-d3d12-object-self-test",shader_draw_host))]
struct GuestPipeline{vertex:[u8;SHADER_CAPACITY],pixel:[u8;SHADER_CAPACITY],vertex_len:usize,pixel_len:usize}
const VA_BASE:u64=0x100000000000;
const CPU_BASE:u64=0x200000000000;
const MAX_GENERATION:u64=0xffff_ffff;
pub const RESOURCE_SLOTS:usize=3;
pub const BUFFER_CAPACITY:usize=32768;
const COPY_TEXTURE_LIMIT:u32=128;
const COPY_CHUNK:usize=4096;
pub const GRAPHICS_MAPPING_PAGES:usize=BUFFER_CAPACITY/COPY_CHUNK;
pub const GRAPHICS_POOL_PAGES:usize=16;
// The per-task pool allocates independent physical frames to a contiguous
// virtual lease. Capacity is bounded; no allocation after task preparation.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct GraphicsLease{pub pages:usize,pub indices:[usize;GRAPHICS_MAPPING_PAGES]}
#[derive(Clone,Copy)]
pub struct GraphicsPagePool{used:u16,slots:[Option<GraphicsLease>;RESOURCE_SLOTS]}
impl GraphicsPagePool{
    pub const fn new()->Self{Self{used:0,slots:[None;RESOURCE_SLOTS]}}
    pub fn lease(&self,slot:usize)->Option<GraphicsLease>{self.slots.get(slot).copied().flatten()}
    pub fn empty(&self)->bool{self.used==0&&self.slots.iter().all(Option::is_none)}
    pub fn reserve(&mut self,slot:usize,pages:usize)->Option<GraphicsLease>{
        if slot>=RESOURCE_SLOTS||self.slots[slot].is_some()||pages==0||pages>GRAPHICS_MAPPING_PAGES{return None;}
        let mut lease=GraphicsLease{pages,indices:[0;GRAPHICS_MAPPING_PAGES]};
        let mut mask=self.used;let mut count=0;
        for i in 0..GRAPHICS_POOL_PAGES{
            if mask&(1u16<<i)!=0{continue;}
            lease.indices[count]=i;mask|=1u16<<i;count+=1;
            if count==pages{self.used=mask;self.slots[slot]=Some(lease);return Some(lease);}
        }
        None
    }
    pub fn release(&mut self,slot:usize)->bool{
        let Some(lease)=self.lease(slot)else{return false;};
        let mask=lease.indices[..lease.pages].iter().fold(0u16,|mask,&i|mask|(1u16<<i));
        if self.used&mask!=mask{return false;}
        self.used&=!mask;self.slots[slot]=None;true
    }
}
// Per-context committed and transactional banks. Each resource gets only
// its rounded-up page count, with no guest-visible pointers into either bank.
const BACKING_PAGES:usize=RESOURCE_SLOTS*GRAPHICS_MAPPING_PAGES;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct BackingSpan{first:usize,pages:usize}
impl BackingSpan{
    fn range(self)->core::ops::Range<usize>{self.first*COPY_CHUNK..(self.first+self.pages)*COPY_CHUNK}
    fn mask(self)->u32{((1u32<<self.pages)-1)<<self.first}
}
struct BackingStore{bytes:[u8;BACKING_PAGES*COPY_CHUNK],slots:[Option<BackingSpan>;RESOURCE_SLOTS]}
impl BackingStore{
    const fn new()->Self{Self{bytes:[0;BACKING_PAGES*COPY_CHUNK],slots:[None;RESOURCE_SLOTS]}}
    fn plan(&self,slot:usize,size:usize)->Option<BackingSpan>{
        if slot>=RESOURCE_SLOTS||size==0||size>BUFFER_CAPACITY{return None;}
        let pages=size.div_ceil(COPY_CHUNK);
        let used=self.slots.iter().enumerate().filter(|(i,_)|*i!=slot)
            .filter_map(|(_,s)|*s).fold(0u32,|mask,s|mask|s.mask());
        (0..=BACKING_PAGES-pages).map(|first|BackingSpan{first,pages}).find(|s|s.mask()&used==0)
    }
    fn install(&mut self,slot:usize,span:BackingSpan){
        self.release(slot);self.bytes[span.range()].fill(0);self.slots[slot]=Some(span);
    }
    fn release(&mut self,slot:usize){
        if let Some(span)=self.slots[slot].take(){self.bytes[span.range()].fill(0);}
    }
    fn get(&self,slot:usize)->&[u8]{
        if let Some(span)=self.slots[slot]{&self.bytes[span.range()]}else{&[]}
    }
    fn get_mut(&mut self,slot:usize)->&mut[u8]{
        if let Some(span)=self.slots[slot]{&mut self.bytes[span.range()]}else{&mut self.bytes[..0]}
    }
    fn pair(&mut self,dst:usize,src:usize)->Option<(&mut[u8],&[u8])>{
        if dst==src{return None;}
        let a=self.slots.get(dst).copied().flatten()?.range();
        let b=self.slots.get(src).copied().flatten()?.range();
        if a.end<=b.start{let (left,right)=self.bytes.split_at_mut(b.start);Some((&mut left[a],&right[..b.len()]))}
        else if b.end<=a.start{let (left,right)=self.bytes.split_at_mut(a.start);Some((&mut right[..a.len()],&left[b]))}
        else{None}
    }
    // Only supervisor metadata refers to these offsets. Guest virtual
    // mappings and generation-tagged synthetic addresses remain unchanged.
    fn compact(&mut self){
        let mut next=0;
        for first in 0..BACKING_PAGES{
            if let Some(slot)=self.slots.iter().position(|s|s.is_some_and(|x|x.first==first)){
                let old=self.slots[slot].unwrap();
                let new=BackingSpan{first:next,pages:old.pages};
                if old!=new{self.bytes.copy_within(old.range(),new.range().start);self.slots[slot]=Some(new);}
                next+=old.pages;
            }
        }
        self.bytes[next*COPY_CHUNK..].fill(0);
    }
    fn empty(&self)->bool{self.slots.iter().all(Option::is_none)&&self.bytes.iter().all(|&x|x==0)}
    fn snapshot(&mut self,source:&Self){
        self.clear();self.slots=source.slots;
        for span in self.slots.into_iter().flatten(){let range=span.range();self.bytes[range.clone()].copy_from_slice(&source.bytes[range]);}
    }
    fn clear(&mut self){for slot in 0..RESOURCE_SLOTS{self.release(slot);}}
}
impl core::ops::Index<usize> for BackingStore{type Output=[u8];fn index(&self,slot:usize)->&[u8]{self.get(slot)}}
impl core::ops::IndexMut<usize> for BackingStore{fn index_mut(&mut self,slot:usize)->&mut[u8]{self.get_mut(slot)}}
const RESOURCE_OBJECTS:[usize;RESOURCE_SLOTS]=[5,7,12];
const OBJECT_SLOTS:usize=15;
const DEPTH_SLOT:usize=usize::MAX;
// Explicit single-plane uncompressed DXGI formats; no typeless aliases.
fn texel_bytes(format:u32)->Option<usize>{match format{28|87=>Some(4),49=>Some(2),61=>Some(1),_=>None}}
// Exact tightly packed native mip layout. Limit levels to the complete
// chain and to the existing backing pool; dimensions never reach zero.
fn mip_layout(width:u8,height:u8,format:u32,levels:u8,index:u32)->Option<(usize,u8,u8,usize)>{
    if width==0||height==0||levels==0||levels>8||index>=u32::from(levels){return None;}
    let bpp=texel_bytes(format)?;let(mut w,mut h,mut total)=(width,height,0usize);let mut selected=None;
    for i in 0..levels{
        let size=usize::from(w)*usize::from(h)*bpp;
        if u32::from(i)==index{selected=Some((total,w,h));}
        total=total.checked_add(size)?;
        if w==1&&h==1&&i+1!=levels{return None;}
        w=(w/2).max(1);h=(h/2).max(1);
    }
    if total>BUFFER_CAPACITY{return None;}
    let (offset,w,h)=selected?;Some((offset,w,h,total))
}
#[derive(Clone,Copy)]
struct Buffer{size:usize,generation:u64,texture:bool,width:u8,height:u8,format:u32,rt_allowed:bool,state:u32,heap:u32,mapped:u64,maps:u32}
impl Buffer{const EMPTY:Self=Self{size:0,generation:0,texture:false,width:32,height:32,format:28,rt_allowed:true,state:COMMON,heap:1,mapped:0,maps:0};}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Resource{slot:usize,generation:u64}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Region{left:u8,top:u8,right:u8,bottom:u8}
impl Region{
    const FULL:Self=Self{left:0,top:0,right:32,bottom:32};
    fn checked(l:u32,t:u32,r:u32,b:u32)->Option<Self>{
        (l<=r&&t<=b&&r<=32&&b<=32).then_some(Self{left:l as u8,top:t as u8,right:r as u8,bottom:b as u8})
    }
    fn checked_copy(l:u32,t:u32,r:u32,b:u32)->Option<Self>{
        (l<=r&&t<=b&&r<=COPY_TEXTURE_LIMIT&&b<=COPY_TEXTURE_LIMIT).then_some(Self{left:l as u8,top:t as u8,right:r as u8,bottom:b as u8})
    }
    fn contains(self,x:usize,y:usize)->bool{x>=self.left as usize&&x<self.right as usize&&y>=self.top as usize&&y<self.bottom as usize}
    // Exact nonnegative integer IEEE-754 inputs only. No kernel FPU use.
    fn integer(bits:u32)->Option<u32>{
        (0..=32u32).find(|&n|{let encoded=if n==0{0}else{let e=31-n.leading_zeros();((127+e)<<23)|((n<<(23-e))&0x7fffff)};bits==encoded})
    }
    fn viewport(raw:[u8;24])->Option<Self>{
        let word=|i:usize|u32::from_le_bytes(raw[i..i+4].try_into().unwrap());
        let x=Self::integer(word(0))?;let y=Self::integer(word(4))?;
        let w=Self::integer(word(8))?;let h=Self::integer(word(12))?;
        if w==0||h==0||word(16)!=0||word(20)!=0x3f800000{return None;}
        Self::checked(x,y,x+w,y+h)
    }
    fn rect(raw:[u8;16])->Option<Self>{
        let word=|i:usize|u32::from_le_bytes(raw[i..i+4].try_into().unwrap());
        Self::checked(word(0),word(4),word(8),word(12))
    }
    fn transform(self,v:crate::software_gpu::depth::Vertex)->crate::software_gpu::depth::Vertex{
        // The private vertex format denotes a canonical 0..32 square.
        // Integer floor projection is deliberately bounded, not full D3D NDC.
        let x=u16::from(self.left)+u16::from(v.x)*u16::from(self.right-self.left)/32;
        let y=u16::from(self.top)+u16::from(v.y)*u16::from(self.bottom-self.top)/32;
        crate::software_gpu::depth::Vertex{x:x as u8,y:y as u8,z:v.z}
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Blend{factor:[u8;4]}
impl Blend{
    const ONE:Self=Self{factor:[2;4]};
    fn parse(raw:[u8;16])->Option<Self>{
        let mut factor=[0;4];
        for (i,b) in raw.chunks_exact(4).enumerate(){
            factor[i]=match u32::from_le_bytes(b.try_into().unwrap()){0=>0,0x3f000000=>1,0x3f800000=>2,_=>return None};
        }
        Some(Self{factor})
    }
    // Constant blend factor / inverse blend factor, ADD, RGBA8.
    // Integer nearest rounding, with half ties upward.
    fn apply(self,src:u32,dst:u32,mask:u8)->u32{
        let mut result=dst;
        for i in 0..4{
            if mask&(1<<i)==0{continue;}
            let s=(src>>(8*i))&255;let d=(dst>>(8*i))&255;let f=u32::from(self.factor[i]);
            let v=(s*f+d*(2-f)+1)/2;
            result=(result&!(255<<(8*i)))|(v<<(8*i));
        }
        result
    }
}
// Private pipeline selector bits 16..21 encode an explicit depth policy:
// bit 16 tag, bits 17..20 comparison (0 disables), bit 21 write enable.
// Zero upper bits retain the original LESS + writes policy.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct DepthPolicy{compare:u8,write:bool}
impl DepthPolicy{
    const DEFAULT:Self=Self{compare:2,write:true};
    fn parse(selector:u64)->Option<Self>{
        let control=(selector>>16)&63;
        if control==0{return Some(Self::DEFAULT);}
        if control&!63!=0||control&1==0{return None;}
        let compare=((control>>1)&15)as u8;let write=control&32!=0;
        if compare>8||(compare==0&&write){return None;}
        Some(Self{compare,write})
    }
    fn passes(self,src:u16,dst:u16)->bool{
        match self.compare{0|8=>true,1=>false,2=>src<dst,3=>src==dst,
            4=>src<=dst,5=>src>dst,6=>src!=dst,7=>src>=dst,_=>false}
    }
}
// Optional stencil policy occupies bits 22..54 of the private selector.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct StencilPolicy{read:u8,write:u8,compare:u8,fail:u8,depth_fail:u8,pass:u8}
impl StencilPolicy{
    fn parse(selector:u64)->Option<Option<Self>>{
        let bits=(selector>>22)&((1u64<<33)-1);
        if bits==0{return Some(None);}
        if bits>>33!=0||bits&1==0{return None;}
        let p=Self{read:(bits>>1)as u8,write:(bits>>9)as u8,
            compare:((bits>>17)&15)as u8,fail:((bits>>21)&15)as u8,
            depth_fail:((bits>>25)&15)as u8,pass:((bits>>29)&15)as u8};
        [p.compare,p.fail,p.depth_fail,p.pass].iter().all(|v|(1..=8).contains(v)).then_some(Some(p))
    }
    fn legacy(mode:u64)->Option<Self>{
        matches!(mode,2|3).then_some(Self{read:255,write:255,compare:if mode==2{8}else{3},fail:1,depth_fail:1,pass:if mode==2{3}else{1}})
    }
    fn passes(self,reference:u8,value:u8)->bool{
        DepthPolicy{compare:self.compare,write:false}.passes(u16::from(reference&self.read),u16::from(value&self.read))
    }
    fn apply(self,op:u8,reference:u8,old:u8)->u8{
        let value=match op{1=>old,2=>0,3=>reference,4=>old.saturating_add(1),
            5=>old.saturating_sub(1),6=>!old,7=>old.wrapping_add(1),8=>old.wrapping_sub(1),_=>old};
        (old&!self.write)|(value&self.write)
    }
}
// Bits 55..58: explicit tag, front-CCW flag, two-bit cull mode.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct RasterPolicy{front_ccw:bool,cull:u8}
impl RasterPolicy{
    // Preserve the private renderer's original two-sided behavior.
    const DEFAULT:Self=Self{front_ccw:false,cull:1};
    fn parse(selector:u64)->Option<Self>{
        let bits=selector>>55;
        if bits==0{return Some(Self::DEFAULT);}
        if bits&!15!=0||bits&1==0||bits>>2==0{return None;}
        Some(Self{front_ccw:bits&2!=0,cull:(bits>>2)as u8})
    }
    fn front(self,v:[crate::software_gpu::depth::Vertex;3])->Option<bool>{
        let dx=|i:usize|i32::from(v[i].x)-i32::from(v[0].x);
        let dy=|i:usize|i32::from(v[i].y)-i32::from(v[0].y);
        let area=dx(1)*dy(2)-dy(1)*dx(2);
        // Render-target Y grows downward: positive signed area is clockwise.
        (area!=0).then_some((area<0)==self.front_ccw)
    }
    fn culled(self,v:[crate::software_gpu::depth::Vertex;3])->bool{
        let Some(front)=self.front(v)else{return true;};
        (self.cull==2&&front)||(self.cull==3&&!front)
    }
}
// Bounded V2 descriptor: magic, selector, shared masks, front/back four-byte
// comparison/operation records and six reserved zero bytes. Copied once.
fn pipeline_v2(raw:[u8;32])->Option<(u64,[StencilPolicy;2])>{
    if &raw[..8]!=b"SVPSO002"||raw[26..]!=[0;6]{return None;}
    let selector=u64::from_le_bytes(raw[8..16].try_into().ok()?);
    if !matches!(selector&255,1|4)||StencilPolicy::parse(selector)?!=None{return None;}
    let face=|at:usize|StencilPolicy{read:raw[16],write:raw[17],compare:raw[at],fail:raw[at+1],depth_fail:raw[at+2],pass:raw[at+3]};
    let faces=[face(18),face(22)];
    if faces.iter().any(|p|[p.compare,p.fail,p.depth_fail,p.pass].iter().any(|v|!(1..=8).contains(v))){return None;}
    Some((selector,faces))
}
// One uncompressed color 2D subresource. Total bytes excludes BaseOffset and unused
// trailing padding in the last row, matching the public footprint contract.
fn copyable_layout(desc:[u8;56],base:u64)->Option<([u8;32],u32,u64,u64)>{
    let word=|at|u32::from_le_bytes(desc[at..at+4].try_into().unwrap());
    let wide=|at|u64::from_le_bytes(desc[at..at+8].try_into().unwrap());
    let (width,height)=(wide(16),word(24));
    let format=word(32);let bpp=texel_bytes(format)? as u64;
    if word(0)!=3||!matches!(wide(8),0|65536)||!(1..=u64::from(COPY_TEXTURE_LIMIT)).contains(&width)||!(1..=COPY_TEXTURE_LIMIT).contains(&height)
        ||word(28)!=0x10001||word(36)!=1||word(40)!=0||word(44)!=0||!matches!(word(48),0|1)||word(48)==1&&(format!=28||width>32||height>32)||base%512!=0{return None;}
    let row=width.checked_mul(bpp)?;
    if row.checked_mul(u64::from(height))?>BUFFER_CAPACITY as u64{return None;}
    let pitch=row.checked_add(255)?&!255;
    let total=u64::from(height-1).checked_mul(pitch)?.checked_add(row)?;
    base.checked_add(total)?;
    let mut layout=[0;32];layout[..8].copy_from_slice(&base.to_le_bytes());
    for (i,v) in [format,width as u32,height,1,pitch as u32].into_iter().enumerate(){layout[8+4*i..12+4*i].copy_from_slice(&v.to_le_bytes());}
    Some((layout,height,row,total))
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct CopyLocation{resource:Resource,offset:usize,pitch:usize,width:u8,height:u8,format:u32,buffer:bool}
impl CopyLocation{
    fn texture(resource:Resource)->Self{Self{resource,offset:0,pitch:128,width:32,height:32,format:28,buffer:false}}
}
#[derive(Clone,Copy)]
enum Work{None,#[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]Dxil{target:Resource,pipeline:u64,positions:[[u32;4];3]},#[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]DxilBuffer{target:Resource,pipeline:u64,view:View,cbv:Option<View>,srv:Option<dxil_guest_commands::SrvCapture>,sampler:Option<dxil_guest_commands::SamplerCapture>,viewport:Region,scissor:Region},#[cfg(any(feature="win32-d3d12-object-self-test",shader_draw_host))]Programmed{target:Resource,pipeline:u64,positions:[[u32;4];3],vertex_uniform:[u32;4],pixel_uniform:[u32;4]},BufferTextureCopy{dst:CopyLocation,src:CopyLocation,region:Region,x:u8,y:u8},TextureCopy{dst:Resource,src:Resource,region:Region,x:u8,y:u8},ClearDepth{generation:u64,value:u16},ClearStencil{generation:u64,value:u8},ClearBoth{generation:u64,depth:u16,stencil:u8},Clear{target:Resource,color:u32},Draw{binding:RootState,pipeline:u64,target:Resource,indices:Option<View>,vertices:Option<View>,viewport:Region,scissor:Region,depth:Option<u64>,stencil_ref:u8,blend:Blend},CheckBindings(RootState),Barrier{resource:Resource,before:u32,after:u32},MipBarrier{resource:Resource,index:u8,before:u32,after:u32},Copy{dst:Resource,src:Resource,dst_offset:usize,src_offset:usize,len:usize}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct View{resource:Resource,offset:usize,len:usize}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Binding{Empty,Cbv(View),Constant(u32)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct RootState{generation:u64,bindings:[Binding;4]}
impl RootState{const EMPTY:Self=Self{generation:0,bindings:[Binding::Empty;4]};}
#[derive(Clone,Copy)]
struct RootLayout{count:usize,kinds:[u8;4]}
impl RootLayout{
    fn parse(raw:[u8;16])->Option<Self>{
        if &raw[..8]!=b"SVROOT01"||!(1..=4).contains(&raw[8])||raw[13..]!=[0;3]{return None;}
        let count=raw[8]as usize;
        let kinds:[u8;4]=raw[9..13].try_into().ok()?;
        if kinds[..count].iter().any(|&k|!matches!(k,1|2))||kinds[count..].iter().any(|&k|k!=0){return None;}
        Some(Self{count,kinds})
    }
}
// CPU mappings are owned by the task's page manager, never kernel pointers.
pub trait ResourceMemory:UserMemory{
    // Keep the generic user-buffer ABI's 4 KiB cap; validate all chunks
    // before touching either page. Graphics mappings are page-aligned.
    fn validate_mapping(&self,address:u64,len:usize,write:bool)->bool{
        len>0&&len<=BUFFER_CAPACITY&&(0..len).step_by(COPY_CHUNK).all(|offset|
            address.checked_add(offset as u64).is_some_and(|a|self.validate(a,(len-offset).min(COPY_CHUNK),write)))
    }
    fn read_mapping(&self,address:u64,out:&mut[u8])->bool{
        if !self.validate_mapping(address,out.len(),false){return false;}
        out.chunks_mut(COPY_CHUNK).enumerate().all(|(i,chunk)|self.copy_in(address+(i*COPY_CHUNK)as u64,chunk))
    }
    fn write_mapping(&mut self,address:u64,bytes:&[u8])->bool{
        if !self.validate_mapping(address,bytes.len(),true){return false;}
        bytes.chunks(COPY_CHUNK).enumerate().all(|(i,chunk)|self.copy_out(address+(i*COPY_CHUNK)as u64,chunk))
    }
    fn map_resource(&mut self,_slot:usize,_initial:&[u8])->Option<u64>{None}
    fn unmap_resource(&mut self,_address:u64)->bool{false}
}
pub struct Objects{#[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]srv_heap:dxil_guest_commands::SrvHeap,#[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]sampler_heap:dxil_guest_commands::SamplerHeap,#[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]static_sampler:Option<crate::shader_container::StaticSamplerPolicy>,#[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]dxil_vertex_view:Option<View>,#[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]dxil_pipeline:Option<crate::software_gpu::dxil_draw::Pipeline>,#[cfg(any(feature="win32-d3d12-object-self-test",shader_draw_host))]guest_pipeline:Option<GuestPipeline>,device:u64,fence:u64,refs:[u32;OBJECT_SLOTS],value:u64,epoch:u64,list_epoch:u64,open:bool,poisoned:bool,removed:bool,submitted:u64,buffers:[Buffer;RESOURCE_SLOTS],mip_levels:[u8;RESOURCE_SLOTS],mip_states:[[u32;8];RESOURCE_SLOTS],storage:BackingStore,scratch:BackingStore,depth:[u16;1024],depth_generation:u64,depth_state:u32,depth_initialized:bool,stencil:[u8;1024],stencil_enabled:bool,stencil_initialized:bool,stencil_ref:u8,dsv_generation:u64,dsv_count:u32,dsvs:[Option<u64>;8],depth_bound:Option<u64>,descriptors:u32,heap_kind:u32,heap_generation:u64,views:[Option<View>;8],rtvs:[Option<Resource>;8],root:Option<RootLayout>,root_generation:u64,binding:RootState,pipeline_generation:u64,pipeline_root:u64,pipeline_mode:u64,depth_policy:DepthPolicy,pipeline_stencil:Option<StencilPolicy>,pipeline_back:Option<StencilPolicy>,raster_policy:RasterPolicy,blend_mask:u8,blend:Blend,pipeline_bound:u64,topology:u32,target:Option<Resource>,index_view:Option<View>,vertex_view:Option<View>,viewport:Region,scissor:Region,work:[Work;COMMANDS],count:usize}
/// Native qualification uses real object backing and generation validation,
/// but does not create a public pipeline or expose a new guest API.
#[cfg(any(feature="win32-d3d12-object-self-test",shader_draw_host))]
pub fn programmed_target_qualification()->bool{
    use crate::shader_stage::{Stage,StageProgram,FIXTURE};
    let Ok(v)=StageProgram::compile(FIXTURE,Stage::Vertex)else{return false;};
    let Ok(p)=StageProgram::compile(FIXTURE,Stage::Pixel)else{return false;};
    let Ok(fail)=StageProgram::compile(crate::software_gpu::shader_draw::OVERFLOW,Stage::Pixel)else{return false;};
    let mut d=Objects::new(48,56);
    d.refs[0]=2;d.refs[5]=1;
    d.buffers[0]=Buffer{size:4096,generation:1,texture:true,state:RENDER_TARGET,..Buffer::EMPTY};
    let Some(span)=d.storage.plan(0,4096)else{return false;};d.storage.install(0,span);
    let background=0x40201008u32;
    for raw in d.storage[0][..4096].chunks_exact_mut(4){raw.copy_from_slice(&background.to_le_bytes());}
    let target=Resource{slot:0,generation:1};
    let positions=[[-0.875,0.875,0.0,1.0],[0.375,0.875,0.0,1.0],[-0.875,-0.375,0.0,1.0]];
    let shift=[0.125,-0.125,0.0,0.0];let uniform=[0.25,0.125,0.5,0.25];
    let unchanged=|d:&Objects|d.submitted==0&&d.storage[0][..4096].chunks_exact(4).all(|raw|raw==background.to_le_bytes());
    if d.programmed_target(Resource{slot:0,generation:2},&v,&p,positions,shift,uniform)||!unchanged(&d){return false;}
    if d.programmed_target(target,&v,&fail,positions,shift,[f32::MAX,0.0,0.0,0.0])||!unchanged(&d){return false;}
    d.buffers[0].state=COPY_SOURCE;
    if d.programmed_target(target,&v,&p,positions,shift,uniform)||!unchanged(&d){return false;}
    d.buffers[0].state=RENDER_TARGET;
    if !d.programmed_target(target,&v,&p,positions,shift,uniform)||d.submitted!=1{return false;}
    for y in 0..32{for x in 0..32{
        let expected=if x>=4&&y>=4&&x+y<=27{
            let r=((x+8)*255+16)/32;let g=((y+4)*255+16)/32;
            r.min(255)as u32|((g.min(255)as u32)<<8)|(128<<16)|(64<<24)
        }else{background};
        let i=4*(y*32+x);if d.storage[0][i..i+4]!=expected.to_le_bytes(){return false;}
    }}
    d.storage.release(0);d.refs[5]=0;d.buffers[0].size=0;
    !d.programmed_target(target,&v,&p,positions,shift,uniform)&&d.submitted==1&&d.storage.get(0).is_empty()
}
#[cfg(all(test,shader_draw_host))]
#[test]
fn private_programmed_target_qualification(){assert!(programmed_target_qualification());}
impl Objects{
    pub fn new(device:u64,fence:u64)->Self{let mut storage=BackingStore::new();
        // Older hosted fixtures directly construct metadata and intentionally
        // inspect guard bytes. Give those fixture-only slots full leases.
        #[cfg(test)]
        for slot in 0..RESOURCE_SLOTS{let span=storage.plan(slot,BUFFER_CAPACITY).unwrap();storage.install(slot,span);}
        Self{#[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]srv_heap:dxil_guest_commands::SrvHeap::EMPTY,#[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]sampler_heap:dxil_guest_commands::SamplerHeap::EMPTY,#[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]static_sampler:None,#[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]dxil_vertex_view:None,#[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]dxil_pipeline:None,#[cfg(any(feature="win32-d3d12-object-self-test",shader_draw_host))]guest_pipeline:None,device,fence,refs:[0;OBJECT_SLOTS],value:0,epoch:1,list_epoch:0,open:false,poisoned:false,removed:false,submitted:0,buffers:[Buffer::EMPTY;RESOURCE_SLOTS],mip_levels:[1;RESOURCE_SLOTS],mip_states:[[COMMON;8];RESOURCE_SLOTS],storage,scratch:BackingStore::new(),depth:[0;1024],depth_generation:0,depth_state:COMMON,depth_initialized:false,stencil:[0;1024],stencil_enabled:false,stencil_initialized:false,stencil_ref:0,dsv_generation:0,dsv_count:0,dsvs:[None;8],depth_bound:None,descriptors:0,heap_kind:0,heap_generation:0,views:[None;8],rtvs:[None;8],root:None,root_generation:0,binding:RootState::EMPTY,pipeline_generation:0,pipeline_root:0,pipeline_mode:1,depth_policy:DepthPolicy::DEFAULT,pipeline_stencil:None,pipeline_back:None,raster_policy:RasterPolicy::DEFAULT,blend_mask:15,blend:Blend::ONE,pipeline_bound:0,topology:0,target:None,index_view:None,vertex_view:None,viewport:Region::FULL,scissor:Region::FULL,work:[Work::None;COMMANDS],count:0}}
    /// Trusted test scheduler captures only the first successful, single-draw
    /// submission. It never takes a guest-provided address or exposes backing.
    #[cfg(feature="virtio-d3d12-present-self-test")]
    pub fn capture_draw(&self,sequence:u64,out:&mut [u32;1024])->bool{
        if sequence==0||self.removed||self.submitted!=sequence||self.count!=1||self.open{return false;}
        let Work::Draw{target,..}=self.work[0]else{return false;};
        if !self.current(target)||self.buffers[target.slot].size!=4096{return false;}
        let bytes=&self.storage[target.slot];
        for (pixel,raw) in out.iter_mut().zip(bytes.chunks_exact(4)){
            *pixel=u32::from_le_bytes(raw.try_into().unwrap());
        }
        true
    }
    /// Capture only the committed first programmed submission from the
    /// original PE probe. No guest address or uncommitted backing escapes.
    #[cfg(feature="virtio-d3d12-present-self-test")]
    pub fn capture_programmed_draw(&self,out:&mut [u32;1024])->bool{
        if self.removed||self.open||self.poisoned||self.submitted!=1||self.count!=2{return false;}
        let (Work::Barrier{resource,before:COMMON,after:RENDER_TARGET},Work::Programmed{target,pipeline,..})=(self.work[0],self.work[1])else{return false;};
        if resource!=target||!self.guest_draw_valid(target,pipeline)||self.buffers[target.slot].state!=RENDER_TARGET{return false;}
        let bytes=self.storage.get(target.slot);
        if bytes.len()<4096{return false;}
        for (pixel,raw) in out.iter_mut().zip(bytes[..4096].chunks_exact(4)){
            *pixel=u32::from_le_bytes(raw.try_into().unwrap());
        }
        true
    }
    /// Supervisor-only programmed draw bridge. No guest syscall or public
    /// pipeline descriptor can reach it. Validate the captured resource
    /// generation before accessing its backing; publish only after success.
    #[cfg(any(feature="win32-d3d12-object-self-test",shader_draw_host))]
    fn programmed_target(&mut self,target:Resource,vertex:&crate::shader_stage::StageProgram,
        pixel:&crate::shader_stage::StageProgram,positions:[[f32;4];3],
        vertex_uniform:[f32;4],pixel_uniform:[f32;4])->bool{
        if self.removed||self.open||self.count!=0||!self.current(target){return false;}
        let b=self.buffers[target.slot];
        if !b.texture||!b.rt_allowed||b.width!=32||b.height!=32||b.format!=28||
            b.size!=4096||b.heap!=1||b.state!=RENDER_TARGET||b.mapped!=0||b.maps!=0{return false;}
        let bytes=self.storage.get(target.slot);
        if bytes.len()<4096{return false;}
        let Some(next)=self.submitted.checked_add(1)else{return false;};
        let mut pixels=[0u32;1024];
        for (p,raw) in pixels.iter_mut().zip(bytes[..4096].chunks_exact(4)){*p=u32::from_le_bytes(raw.try_into().unwrap());}
        if crate::software_gpu::shader_draw::raster_programmed(&mut pixels,vertex,pixel,positions,vertex_uniform,pixel_uniform,true).is_err(){return false;}
        for (raw,p) in self.storage.get_mut(target.slot)[..4096].chunks_exact_mut(4).zip(pixels){raw.copy_from_slice(&p.to_le_bytes());}
        self.submitted=next;true
    }
    pub fn clear(&mut self,mem:&mut impl ResourceMemory)->bool{
        if !self.release_maps(mem){return false;}*self=Self::new(self.device,self.fence);true
    }
    pub fn empty(&self)->bool{self.refs==[0;OBJECT_SLOTS]&&self.scratch.empty()&&(cfg!(test)||self.storage.empty())}
    fn iid(mem:&impl UserMemory,p:u64)->Option<[u8;16]>{let mut b=[0;16];(p!=0&&mem.copy_in(p,&mut b)).then_some(b)}
    fn output(mem:&mut impl UserMemory,p:u64,v:u64)->bool{p!=0&&mem.copy_out(p,&v.to_le_bytes())}
    fn address(&self,i:usize)->u64{if i==0{self.device}else{self.fence+8*(i as u64-1)}}
    fn live(&self,a:u64)->Option<usize>{(0..OBJECT_SLOTS).find(|&i|self.refs[i]>0&&self.address(i)==a)}
    fn accepts(i:usize,id:[u8;16])->bool{id==UNKNOWN||id==OBJECT||match i{0=>id==DEVICE,1=>id==FENCE||id==CHILD||id==PAGEABLE,2=>id==QUEUE||id==CHILD||id==PAGEABLE,3=>id==ALLOC||id==CHILD||id==PAGEABLE,4=>id==LIST||id==BASE_LIST||id==CHILD,5|7|12=>id==RESOURCE||id==CHILD||id==PAGEABLE,6|13|14=>id==HEAP||id==CHILD||id==PAGEABLE,8=>id==ROOT||id==CHILD,9=>id==PSO||id==CHILD||id==PAGEABLE,10=>id==RESOURCE||id==CHILD||id==PAGEABLE,11=>id==HEAP||id==CHILD||id==PAGEABLE,_=>false}}
    fn add(&mut self,mem:&mut impl UserMemory,i:usize,out:u64)->u64{
        let addr=self.address(i);
        if !mem.validate(addr,8,false)||mem.validate(addr,8,true){return INVALID;}
        let Some(n)=self.refs[i].checked_add(1)else{return FAIL;};
        if !Self::output(mem,out,addr){return POINTER;}
        self.refs[i]=n;OK
    }
    fn create_child(&mut self,mem:&mut impl UserMemory,i:usize,id:u64,out:u64)->u64{
        let Some(id)=Self::iid(mem,id)else{return POINTER;};
        if !Self::output(mem,out,0){return POINTER;}
        if !Self::accepts(i,id){return NO_INTERFACE;}
        if self.refs[i]!=0||self.refs[0]==u32::MAX{return FAIL;}
        let status=self.add(mem,i,out);if status==OK{self.refs[0]+=1;}status
    }
    fn slot(i:usize)->Option<usize>{RESOURCE_OBJECTS.iter().position(|&object|object==i)}
    fn resource(&self,address:u64)->Option<Resource>{
        let slot=Self::slot(self.live(address)?)?;
        Some(Resource{slot,generation:self.buffers[slot].generation})
    }
    fn current(&self,r:Resource)->bool{
        RESOURCE_OBJECTS.get(r.slot).is_some_and(|&i|self.refs[i]!=0&&self.buffers[r.slot].generation==r.generation)
    }
    // These are task-local synthetic tokens, not CPU pointers or GPU mappings.
    fn va(&self,slot:usize)->u64{
        VA_BASE+self.buffers[slot].generation*0x20000+slot as u64*0x8000
    }
    fn resolve_va(&self,address:u64,len:usize)->Option<View>{
        if address%256!=0||len==0||len%256!=0{return None;}
        self.resolve_range(address,len)
    }
    fn resolve_range(&self,address:u64,len:usize)->Option<View>{
        if len==0{return None;}
        for slot in 0..RESOURCE_SLOTS{
            let r=Resource{slot,generation:self.buffers[slot].generation};
            if !self.current(r)||self.buffers[slot].texture{continue;}
            if let Some(offset)=address.checked_sub(self.va(slot)){
                if offset.checked_add(len as u64).is_some_and(|end|end<=self.buffers[slot].size as u64){
                    return Some(View{resource:r,offset:offset as usize,len});
                }
            }
        }
        None
    }
    fn heap_base(&self)->u64{CPU_BASE+self.heap_generation*256}
    fn descriptor_slot(&self,address:u64)->Option<usize>{
        if self.refs[6]==0{return None;}
        let offset=address.checked_sub(self.heap_base())?;
        if offset%32!=0||offset/32>=u64::from(self.descriptors){return None;}
        Some((offset/32) as usize)
    }
    fn rtv(&self,h:u64)->Option<Resource>{
        if self.heap_kind!=2{return None;}
        let r=self.rtvs[self.descriptor_slot(h)?]?;
        (self.current(r)&&self.buffers[r.slot].texture&&self.buffers[r.slot].rt_allowed).then_some(r)
    }
    fn depth_live(&self,g:u64)->bool{self.refs[10]!=0&&self.depth_generation==g}
    fn dsv_base(&self)->u64{DSV_BASE+self.dsv_generation*256}
    fn dsv_slot(&self,h:u64)->Option<usize>{
        if self.refs[11]==0{return None;}
        let offset=h.checked_sub(self.dsv_base())?;
        if offset%32!=0||offset/32>=u64::from(self.dsv_count){return None;}
        Some((offset/32)as usize)
    }
    fn dsv(&self,h:u64)->Option<u64>{let g=self.dsvs[self.dsv_slot(h)?]?;self.depth_live(g).then_some(g)}
    fn reset_work(&mut self){#[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]{self.dxil_vertex_view=None;self.srv_heap.clear_binding();self.sampler_heap.clear_binding();}self.work=[Work::None;COMMANDS];self.count=0;self.binding=RootState::EMPTY;self.pipeline_bound=0;self.topology=0;self.target=None;self.index_view=None;self.vertex_view=None;self.viewport=Region::FULL;self.scissor=Region::FULL;self.depth_bound=None;self.stencil_ref=0;self.blend=Blend::ONE;}
    fn record(&mut self,w:Work)->u64{
        if self.removed||!self.open||self.poisoned||self.count==COMMANDS{self.poisoned=true;return FAIL;}
        self.work[self.count]=w;self.count+=1;OK
    }
    fn valid_state(s:u32)->bool{matches!(s,COMMON|COPY_DEST|COPY_SOURCE|RENDER_TARGET|DEPTH_WRITE|GENERIC_READ|PIXEL_SHADER_RESOURCE)}
    fn binding_valid(&self,state:RootState)->bool{
        let Some(layout)=self.root else{return false;};
        self.refs[8]!=0&&state.generation==self.root_generation&&(0..layout.count).all(|i|match (layout.kinds[i],state.bindings[i]){
            (1,Binding::Cbv(v))=>self.current(v.resource),(2,Binding::Constant(_))=>true,_=>false
        })
    }
    fn draw_valid(&self,binding:RootState,pipeline:u64,target:Resource)->bool{
        #[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
        if self.dxil_pipeline.is_some()||self.dxil_vertex_view.is_some(){return false;}
        #[cfg(any(feature="win32-d3d12-object-self-test",shader_draw_host))]
        if self.guest_pipeline.is_some(){return false;}
        if self.refs[9]==0||pipeline==0||pipeline!=self.pipeline_generation||self.pipeline_root!=binding.generation
            ||!self.binding_valid(binding)||!self.current(target)||self.buffers[target.slot].size!=4096
            ||self.buffers[target.slot].texture&&!self.buffers[target.slot].rt_allowed{return false;}
        match (binding.bindings[0],binding.bindings[1]){
            (Binding::Cbv(v),Binding::Constant(rgb))=>v.resource.slot!=target.slot&&rgb<=0xffffff,
            _=>false
        }
    }
    fn texture_location(&self,r:Resource)->Option<CopyLocation>{self.texture_mip_location(r,0)}
    fn texture_mip_location(&self,r:Resource,index:u32)->Option<CopyLocation>{
        if !self.current(r){return None;}
        let b=&self.buffers[r.slot];if !b.texture{return None;}
        let (offset,width,height,total)=mip_layout(b.width,b.height,b.format,self.mip_levels[r.slot],index)?;
        if total!=b.size{return None;}
        Some(CopyLocation{resource:r,offset,pitch:usize::from(width)*texel_bytes(b.format)?,width,height,format:b.format,buffer:false})
    }
    fn copy_location(&self,mem:&impl UserMemory,address:u64)->Option<CopyLocation>{
        let mut raw=[0;48];if !mem.copy_in(address,&mut raw){return None;}
        let word=|at|u32::from_le_bytes(raw[at..at+4].try_into().unwrap());
        let r=self.resource(u64::from_le_bytes(raw[..8].try_into().ok()?))?;
        let location=match word(8){
            0=>self.texture_mip_location(r,word(16))?,
            1 if texel_bytes(word(24)).is_some()&&word(36)==1&&word(28)>0&&word(28)<=COPY_TEXTURE_LIMIT&&word(32)>0&&word(32)<=COPY_TEXTURE_LIMIT=>{
                CopyLocation{resource:r,offset:usize::try_from(u64::from_le_bytes(raw[16..24].try_into().ok()?)).ok()?,
                    pitch:word(40)as usize,width:word(28)as u8,height:word(32)as u8,format:word(24),buffer:true}
            }
            _=>return None,
        };
        self.copy_location_valid(location).then_some(location)
    }
    fn copy_location_valid(&self,p:CopyLocation)->bool{
        if !self.current(p.resource){return false;}
        let resource=&self.buffers[p.resource.slot];
        let Some(bpp)=texel_bytes(p.format)else{return false;};
        if p.buffer{
            !resource.texture&&p.width>0&&u32::from(p.width)<=COPY_TEXTURE_LIMIT&&p.height>0&&u32::from(p.height)<=COPY_TEXTURE_LIMIT
                &&p.offset%512==0&&p.pitch>0&&p.pitch%256==0&&p.pitch>=usize::from(p.width)*bpp
                &&p.pitch.checked_mul(usize::from(p.height-1)).and_then(|n|n.checked_add(usize::from(p.width)*bpp)).and_then(|n|p.offset.checked_add(n)).is_some_and(|end|end<=resource.size)
        }else{resource.texture&&(0..u32::from(self.mip_levels[p.resource.slot])).any(|i|self.texture_mip_location(p.resource,i)==Some(p))}
    }
    fn copy_mip_index(&self,p:CopyLocation)->Option<usize>{
        if p.buffer{return Some(0);}
        (0..usize::from(self.mip_levels[p.resource.slot])).find(|&i|self.texture_mip_location(p.resource,i as u32)==Some(p))
    }
    fn buffer_texture_copy_valid(&self,dst:CopyLocation,src:CopyLocation,r:Region,x:u8,y:u8)->bool{
        self.copy_location_valid(dst)&&self.copy_location_valid(src)&&dst.resource.slot!=src.resource.slot
            &&(!dst.buffer||!src.buffer)&&dst.format==src.format
            &&Region::checked_copy(r.left.into(),r.top.into(),r.right.into(),r.bottom.into())==Some(r)
            &&r.right<=src.width&&r.bottom<=src.height
            &&u32::from(x)+u32::from(r.right-r.left)<=u32::from(dst.width)
            &&u32::from(y)+u32::from(r.bottom-r.top)<=u32::from(dst.height)
    }
    fn texture_copy_valid(&self,dst:Resource,src:Resource,region:Region,x:u8,y:u8)->bool{
        let (Some(dst_p),Some(src_p))=(self.texture_location(dst),self.texture_location(src))else{return false;};
        dst.slot!=src.slot&&self.mip_levels[dst.slot]==1&&self.mip_levels[src.slot]==1&&dst_p.format==src_p.format
            &&Region::checked_copy(region.left.into(),region.top.into(),region.right.into(),region.bottom.into())==Some(region)
            &&region.right<=src_p.width&&region.bottom<=src_p.height
            &&u32::from(x)+u32::from(region.right-region.left)<=u32::from(dst_p.width)
            &&u32::from(y)+u32::from(region.bottom-region.top)<=u32::from(dst_p.height)
    }
    fn recordable(&self)->bool{!self.removed&&self.open&&!self.poisoned}
    fn bind_error(&mut self)->u64{self.poisoned=true;INVALID}
    fn stencil_policy(&self)->Option<StencilPolicy>{self.pipeline_stencil.or_else(||StencilPolicy::legacy(self.pipeline_mode))}
    fn execute_work(&mut self)->bool{
        if self.buffers.iter().enumerate().any(|(slot,b)|b.size>self.storage[slot].len()){return false;}
        // Buffer states decay to COMMON at each synchronous submission boundary.
        // Preflight the complete list, including live generations, before writing bytes.
        let mut states=core::array::from_fn::<u32,RESOURCE_SLOTS,_>(|i|if self.buffers[i].texture||self.buffers[i].heap!=1{self.buffers[i].state}else{COMMON});
        let mut mip_states=self.mip_states;
        let stencil_policy=self.stencil_policy();
        let mut depth_state=self.depth_state;let mut initialized=self.depth_initialized;let mut stencil_initialized=self.stencil_initialized;
        for &w in &self.work[..self.count]{match w{
            Work::None=>return false,
            #[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
            Work::Dxil{target,pipeline,..}=>{if !self.dxil_draw_valid(target,pipeline)||states[target.slot]!=RENDER_TARGET{return false;}}
            #[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
            Work::DxilBuffer{target,pipeline,view,cbv,srv,sampler,..}=>{
                if !self.dxil_draw_valid(target,pipeline)||states[target.slot]!=RENDER_TARGET||
                    !self.dxil_view_valid(view,target)||states[view.resource.slot]!=GENERIC_READ||
                    !self.dxil_cbv_valid(cbv,target)||cbv.is_some_and(|v|states[v.resource.slot]!=GENERIC_READ)||
                    !self.dxil_sampler_valid(sampler)||!self.dxil_srv_valid(srv,target)||srv.is_some_and(|v|{let slot=v.resource().slot;if self.mip_levels[slot]>1{mip_states[slot][..usize::from(self.mip_levels[slot])].iter().any(|&s|s!=PIXEL_SHADER_RESOURCE)}else{states[slot]!=PIXEL_SHADER_RESOURCE}}){return false;}
            }
            #[cfg(any(feature="win32-d3d12-object-self-test",shader_draw_host))]
            Work::Programmed{target,pipeline,..}=>{if !self.guest_draw_valid(target,pipeline)||states[target.slot]!=RENDER_TARGET{return false;}}
            Work::BufferTextureCopy{dst,src,region,x,y}=>{
                if !self.buffer_texture_copy_valid(dst,src,region,x,y){return false;}
                let (Some(si),Some(di))=(self.copy_mip_index(src),self.copy_mip_index(dst))else{return false;};
                let ss=src.resource.slot;let ds=dst.resource.slot;
                let source=if self.mip_levels[ss]>1{mip_states[ss][si]}else{states[ss]};
                let target=if self.mip_levels[ds]>1{mip_states[ds][di]}else{states[ds]};
                if !(source==COPY_SOURCE||(src.buffer&&matches!(source,COMMON|GENERIC_READ)))||!(target==COPY_DEST||(dst.buffer&&target==COMMON)){return false;}
                if source==COMMON{states[ss]=COPY_SOURCE;}
                if self.mip_levels[ds]>1{mip_states[ds][di]=COPY_DEST;}else{states[ds]=COPY_DEST;}
            }
            Work::TextureCopy{dst,src,region,x,y}=>{
                if !self.texture_copy_valid(dst,src,region,x,y)||states[dst.slot]!=COPY_DEST||states[src.slot]!=COPY_SOURCE{return false;}
            }
            Work::ClearStencil{generation,..}|Work::ClearBoth{generation,..}=>{if !self.depth_live(generation)||depth_state!=DEPTH_WRITE||!self.stencil_enabled{return false;}stencil_initialized=true;if matches!(w,Work::ClearBoth{..}){initialized=true;}}
            Work::ClearDepth{generation,..}=>{if !self.depth_live(generation)||depth_state!=DEPTH_WRITE{return false;}initialized=true;}
            Work::Clear{target,..}=>{if !self.current(target)||!self.buffers[target.slot].texture||!self.buffers[target.slot].rt_allowed||states[target.slot]!=RENDER_TARGET{return false;}}
            Work::Draw{binding,pipeline,target,indices,vertices,depth,..}=>{
                if !self.draw_valid(binding,pipeline,target)||states[target.slot]!=if self.buffers[target.slot].texture{RENDER_TARGET}else{COMMON}{return false;}
                let Binding::Cbv(v)=binding.bindings[0]else{return false;};
                if states[v.resource.slot]==COPY_DEST{return false;}
                if let Some(index)=indices{
                    if !self.current(index.resource)||index.resource.slot==target.slot||states[index.resource.slot]==COPY_DEST
                        ||!matches!(index.len,6|12){return false;}
                }
                if let Some(v)=vertices{if !self.current(v.resource)||v.resource.slot==target.slot||states[v.resource.slot]==COPY_DEST{return false;}}
                if let Some(g)=depth{if !self.depth_live(g)||depth_state!=DEPTH_WRITE||(self.depth_policy.compare!=0&&!initialized)||!self.buffers[target.slot].texture{return false;}}
                if stencil_policy.is_some()&&(depth.is_none()||!self.stencil_enabled||!stencil_initialized){return false;}
                if self.pipeline_mode==4&&!self.buffers[target.slot].texture{return false;}
                if !self.buffers[target.slot].texture{states[target.slot]=COPY_DEST;}
            }
            Work::CheckBindings(state)=>{
                if !self.binding_valid(state){return false;}
                for b in state.bindings{if let Binding::Cbv(v)=b{if states[v.resource.slot]==COPY_DEST{return false;}}}
            }
            Work::MipBarrier{resource:r,index,before,after}=>{
                if !self.current(r)||!self.buffers[r.slot].texture||self.mip_levels[r.slot]<=1||index>=self.mip_levels[r.slot]||!matches!(before,COMMON|COPY_SOURCE|COPY_DEST|PIXEL_SHADER_RESOURCE)||!matches!(after,COMMON|COPY_SOURCE|COPY_DEST|PIXEL_SHADER_RESOURCE)||before==after||mip_states[r.slot][index as usize]!=before{return false;}
                mip_states[r.slot][index as usize]=after;
            }
            Work::Barrier{resource:r,before,after}=>{
                if r.slot==DEPTH_SLOT{if !self.depth_live(r.generation)||depth_state!=before||!matches!(after,COMMON|DEPTH_WRITE){return false;}depth_state=after;continue;}
                if !self.current(r){return false;}
                if self.mip_levels[r.slot]>1{
                    let levels=usize::from(self.mip_levels[r.slot]);
                    if !matches!(before,COMMON|COPY_SOURCE|COPY_DEST|PIXEL_SHADER_RESOURCE)||!matches!(after,COMMON|COPY_SOURCE|COPY_DEST|PIXEL_SHADER_RESOURCE)||mip_states[r.slot][..levels].iter().any(|&s|s!=before){return false;}
                    mip_states[r.slot][..levels].fill(after);states[r.slot]=after;continue;
                }
                if before==DEPTH_WRITE||after==DEPTH_WRITE||states[r.slot]!=before||((!self.buffers[r.slot].texture||!self.buffers[r.slot].rt_allowed)&&(before==RENDER_TARGET||after==RENDER_TARGET)){return false;}
                if self.buffers[r.slot].heap!=1&&before!=after{return false;}
                if self.buffers[r.slot].texture&&(before==GENERIC_READ||after==GENERIC_READ){return false;}
                if (before==PIXEL_SHADER_RESOURCE||after==PIXEL_SHADER_RESOURCE)&&(!self.buffers[r.slot].texture||texel_bytes(self.buffers[r.slot].format).is_none()){return false;}
                states[r.slot]=after;
            }
            Work::Copy{dst,src,dst_offset,src_offset,len}=>{
                if !self.current(dst)||!self.current(src)||dst.slot==src.slot||len==0||self.buffers[dst.slot].texture||self.buffers[src.slot].texture
                    ||dst_offset.checked_add(len).is_none_or(|n|n>self.buffers[dst.slot].size)
                    ||src_offset.checked_add(len).is_none_or(|n|n>self.buffers[src.slot].size)
                    ||!matches!(states[dst.slot],COMMON|COPY_DEST)||!matches!(states[src.slot],COMMON|COPY_SOURCE|GENERIC_READ){return false;}
                states[dst.slot]=COPY_DEST;if states[src.slot]==COMMON{states[src.slot]=COPY_SOURCE;}
            }
        }}
        // Stage all writes so malformed vertex data discovered after a copy
        // cannot partially commit the submission.
        self.scratch.snapshot(&self.storage);
        let mut staged_depth=self.depth;let mut staged_stencil=self.stencil;
        let result=(||{
        let staged=&mut self.scratch;
        #[cfg(any(feature="win32-d3d12-object-self-test",shader_draw_host))]
        let mut compiled=None;
        for &w in &self.work[..self.count]{
            #[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
            if let Work::DxilBuffer{target,view,cbv,srv,sampler,viewport,scissor,..}=w{
                let Some(p)=self.dxil_pipeline.as_ref()else{return false;};
                let constants=if let Some(v)=cbv{
                    let Some(raw)=staged[v.resource.slot].get(v.offset..v.offset+16)else{return false;};
                    Some(core::array::from_fn(|i|f32::from_bits(u32::from_le_bytes(raw[4*i..4*i+4].try_into().unwrap()))))
                }else{None};
                let Some(raw)=staged[view.resource.slot].get(view.offset..view.offset+view.len)else{return false;};
                let positions=core::array::from_fn(|i|core::array::from_fn(|j|f32::from_bits(u32::from_le_bytes(raw[16*i+4*j..16*i+4*j+4].try_into().unwrap()))));
                let mut pixels=[0u32;1024];
                for (p,raw) in pixels.iter_mut().zip(staged[target.slot][..4096].chunks_exact(4)){*p=u32::from_le_bytes(raw.try_into().unwrap());}
                let chain=if let Some(s)=srv{let slot=s.resource().slot;let b=self.buffers[slot];
                    let Some(format)=crate::shader_module_values::TextureFormat::dxgi(b.format)else{return false;};
                    let Ok(t)=crate::shader_module_values::TextureMipChain::new(b.width.into(),b.height.into(),self.mip_levels[slot].into(),format,&staged[slot][..b.size])else{return false;};Some(t)
                }else{None};
                let Ok(resolved)=p.resolve_sampler(sampler.map(|s|s.sampler()))else{return false;};
                let state=dxil_guest_commands::draw_state(viewport,scissor);
                let result=if resolved.needs_mips(){
                    let Some(chain)=chain else{return false;};
                    crate::software_gpu::dxil_draw::raster_rgba_mipped(&mut pixels,&resolved,positions,state,chain)
                }else{
                    let texture=if let Some(chain)=chain{let Ok(level)=chain.level(0)else{return false;};Some(level)}else{None};
                    crate::software_gpu::dxil_draw::raster_rgba_resources(&mut pixels,&resolved,positions,state,constants,texture)
                };
                if result.is_err(){return false;}
                for (raw,p) in staged[target.slot][..4096].chunks_exact_mut(4).zip(pixels){raw.copy_from_slice(&p.to_le_bytes());}
            }
            #[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
            if let Work::Dxil{target,positions,..}=w{
                let Some(p)=self.dxil_pipeline.as_ref()else{return false;};
                let mut pixels=[0u32;1024];
                for (p,raw) in pixels.iter_mut().zip(staged[target.slot][..4096].chunks_exact(4)){*p=u32::from_le_bytes(raw.try_into().unwrap());}
                if crate::software_gpu::dxil_draw::raster_rgba(&mut pixels,p,positions.map(|r|r.map(f32::from_bits))).is_err(){return false;}
                for (raw,p) in staged[target.slot][..4096].chunks_exact_mut(4).zip(pixels){raw.copy_from_slice(&p.to_le_bytes());}
            }
            #[cfg(any(feature="win32-d3d12-object-self-test",shader_draw_host))]
            if let Work::Programmed{target,positions,vertex_uniform,pixel_uniform,..}=w{
                use crate::shader_stage::{Stage,StageProgram};
                if compiled.is_none(){let Some(p)=self.guest_pipeline.as_ref()else{return false;};
                    let Ok(v)=StageProgram::compile(&p.vertex[..p.vertex_len],Stage::Vertex)else{return false;};
                    let Ok(p)=StageProgram::compile(&p.pixel[..p.pixel_len],Stage::Pixel)else{return false;};compiled=Some((v,p));}
                let (v,p)=compiled.as_ref().unwrap();let mut pixels=[0u32;1024];
                for (p,raw) in pixels.iter_mut().zip(staged[target.slot][..4096].chunks_exact(4)){*p=u32::from_le_bytes(raw.try_into().unwrap());}
                if crate::software_gpu::shader_draw::raster_programmed(&mut pixels,v,p,positions.map(|r|r.map(f32::from_bits)),vertex_uniform.map(f32::from_bits),pixel_uniform.map(f32::from_bits),true).is_err(){return false;}
                for (raw,p) in staged[target.slot][..4096].chunks_exact_mut(4).zip(pixels){raw.copy_from_slice(&p.to_le_bytes());}
            }
            if let Work::ClearDepth{value,..}=w{staged_depth.fill(value);}
            if let Work::ClearStencil{value,..}=w{staged_stencil.fill(value);}
            if let Work::ClearBoth{depth,stencil,..}=w{staged_depth.fill(depth);staged_stencil.fill(stencil);}
            if let Work::Clear{target,color}=w{for out in staged[target.slot][..4096].chunks_exact_mut(4){out.copy_from_slice(&color.to_le_bytes());}}
            if let Work::Draw{binding,target,indices,vertices,viewport,scissor,depth:depth_binding,stencil_ref,blend,..}=w{
                let (Binding::Cbv(v),Binding::Constant(rgb))=(binding.bindings[0],binding.bindings[1])else{return false;};
                let v=vertices.unwrap_or(v);
                use crate::software_gpu::depth::{Vertex,Program,valid,fragments};
                if rgb>0xffffff{return false;}
                let program=Program::new([0x01000000|rgb,0x02000000,0x03000000,0]).unwrap();
                let texture=self.buffers[target.slot].texture;
                // The private buffer clear is deferred until a primitive survives
                // culling, so an entirely culled draw cannot change target bytes.
                let mut cleared=texture;
                let mut private_depth=[u16::MAX;1024];
                let mut ids=[0usize,1,2,0,0,0];let mut count=3;
                if let Some(index)=indices{
                    let raw=&staged[index.resource.slot][index.offset..index.offset+index.len];
                    count=raw.len()/2;
                    for (i,pair) in raw.chunks_exact(2).enumerate(){ids[i]=u16::from_le_bytes(pair.try_into().unwrap())as usize;}
                }
                let Some((output,source))=staged.pair(target.slot,v.resource.slot)else{return false;};
                let input=&source[v.offset..v.offset+v.len];
                if ids[..count].iter().any(|&i|i>=input.len()/4){return false;}
                for triangle in ids[..count].chunks_exact(3){
                    let vertices=core::array::from_fn(|i|{let at=4*triangle[i];Vertex{x:input[at],y:input[at+1],z:u16::from_le_bytes([input[at+2],input[at+3]])}});
                    if !valid(vertices){return false;}
                    let vertices=vertices.map(|v|viewport.transform(v));
                    if self.raster_policy.culled(vertices){continue;}
                    let stencil_policy=if self.raster_policy.front(vertices)==Some(false){self.pipeline_back.or(stencil_policy)}else{stencil_policy};
                    if !cleared{
                        for (j,out) in output[..4096].chunks_exact_mut(4).enumerate(){
                            if viewport.contains(j%32,j/32)&&scissor.contains(j%32,j/32){out.fill(0);}
                        }
                        cleared=true;
                    }
                    // Merge each primitive in order. Coverage is independent of
                    // depth: an unbound DSV disables depth tests and writes.
                    fragments(vertices,program,indices.is_some(),|j,z,pixel|{
                        if !viewport.contains(j%32,j/32)||!scissor.contains(j%32,j/32){return;}
                        if let Some(p)=stencil_policy{
                            if !p.passes(stencil_ref,staged_stencil[j]){
                                staged_stencil[j]=p.apply(p.fail,stencil_ref,staged_stencil[j]);return;
                            }
                        }
                        if depth_binding.is_some(){
                            if !self.depth_policy.passes(z,staged_depth[j]){
                                if let Some(p)=stencil_policy{staged_stencil[j]=p.apply(p.depth_fail,stencil_ref,staged_stencil[j]);}
                                return;
                            }
                            if self.depth_policy.compare!=0&&self.depth_policy.write{staged_depth[j]=z;}
                        }else if !texture{
                            if z>=private_depth[j]{return;}
                            private_depth[j]=z;
                        }
                        if let Some(p)=stencil_policy{staged_stencil[j]=p.apply(p.pass,stencil_ref,staged_stencil[j]);}
                        let out=&mut output[4*j..4*j+4];
                        let src=if texture{pixel|0xff000000}else{pixel};
                        let color=if self.pipeline_mode==4{
                            blend.apply(src,u32::from_le_bytes(out.try_into().unwrap()),self.blend_mask)
                        }else{src};
                        out.copy_from_slice(&color.to_le_bytes());
                    });
                }
            }
            if let Work::BufferTextureCopy{dst,src,region,x,y}=w{
                let Some((target,source))=staged.pair(dst.resource.slot,src.resource.slot)else{return false;};
                let Some(bpp)=texel_bytes(src.format)else{return false;};
                let width=usize::from(region.right-region.left)*bpp;
                for row in 0..usize::from(region.bottom-region.top){
                    let from=src.offset+(usize::from(region.top)+row)*src.pitch+usize::from(region.left)*bpp;
                    let to=dst.offset+(usize::from(y)+row)*dst.pitch+usize::from(x)*bpp;
                    target[to..to+width].copy_from_slice(&source[from..from+width]);
                }
            }
            if let Work::TextureCopy{dst,src,region,x,y}=w{
                let Some((target,source))=staged.pair(dst.slot,src.slot)else{return false;};
                let Some(bpp)=texel_bytes(self.buffers[src.slot].format)else{return false;};
                let width=usize::from(region.right-region.left)*bpp;
                for row in 0..usize::from(region.bottom-region.top){
                    let from=((usize::from(region.top)+row)*usize::from(self.buffers[src.slot].width)+usize::from(region.left))*bpp;
                    let to=((usize::from(y)+row)*usize::from(self.buffers[dst.slot].width)+usize::from(x))*bpp;
                    target[to..to+width].copy_from_slice(&source[from..from+width]);
                }
            }
            if let Work::Copy{dst,src,dst_offset,src_offset,len}=w{
                let Some((target,source))=staged.pair(dst.slot,src.slot)else{return false;};
                target[dst_offset..dst_offset+len].copy_from_slice(&source[src_offset..src_offset+len]);
            }
        }
        true})();
        if result{
            self.storage.snapshot(&self.scratch);
            self.mip_states=mip_states;
            for i in 0..RESOURCE_SLOTS{if self.buffers[i].texture{self.buffers[i].state=states[i];}}
            self.depth=staged_depth;self.depth_state=depth_state;self.depth_initialized=initialized;self.stencil=staged_stencil;self.stencil_initialized=stencil_initialized;
        }
        self.scratch.clear();result
    }
    pub fn release_maps(&mut self,mem:&mut impl ResourceMemory)->bool{
        for b in &mut self.buffers{if b.mapped!=0{if !mem.unmap_resource(b.mapped){return false;}b.mapped=0;b.maps=0;}}
        true
    }
    pub fn call(&mut self,mem:&mut impl ResourceMemory,op:u64,args:[u64;5])->u64{
        // Mirror real task-private CPU pages at syscall boundaries. Persistent
        // upload writes are consumed on submission; readback publishes only
        // after successful synchronous execution. No GPU work is asynchronous.
        for (slot,b) in self.buffers.iter_mut().enumerate(){if b.mapped!=0{
            if !mem.validate_mapping(b.mapped,b.size,true)||!mem.read_mapping(b.mapped,&mut self.storage[slot][..b.size]){return POINTER;}
        }}
        let result=self.dispatch(mem,op,args);
        if result==OK&&matches!(op,125|133){for (slot,b) in self.buffers.iter().enumerate(){if b.mapped!=0&&!mem.write_mapping(b.mapped,&self.storage[slot][..b.size]){self.removed=true;return REMOVED;}}}
        result
    }
    #[cfg(any(feature="win32-d3d12-object-self-test",shader_draw_host))]
    fn guest_draw_valid(&self,target:Resource,pipeline:u64)->bool{
        if self.refs[9]==0||pipeline==0||pipeline!=self.pipeline_generation||self.guest_pipeline.is_none()||!self.current(target){return false;}
        let b=self.buffers[target.slot];b.texture&&b.rt_allowed&&b.width==32&&b.height==32&&b.format==28&&b.size==4096&&b.heap==1&&b.mapped==0&&b.maps==0
    }
    #[cfg(any(feature="win32-d3d12-object-self-test",shader_draw_host))]
    fn create_guest_pipeline(&mut self,mem:&mut impl ResourceMemory,descriptor:u64,iid:u64,out:u64)->u64{
        use crate::shader_stage::{Stage,StageProgram};
        if !Self::output(mem,out,0){return POINTER;}
        if self.removed{return REMOVED;}
        if self.refs[9]!=0{return FAIL;}
        let mut raw=[0u8;40];if !mem.copy_in(descriptor,&mut raw){return POINTER;}
        if &raw[..8]!=b"SVSHDR01"{return INVALID;}
        let word=|at:usize|u64::from_le_bytes(raw[at..at+8].try_into().unwrap());
        let (va,vl,pa,pl)=(word(8),word(16),word(24),word(32));
        if va==0||pa==0||!(1..=SHADER_CAPACITY as u64).contains(&vl)||!(1..=SHADER_CAPACITY as u64).contains(&pl){return INVALID;}
        let mut owned=GuestPipeline{vertex:[0;SHADER_CAPACITY],pixel:[0;SHADER_CAPACITY],vertex_len:vl as usize,pixel_len:pl as usize};
        if !mem.copy_in(va,&mut owned.vertex[..owned.vertex_len])||!mem.copy_in(pa,&mut owned.pixel[..owned.pixel_len]){return POINTER;}
        let Ok(v)=StageProgram::compile(&owned.vertex[..owned.vertex_len],Stage::Vertex)else{return INVALID;};
        let Ok(p)=StageProgram::compile(&owned.pixel[..owned.pixel_len],Stage::Pixel)else{return INVALID;};
        if v.inputs()!=2||p.inputs()!=2||!v.straight_line()||!p.straight_line(){return INVALID;}
        let Some(g)=self.pipeline_generation.checked_add(1).filter(|&v|v<=MAX_GENERATION)else{return FAIL;};
        let status=self.create_child(mem,9,iid,out);
        if status==OK{self.guest_pipeline=Some(owned);self.pipeline_generation=g;}
        status
    }
    fn dispatch(&mut self,mem:&mut impl ResourceMemory,op:u64,args:[u64;5])->u64{
        let [a,b,c,d,e]=args;
        // Only the explicitly selected DXIL PE qualification task is routed
        // here for op 95. This is an ABI experiment, NOT FL11_0 compliance.
        #[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
        if op==95{
            if d!=0&&!Self::output(mem,d,0){return POINTER;}
            let Some(id)=Self::iid(mem,c)else{return POINTER;};
            if !matches!(b,0xb000|0xb100|0xc000|0xc100|0xc200){return INVALID;}
            if a!=0||b!=0xb000{return 0x887a0004;}
            if !matches!(id,DEVICE|UNKNOWN){return NO_INTERFACE;}
            if self.removed{return REMOVED;}
            if d==0{return 1;}
            return self.add(mem,0,d);
        }
        if op==107{
            // Private, explicit opt-in constructor; exact trusted object addresses.
            let Some(id)=Self::iid(mem,a)else{return POINTER;};
            if !Self::output(mem,b,0){return POINTER;}
            if c!=self.device||d!=self.fence{return INVALID;}
            if !Self::accepts(0,id){return NO_INTERFACE;}
            return self.add(mem,0,b);
        }
        let Some(i)=self.live(a)else{return if matches!(op,109|110|111){0}else if op==114{u64::MAX}else{INVALID};};
        match op{
            108=>{
                let Some(id)=Self::iid(mem,b)else{return POINTER;};
                if !Self::output(mem,c,0){return POINTER;}
                if !Self::accepts(i,id){return NO_INTERFACE;}
                self.add(mem,i,c)
            }
            109=>{self.refs[i]=self.refs[i].saturating_add(1);u64::from(self.refs[i])}
            110=>{
                // Fence owns one device reference until its final release.
                // The internal parent reference cannot be released by a stale
                // external device pointer after all external refs are gone.
                let internal=if i==0{self.refs[1..].iter().filter(|&&n|n!=0).count() as u32}else if i==3&&self.refs[4]!=0{1}else{0};
                if self.refs[i]<=internal{return u64::from(self.refs[i]);}
                if self.refs[i]==1{if let Some(slot)=Self::slot(i){
                    let b=&mut self.buffers[slot];
                    if b.mapped!=0{if !mem.unmap_resource(b.mapped){return FAIL;}b.mapped=0;b.maps=0;}
                }}
                self.refs[i]-=1;
                if i!=0&&self.refs[i]==0{
                    self.refs[0]-=1;
                    if i==1{self.value=0;}
                    if let Some(slot)=Self::slot(i){self.storage.release(slot);self.storage.compact();self.buffers[slot].size=0;self.mip_levels[slot]=1;self.mip_states[slot]=[COMMON;8];}
                    if i==6{self.descriptors=0;self.views=[None;8];self.rtvs=[None;8];}
                    #[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
                    if i==13{self.srv_heap.release();}
                    #[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
                    if i==14{self.sampler_heap.release();}
                    if i==8{self.root=None;
                        #[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
                        {self.static_sampler=None;}
                    }
                    #[cfg(any(feature="win32-d3d12-object-self-test",shader_draw_host))]
                    if i==9{self.guest_pipeline=None;}
                    #[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
                    if i==9{self.dxil_pipeline=None;}
                    if i==10{self.depth.fill(0);self.depth_state=COMMON;self.depth_initialized=false;self.stencil.fill(0);self.stencil_initialized=false;self.stencil_enabled=false;}
                    if i==11{self.dsv_count=0;self.dsvs=[None;8];}
                    if i==4{
                        self.open=false;self.poisoned=false;self.list_epoch=0;self.reset_work();
                        self.refs[3]-=1;if self.refs[3]==0{self.refs[0]-=1;}
                    }
                }
                u64::from(self.refs[i])
            }
            111 if i==0=>1, // one software node in this experimental object
            112 if i==0=>{
                // CreateFence(initial, flags, riid, ppFence).
                let Some(id)=Self::iid(mem,d)else{return POINTER;};
                if !Self::output(mem,e,0){return POINTER;}
                if c!=0||b==u64::MAX{return INVALID;}
                if !Self::accepts(1,id){return NO_INTERFACE;}
                if self.refs[1]!=0||self.refs[0]==u32::MAX{return FAIL;}
                let status=self.add(mem,1,e);
                if status==OK{self.refs[0]+=1;self.value=b;}
                status
            }
            113 if i!=0=>{
                let Some(id)=Self::iid(mem,b)else{return POINTER;};
                if !Self::output(mem,c,0){return POINTER;}
                if !Self::accepts(0,id){return NO_INTERFACE;}
                self.add(mem,0,c)
            }
            114 if i==1=>self.value,
            115 if i==1=>{
                // CPU Signal allows rewinding. MAX is reserved for removal.
                if b==u64::MAX{return INVALID;}self.value=b;OK
            }
            116 if i==1=>if c==0&&b<=self.value{OK}else{NOT_IMPL},
            117 if i==0=>if self.removed{REMOVED}else{OK},
            // Only DIRECT, normal-priority, non-shared, single-node queues.
            118 if i==0=>{
                let mut desc=[0;16];
                if !Self::output(mem,d,0){return POINTER;}
                if !mem.copy_in(b,&mut desc){return POINTER;}
                if self.removed{return REMOVED;}
                if desc!=[0;16]{return INVALID;}
                self.create_child(mem,2,c,d)
            }
            119 if i==0=>{
                if !Self::output(mem,d,0){return POINTER;}
                if self.removed{return REMOVED;}
                if b!=0{return INVALID;}
                let result=self.create_child(mem,3,c,d);
                if result==OK{self.epoch=1;}result
            }
            // CreateCommandList has six explicit arguments. The thunk checks
            // the initial pipeline is null, then packs IID/output into r9/r10.
            120 if i==0=>{
                if !Self::output(mem,e,0){return POINTER;}
                if self.removed{return REMOVED;}
                if b!=0||c!=self.address(3)||self.refs[3]==0||self.refs[3]==u32::MAX{return INVALID;}
                let result=self.create_child(mem,4,d,e);
                if result==OK{self.refs[3]+=1;self.open=true;self.poisoned=false;self.list_epoch=self.epoch;self.reset_work();}result
            }
            121 if i==3=>{
                if self.removed{return REMOVED;}
                if self.refs[4]!=0&&self.open{return FAIL;}
                let Some(next)=self.epoch.checked_add(1)else{return FAIL;};self.epoch=next;OK
            }
            122 if i==4=>0, // DIRECT
            123 if i==4=>{
                if self.removed{return REMOVED;}
                if !self.open||self.poisoned{return FAIL;}
                self.open=false;OK
            }
            124 if i==4=>{
                if self.removed{return REMOVED;}
                if self.open||self.poisoned||b!=self.address(3)||self.refs[3]==0||c!=0{return INVALID;}
                self.open=true;self.list_epoch=self.epoch;self.reset_work();OK
            }
            125 if i==2=>{
                // Execution is synchronous. The real API is void;
                // invalid submissions latch device removal, never fake success.
                let mut pointer=[0;8];
                if self.removed||b!=1||!mem.copy_in(c,&mut pointer)||u64::from_le_bytes(pointer)!=self.address(4)
                    ||self.refs[4]==0||self.open||self.poisoned||self.list_epoch!=self.epoch{
                    self.removed=true;return REMOVED;
                }
                let Some(next)=self.submitted.checked_add(1)else{self.removed=true;return REMOVED;};
                if !self.execute_work(){self.removed=true;return REMOVED;}
                self.submitted=next;OK
            }
            126|127 if i==2=>{
                if self.removed{return REMOVED;}
                if b!=self.fence||self.refs[1]==0||c==u64::MAX{return INVALID;}
                if op==126{self.value=c;OK}else if c<=self.value{OK}else{NOT_IMPL}
            }
            128 if i==4=>{self.poisoned=true;NOT_IMPL}
            128 if i==2=>{self.removed=true;REMOVED},
            129|170 if i==0=>{
                let (state,clear,flags,d,e)=if op==170{
                    let mut raw=[0;32];if !mem.copy_in(d,&mut raw){return POINTER;}
                    (u32::from_le_bytes(raw[..4].try_into().unwrap()),u64::from_le_bytes(raw[8..16].try_into().unwrap()),e,
                        u64::from_le_bytes(raw[16..24].try_into().unwrap()),u64::from_le_bytes(raw[24..32].try_into().unwrap()))
                }else{(0,0,0,d,e)};
                // Packed by the trusted thunk: heap properties, descriptor,
                // IID, output. Flags, initial state and clear value must be zero.
                let mut h=[0;20];let mut desc=[0;56];
                if !Self::output(mem,e,0){return POINTER;}
                if self.removed{return REMOVED;}
                if !mem.copy_in(b,&mut h)||!mem.copy_in(c,&mut desc){return POINTER;}
                let word=|p:usize|u32::from_le_bytes(desc[p..p+4].try_into().unwrap());
                let wide=|p:usize|u64::from_le_bytes(desc[p..p+8].try_into().unwrap());
                let texture=word(0)==3;
                let levels=word(28)>>16;
                let allow_mips=cfg!(any(feature="dxil-stage-self-test",dxil_stage_host))&&texture&&word(48)==0;
                let n=if texture&&texel_bytes(word(32)).is_some(){
                    let (Ok(w),Ok(h),Ok(l))=(u8::try_from(wide(16)),u8::try_from(word(24)),u8::try_from(levels))else{return INVALID;};
                    let Some((_,_,_,total))=mip_layout(w,h,word(32),l,0)else{return INVALID;};total as u64
                }else if texture{0}else{wide(16)};
                let heap=u32::from_le_bytes(h[..4].try_into().unwrap());
                if !matches!(heap,1|2|3)||h[4..]!=[0,0,0,0,0,0,0,0,1,0,0,0,1,0,0,0]||flags!=0||clear!=0
                    ||state!=match heap{2=>GENERIC_READ,3=>COPY_DEST,_=>COMMON}||texture&&heap!=1
                    ||!matches!(wide(8),0|65536)||word(28)&0xffff!=1||(!allow_mips&&levels!=1)||word(36)!=1||word(40)!=0{return INVALID;}
                if texture&&matches!(word(32),55|45){
                    // D16_UNORM depth-only, single mip/sample, COMMON initial state.
                    if wide(16)!=32||word(24)!=32||word(44)!=0||word(48)!=2{return INVALID;}
                    let Some(g)=self.depth_generation.checked_add(1).filter(|&g|g<=MAX_GENERATION)else{return FAIL;};
                    let status=self.create_child(mem,10,d,e);
                    if status==OK{self.depth_generation=g;self.depth.fill(0);self.depth_state=COMMON;self.depth_initialized=false;self.stencil.fill(0);self.stencil_initialized=false;self.stencil_enabled=word(32)==45;}
                    return status;
                }
                if texture{
                    // Supported copy-only color textures may have dimensions 1..=64.
                    // Render targets retain the qualified 32x32 raster contract.
                    if !(1..=u64::from(COPY_TEXTURE_LIMIT)).contains(&wide(16))||!(1..=COPY_TEXTURE_LIMIT).contains(&word(24))||!(1..=BUFFER_CAPACITY as u64).contains(&n)||texel_bytes(word(32)).is_none()||word(44)!=0||!matches!(word(48),0|1)
                        ||word(48)==1&&(wide(16)!=32||word(24)!=32||word(32)!=28){return INVALID;}
                }else if word(0)!=1||!(1..=BUFFER_CAPACITY as u64).contains(&n)||word(24)!=1||word(32)!=0||word(44)!=1||word(48)!=0{return INVALID;}
                let Some(index)=RESOURCE_OBJECTS.into_iter().find(|&i|self.refs[i]==0)else{return FAIL;};
                let slot=Self::slot(index).unwrap();
                let Some(generation)=self.buffers[slot].generation.checked_add(1).filter(|&g|g<=MAX_GENERATION)else{return FAIL;};
                let Some(span)=self.storage.plan(slot,n as usize)else{return FAIL;};
                let status=self.create_child(mem,index,d,e);
                if status==OK{self.storage.install(slot,span);self.mip_levels[slot]=levels as u8;self.mip_states[slot]=[state;8];self.buffers[slot]=Buffer{size:n as usize,generation,texture,width:if texture{wide(16)as u8}else{0},height:if texture{word(24)as u8}else{0},format:if texture{word(32)}else{28},rt_allowed:texture&&word(48)==1,state,heap,mapped:0,maps:0};}status
            }
            130 if i==0=>{
                let mut desc=[0;16];
                if !Self::output(mem,d,0){return POINTER;}
                if self.removed{return REMOVED;}
                if !mem.copy_in(b,&mut desc){return POINTER;}
                let count=u32::from_le_bytes(desc[4..8].try_into().unwrap());
                let kind=u32::from_le_bytes(desc[..4].try_into().unwrap());
                #[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
                if kind==0&&desc[8..12]==1u32.to_le_bytes(){
                    if desc[12..]!=[0;4]{return INVALID;}
                    return self.create_srv_heap(mem,count,c,d);
                }
                #[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
                if kind==1&&desc[8..12]==1u32.to_le_bytes(){
                    if desc[12..]!=[0;4]{return INVALID;}
                    return self.create_sampler_heap(mem,count,c,d);
                }
                if kind==3{
                    if desc[8..]!=[0;8]||!(1..=8).contains(&count){return INVALID;}
                    let Some(g)=self.dsv_generation.checked_add(1).filter(|&g|g<=MAX_GENERATION)else{return FAIL;};
                    let status=self.create_child(mem,11,c,d);
                    if status==OK{self.dsv_generation=g;self.dsv_count=count;self.dsvs=[None;8];}return status;
                }
                if !matches!(kind,0|2)||desc[8..]!=[0;8]||!(1..=8).contains(&count){return INVALID;}
                let Some(generation)=self.heap_generation.checked_add(1).filter(|&g|g<=MAX_GENERATION)else{return FAIL;};
                let status=self.create_child(mem,6,c,d);
                if status==OK{self.descriptors=count;self.heap_kind=kind;self.heap_generation=generation;self.views=[None;8];self.rtvs=[None;8];}status
            }
            131 if i==0=>if matches!(b,0|2|3)||b==1&&cfg!(any(feature="dxil-stage-self-test",dxil_stage_host)){32}else{0},
            132 if Self::slot(i).is_some()||i==10=>{
                let mut heap=[1,0,0,0,0,0,0,0,0,0,0,0,1,0,0,0,1,0,0,0];
                if let Some(slot)=Self::slot(i){heap[..4].copy_from_slice(&self.buffers[slot].heap.to_le_bytes());}
                if (b!=0&&!mem.validate(b,20,true))||(c!=0&&!mem.validate(c,4,true)){return POINTER;}
                if b!=0&&!mem.copy_out(b,&heap){return POINTER;}
                if c!=0&&!mem.copy_out(c,&[0;4]){return POINTER;}OK
            }
            // Private diagnostic access, never a standard Map implementation.
            133|134 if Self::slot(i).is_some()=>{
                let slot=Self::slot(i).unwrap();let buffer=&mut self.buffers[slot];
                let Ok(offset)=usize::try_from(b)else{return INVALID;};
                let Ok(n)=usize::try_from(d)else{return INVALID;};
                let Some(end)=offset.checked_add(n)else{return INVALID;};
                if n==0||n>COPY_CHUNK||end>buffer.size{return INVALID;}
                if op==133{
                    if buffer.texture{return INVALID;}
                    let mut tmp=[0;4096];
                    if !mem.copy_in(c,&mut tmp[..n]){return POINTER;}
                    self.storage[slot][offset..end].copy_from_slice(&tmp[..n]);
                }else if !mem.copy_out(c,&self.storage[slot][offset..end]){return POINTER;}
                OK
            }
            // Diagnostic descriptor count; no CPU/GPU handles or views yet.
            135 if i==6=>u64::from(self.descriptors),
            135 if i==11=>u64::from(self.dsv_count),
            136 if i==4=>{
                // Copy the entire bounded transition array before recording it.
                // Only legacy transition barriers for the whole buffer are supported.
                if !self.open||self.poisoned||b==0||b>COMMANDS as u64||b as usize>COMMANDS-self.count{self.poisoned=true;return FAIL;}
                let mut raw=[0;32*COMMANDS];let n=b as usize;
                if !mem.copy_in(c,&mut raw[..32*n]){self.poisoned=true;return POINTER;}
                let mut pending=[Work::None;COMMANDS];
                for (j,rec) in raw[..32*n].chunks_exact(32).enumerate(){
                    let word=|p:usize|u32::from_le_bytes(rec[p..p+4].try_into().unwrap());
                    let addr=u64::from_le_bytes(rec[8..16].try_into().unwrap());
                    let resource=if self.live(addr)==Some(10){Resource{slot:DEPTH_SLOT,generation:self.depth_generation}}else if let Some(r)=self.resource(addr){r}else{self.poisoned=true;return INVALID;};
                    let before=word(20);let after=word(24);
                    if word(0)!=0||word(4)!=0||before==after||!Self::valid_state(before)||!Self::valid_state(after){
                        self.poisoned=true;return INVALID;
                    }
                    let sub=word(16);
                    pending[j]=if resource.slot!=DEPTH_SLOT&&self.mip_levels[resource.slot]>1&&sub!=u32::MAX{
                        if sub>=u32::from(self.mip_levels[resource.slot]){self.poisoned=true;return INVALID;}
                        Work::MipBarrier{resource,index:sub as u8,before,after}
                    }else{
                        if !matches!(sub,0|u32::MAX){self.poisoned=true;return INVALID;}
                        Work::Barrier{resource,before,after}
                    };
                }
                for &w in &pending[..n]{let status=self.record(w);if status!=OK{return status;}}OK
            }
            137 if i==4=>{
                // CopyBufferRegion: r10 addresses the two original stack arguments.
                let mut tail=[0;16];
                if !mem.copy_in(e,&mut tail){self.poisoned=true;return POINTER;}
                let src_offset=u64::from_le_bytes(tail[..8].try_into().unwrap());
                let len=u64::from_le_bytes(tail[8..].try_into().unwrap());
                let Some(dst)=self.resource(b)else{self.poisoned=true;return INVALID;};
                let Some(src)=self.resource(d)else{self.poisoned=true;return INVALID;};
                if dst.slot==src.slot||len==0||c.checked_add(len).is_none_or(|n|n>self.buffers[dst.slot].size as u64)
                    ||src_offset.checked_add(len).is_none_or(|n|n>self.buffers[src.slot].size as u64){
                    self.poisoned=true;return INVALID;
                }
                self.record(Work::Copy{dst,src,dst_offset:c as usize,src_offset:src_offset as usize,len:len as usize})
            }
            138 if Self::slot(i).is_some()=>{let slot=Self::slot(i).unwrap();if self.buffers[slot].texture{0}else{self.va(slot)}},
            // MS x64 C++ COM aggregate return: caller supplies an 8-byte
            // result address in RDX. Return that address in RAX on success.
            #[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
            177|178 if i==13=>{
                let Some(handle)=self.srv_heap.base(op==178)else{return 0;};
                if Self::output(mem,b,handle){b}else{0}
            }
            #[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
            177|178 if i==14=>{
                let Some(handle)=self.sampler_heap.base(op==178)else{return 0;};
                if Self::output(mem,b,handle){b}else{0}
            }
            177 if i==6||i==11=>{
                let handle=if i==6{self.heap_base()}else{self.dsv_base()};
                if Self::output(mem,b,handle){b}else{0}
            }
            139 if i==6=>self.heap_base(),
            139 if i==11=>self.dsv_base(),
            138 if i==10=>0,
            // CreateConstantBufferView: consume the 16-byte public descriptor.
            140 if i==0=>{
                if self.removed{return REMOVED;}
                if self.heap_kind!=0{self.removed=true;return INVALID;}
                let mut raw=[0;16];
                if !mem.copy_in(b,&mut raw){self.removed=true;return POINTER;}
                let address=u64::from_le_bytes(raw[..8].try_into().unwrap());
                let len=u32::from_le_bytes(raw[8..12].try_into().unwrap()) as usize;
                let Some(slot)=self.descriptor_slot(c)else{self.removed=true;return INVALID;};
                let Some(view)=self.resolve_va(address,len)else{self.removed=true;return INVALID;};
                self.views[slot]=Some(view);OK
            }
            // CopyDescriptorsSimple: bounded nonoverlapping ranges, one heap/type.
            141 if i==0=>{
                if self.removed{return REMOVED;}
                let (Some(dst),Some(src))=(self.descriptor_slot(c),self.descriptor_slot(d))else{self.removed=true;return INVALID;};
                if self.heap_kind!=0||e!=0||b==0||b>8{self.removed=true;return INVALID;}
                let n=b as usize;
                if dst+n>self.descriptors as usize||src+n>self.descriptors as usize||dst<src+n&&src<dst+n{
                    self.removed=true;return INVALID;
                }
                let old=self.views;
                if old[src..src+n].iter().any(|v|v.is_none_or(|v|!self.current(v.resource))){self.removed=true;return INVALID;}
                self.views[dst..dst+n].copy_from_slice(&old[src..src+n]);OK
            }
            // Private diagnostic read: exercise the actual view, not its source pointer.
            142 if i==6=>{
                let Some(slot)=self.descriptor_slot(b)else{return INVALID;};
                let Some(v)=self.views[slot]else{return INVALID;};
                if !self.current(v.resource)||d!=v.len as u64{return INVALID;}
                if !mem.copy_out(c,&self.storage[v.resource.slot][v.offset..v.offset+v.len]){return POINTER;}OK
            }
            143 if i==0=>{
                if !Self::output(mem,e,0){return POINTER;}
                if self.removed{return REMOVED;}
                if c!=16{return INVALID;}
                let mut raw=[0;16];if !mem.copy_in(b,&mut raw){return POINTER;}
                let layout=if cfg!(any(feature="dxil-stage-self-test",dxil_stage_host))&&raw==*b"SVROOT00\0\0\0\0\0\0\0\0"{RootLayout{count:0,kinds:[0;4]}}else{
                    let Some(layout)=RootLayout::parse(raw)else{return INVALID;};layout
                };
                let Some(g)=self.root_generation.checked_add(1).filter(|&v|v<=MAX_GENERATION)else{return FAIL;};
                let status=self.create_child(mem,8,d,e);
                if status==OK{self.root=Some(layout);self.root_generation=g;
                    #[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
                    {self.static_sampler=None;}
                }status
            }
            144 if i==4=>{
                if !self.recordable(){return self.bind_error();}
                if b==0{self.binding=RootState::EMPTY;
                    #[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
                    {self.srv_heap.clear_table();self.sampler_heap.clear_table();}
                    return OK;}
                if self.live(b)!=Some(8){return self.bind_error();}
                if self.binding.generation!=self.root_generation{self.binding=RootState{generation:self.root_generation,bindings:[Binding::Empty;4]};
                    #[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
                    {self.srv_heap.clear_table();self.sampler_heap.clear_table();}
                }
                OK
            }
            145|146 if i==4=>{
                if !self.recordable()||self.binding.generation!=self.root_generation{return self.bind_error();}
                let Some(layout)=self.root else{return self.bind_error();};
                if b>=layout.count as u64{return self.bind_error();}
                let j=b as usize;
                let value=if op==145{
                    if layout.kinds[j]!=1{return self.bind_error();}
                    let Some(v)=self.resolve_va(c,256)else{return self.bind_error();};
                    Binding::Cbv(v)
                }else{
                    if layout.kinds[j]!=2||d!=0||c>u32::MAX as u64{return self.bind_error();}
                    Binding::Constant(c as u32)
                };
                self.binding.bindings[j]=value;OK
            }
            147 if i==4=>{
                if !self.recordable()||!self.binding_valid(self.binding){return self.bind_error();}
                self.record(Work::CheckBindings(self.binding))
            }
            // Private fixed program: vertex positions come from root CBV
            // bytes 0..12, color from one root constant. No DXIL parser.
            148|165 if i==0=>{
                if !Self::output(mem,e,0){return POINTER;}
                if self.removed{return REMOVED;}
                let (selector,faces)=if op==165{
                    let mut raw=[0;32];if !mem.copy_in(c,&mut raw){return POINTER;}
                    let Some((selector,faces))=pipeline_v2(raw)else{return INVALID;};
                    (selector,Some(faces))
                }else{(c,None)};
                let c=selector;
                let mode=c&255;let base=c&0xffff;
                let Some(depth_policy)=DepthPolicy::parse(c)else{return INVALID;};
                let Some(stencil_policy)=StencilPolicy::parse(c)else{return INVALID;};
                let Some(raster_policy)=RasterPolicy::parse(c)else{return INVALID;};
                if self.live(b)!=Some(8)||!(matches!(base,1|2|3)||mode==4&&base<=0xf04)||self.root.is_none_or(|r|r.count!=2||r.kinds!=[1,2,0,0]){return INVALID;}
                let Some(g)=self.pipeline_generation.checked_add(1).filter(|&v|v<=MAX_GENERATION)else{return FAIL;};
                let status=self.create_child(mem,9,d,e);
                if status==OK{self.pipeline_generation=g;self.pipeline_root=self.root_generation;self.pipeline_mode=mode;self.depth_policy=depth_policy;self.pipeline_stencil=faces.map(|f|f[0]).or(stencil_policy);self.pipeline_back=faces.map(|f|f[1]);self.raster_policy=raster_policy;self.blend_mask=if mode==4{(base>>8)as u8}else{15};}status
            }
            149 if i==4=>{
                if !self.recordable()||self.live(b)!=Some(9){return self.bind_error();}
                self.pipeline_bound=self.pipeline_generation;OK
            }
            150 if i==4=>{
                if !self.recordable()||b!=4{return self.bind_error();}
                self.topology=4;OK
            }
            151 if i==4=>{
                if !self.recordable(){return self.bind_error();}
                let Some(target)=self.resource(b)else{return self.bind_error();};
                if self.buffers[target.slot].size!=4096||self.buffers[target.slot].texture{return self.bind_error();}
                self.target=Some(target);self.depth_bound=None;OK
            }
            152 if i==4=>{
                #[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
                if self.dxil_pipeline.is_some(){return self.record_dxil_bound_draw([b,c,d,e]);}
                let Some(target)=self.target else{return self.bind_error();};
                if !self.recordable()||self.topology!=4||[b,c,d,e]!=[3,1,0,0]
                    ||!self.draw_valid(self.binding,self.pipeline_bound,target){return self.bind_error();}
                self.record(Work::Draw{binding:self.binding,pipeline:self.pipeline_bound,target,indices:None,vertices:self.vertex_view,viewport:self.viewport,scissor:self.scissor,depth:self.depth_bound,stencil_ref:self.stencil_ref,blend:self.blend})
            }
            // IASetIndexBuffer: published 16-byte view, R16_UINT only.
            153 if i==4=>{
                if !self.recordable(){return self.bind_error();}
                if b==0{self.index_view=None;return OK;}
                let mut raw=[0;16];if !mem.copy_in(b,&mut raw){return self.bind_error();}
                let va=u64::from_le_bytes(raw[..8].try_into().unwrap());
                let len=u32::from_le_bytes(raw[8..12].try_into().unwrap())as usize;
                let format=u32::from_le_bytes(raw[12..].try_into().unwrap());
                if va%2!=0||len%2!=0||format!=57{return self.bind_error();}
                let Some(view)=self.resolve_range(va,len)else{return self.bind_error();};
                self.index_view=Some(view);OK
            }
            // DrawIndexedInstanced: one instance, zero base vertex and
            // start instance; 3 or 6 indices. Snapshot the checked subrange.
            154 if i==4=>{
                let (Some(target),Some(view))=(self.target,self.index_view)else{return self.bind_error();};
                if !self.recordable()||self.topology!=4||!matches!(b,3|6)||c!=1||e!=0
                    ||!self.draw_valid(self.binding,self.pipeline_bound,target)||!self.current(view.resource)
                    ||view.resource.slot==target.slot{return self.bind_error();}
                if d>>32!=0{return self.bind_error();}
                let Some(start)=(d as u32 as usize).checked_mul(2)else{return self.bind_error();};
                let len=b as usize*2;
                if start.checked_add(len).is_none_or(|end|end>view.len){return self.bind_error();}
                let indices=View{resource:view.resource,offset:view.offset+start,len};
                self.record(Work::Draw{binding:self.binding,pipeline:self.pipeline_bound,target,indices:Some(indices),vertices:self.vertex_view,viewport:self.viewport,scissor:self.scissor,depth:self.depth_bound,stencil_ref:self.stencil_ref,blend:self.blend})
            }
            // Default RTV only, from a live RGBA8 texture to an RTV heap.
            155 if i==0=>{
                if self.removed{return REMOVED;}
                let Some(target)=self.resource(b)else{self.removed=true;return INVALID;};
                let Some(slot)=self.descriptor_slot(d)else{self.removed=true;return INVALID;};
                if self.heap_kind!=2||c!=0||!self.buffers[target.slot].texture||!self.buffers[target.slot].rt_allowed{self.removed=true;return INVALID;}
                self.rtvs[slot]=Some(target);OK
            }
            // OMSetRenderTargets: one handle, no depth/stencil view.
            156 if i==4=>{
                if !self.recordable()||b!=1||d>1{return self.bind_error();}
                let mut h=[0;8];if !mem.copy_in(c,&mut h){return self.bind_error();}
                let Some(target)=self.rtv(u64::from_le_bytes(h))else{return self.bind_error();};
                let depth=if e==0{None}else{let mut h=[0;8];if !mem.copy_in(e,&mut h){return self.bind_error();}let Some(g)=self.dsv(u64::from_le_bytes(h))else{return self.bind_error();};Some(g)};
                self.target=Some(target);self.depth_bound=depth;OK
            }
            // Whole-view clear. Exact 0/1 float channels, alpha must be 1;
            // decode IEEE bits without enabling floating-point kernel state.
            157 if i==4=>{
                if !self.recordable()||d!=0||e!=0{return self.bind_error();}
                let Some(target)=self.rtv(b)else{return self.bind_error();};
                let mut raw=[0;16];if !mem.copy_in(c,&mut raw){return self.bind_error();}
                let mut color=0xff000000u32;
                for (j,channel) in raw.chunks_exact(4).enumerate(){
                    let bits=u32::from_le_bytes(channel.try_into().unwrap());
                    if bits==0x3f800000{if j<3{color|=255<<(8*j);}}
                    else if bits!=0||j==3{return self.bind_error();}
                }
                self.record(Work::Clear{target,color})
            }
            // IASetVertexBuffers: slot zero, one tightly packed private vertex view.
            158 if i==4=>{
                if !self.recordable()||b!=0||c!=1{return self.bind_error();}
                let mut raw=[0;16];if !mem.copy_in(d,&mut raw){return self.bind_error();}
                let va=u64::from_le_bytes(raw[..8].try_into().unwrap());
                let len=u32::from_le_bytes(raw[8..12].try_into().unwrap())as usize;
                let stride=u32::from_le_bytes(raw[12..].try_into().unwrap());
                #[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
                if stride==16{
                    if va%4!=0||len%16!=0{return self.bind_error();}
                    let Some(view)=self.resolve_range(va,len)else{return self.bind_error();};
                    if self.buffers[view.resource.slot].heap!=2{return self.bind_error();}
                    self.dxil_vertex_view=Some(view);self.vertex_view=None;return OK;
                }
                if stride!=4||va%4!=0||len%4!=0{return self.bind_error();}
                #[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
                {self.dxil_vertex_view=None;}
                let Some(view)=self.resolve_range(va,len)else{return self.bind_error();};
                self.vertex_view=Some(view);OK
            }
            // One bounded viewport and one half-open scissor rectangle.
            159 if i==4=>{
                if !self.recordable()||b!=1{return self.bind_error();}
                let mut raw=[0;24];if !mem.copy_in(c,&mut raw){return self.bind_error();}
                let Some(v)=Region::viewport(raw)else{return self.bind_error();};
                self.viewport=v;OK
            }
            160 if i==4=>{
                if !self.recordable()||b!=1{return self.bind_error();}
                let mut raw=[0;16];if !mem.copy_in(c,&mut raw){return self.bind_error();}
                let Some(v)=Region::rect(raw)else{return self.bind_error();};
                self.scissor=v;OK
            }
            161 if i==0=>{
                if self.removed{return REMOVED;}
                if self.live(b)!=Some(10)||c!=0{self.removed=true;return INVALID;}
                let Some(slot)=self.dsv_slot(d)else{self.removed=true;return INVALID;};
                self.dsvs[slot]=Some(self.depth_generation);OK
            }
            // ClearDepthStencilView: depth-only, full view, exact 0 or 1.
            // The thunk marshals the float bit pattern from XMM3 and the stack tail.
            162 if i==4=>{
                if !self.recordable()||!matches!(c,1|2|3)||(c&2!=0&&!self.stencil_enabled){return self.bind_error();}
                let Some(generation)=self.dsv(b)else{return self.bind_error();};
                let mut raw=[0;24];if !mem.copy_in(e,&mut raw){return self.bind_error();}
                if raw[8..12]!=[0;4]||raw[16..24]!=[0;8]{return self.bind_error();}
                let value=if c&1!=0{match d{0=>0,0x3f800000=>u16::MAX,_=>return self.bind_error()}}else{0};
                match c{1=>self.record(Work::ClearDepth{generation,value}),2=>self.record(Work::ClearStencil{generation,value:raw[0]}),_=>self.record(Work::ClearBoth{generation,depth:value,stencil:raw[0]})}
            }
            163 if i==4=>{
                if !self.recordable()||b>255{return self.bind_error();}
                self.stencil_ref=b as u8;OK
            }
            164 if i==4=>{
                if !self.recordable(){return self.bind_error();}
                if b==0{self.blend=Blend::ONE;return OK;}
                let mut raw=[0;16];if !mem.copy_in(b,&mut raw){return self.bind_error();}
                let Some(blend)=Blend::parse(raw)else{return self.bind_error();};
                self.blend=blend;OK
            }
            168|169 if Self::slot(i).is_some()=>{
                let slot=Self::slot(i).unwrap();let buffer=&mut self.buffers[slot];
                if op==168&&self.removed{return REMOVED;}
                let range=if c==0{None}else{
                    let mut raw=[0;16];if !mem.copy_in(c,&mut raw){return POINTER;}
                    Some((u64::from_le_bytes(raw[..8].try_into().unwrap()),u64::from_le_bytes(raw[8..].try_into().unwrap())))
                };
                if op==168&&d!=0&&!Self::output(mem,d,0){return POINTER;}
                if b!=0||buffer.texture||!matches!(buffer.heap,2|3)
                    ||range.is_some_and(|(begin,end)|end>begin&&end>buffer.size as u64){return INVALID;}
                if op==168{
                    if buffer.maps==u32::MAX{return FAIL;}
                    if buffer.maps==0{
                        let Some(address)=mem.map_resource(slot,&self.storage[slot][..buffer.size])else{return FAIL;};
                        if !mem.validate_mapping(address,buffer.size,true){mem.unmap_resource(address);return FAIL;}
                        buffer.mapped=address;
                    }
                    if d!=0&&!Self::output(mem,d,buffer.mapped){
                        if buffer.maps==0{mem.unmap_resource(buffer.mapped);buffer.mapped=0;}return POINTER;
                    }
                    buffer.maps+=1;OK
                }else{
                    if buffer.maps==0{return INVALID;}
                    if buffer.maps==1{if !mem.unmap_resource(buffer.mapped){return FAIL;}buffer.mapped=0;}
                    buffer.maps-=1;OK
                }
            }
            // Public GetCopyableFootprints slot, optional single-element outputs.
            167 if i==0=>{
                if self.removed{return REMOVED;}
                let mut stack=[0;40];let mut desc=[0;56];
                if !mem.copy_in(d,&mut stack)||!mem.copy_in(b,&mut desc){return POINTER;}
                let wide=|at|u64::from_le_bytes(stack[at..at+8].try_into().unwrap());
                let (base,layouts,rows,row_bytes,total_out)=(wide(0),wide(8),wide(16),wide(24),wide(32));
                let (first,count)=(c as u32,(c>>32)as u32);
                let levels=u32::from(u16::from_le_bytes(desc[30..32].try_into().unwrap()));
                let allow_mips=cfg!(any(feature="dxil-stage-self-test",dxil_stage_host))&&levels>1;
                let budget=if allow_mips{8}else{1};
                let n=if count<=budget{count as usize}else{0};
                let outputs=[(layouts,32*n),(rows,4*n),(row_bytes,8*n),(total_out,8)];
                for (j,&(address,len)) in outputs.iter().enumerate(){
                    if address==0||len==0{continue;}
                    let Some(end)=address.checked_add(len as u64)else{return POINTER;};
                    if !mem.validate(address,len,true){return POINTER;}
                    for &(other,n) in &outputs[..j]{
                        if other!=0&&n!=0&&other.checked_add(n as u64).is_none_or(|e|address<e&&other<end){return POINTER;}
                    }
                }
                let build=||->Option<([[u8;32];8],[u32;8],[u64;8],u64)>{
                    if count>budget||first.checked_add(count)?>if allow_mips{levels}else{1}{return None;}
                    if !allow_mips{let _=copyable_layout(desc,base)?;}
                    let mut result=[[0u8;32];8];let mut heights=[0u32;8];let mut row_sizes=[0u64;8];
                    let mut next=base;let mut end=base;
                    // Validate the source description even for an empty query.
                    for i in 0..n.max(1){
                        let mut selected=desc;
                        if allow_mips{
                            if desc[48..52]!=[0;4]{return None;}
                            let w=u8::try_from(u64::from_le_bytes(desc[16..24].try_into().ok()?)).ok()?;
                            let h=u8::try_from(u32::from_le_bytes(desc[24..28].try_into().ok()?)).ok()?;
                            let l=u8::try_from(levels).ok()?;
                            let sub=if n==0{first.min(levels-1)}else{first+i as u32};
                            let (_,w,h,_)=mip_layout(w,h,u32::from_le_bytes(desc[32..36].try_into().ok()?),l,sub)?;
                            selected[16..24].copy_from_slice(&u64::from(w).to_le_bytes());
                            selected[24..28].copy_from_slice(&u32::from(h).to_le_bytes());
                            selected[30..32].copy_from_slice(&1u16.to_le_bytes());
                        }
                        let (layout,height,row,total)=copyable_layout(selected,next)?;
                        if n==0{break;}
                        result[i]=layout;heights[i]=height;row_sizes[i]=row;
                        end=next.checked_add(total)?;
                        if i+1<n{next=end.checked_add(511)?&!511;}
                    }
                    Some((result,heights,row_sizes,end.checked_sub(base)?))
                };
                let Some((result,heights,row_sizes,total))=build()else{
                    if total_out!=0&&!mem.copy_out(total_out,&u64::MAX.to_le_bytes()){return POINTER;}
                    return INVALID;
                };
                for i in 0..n{
                    for (address,bytes) in [(layouts,&result[i][..]),(rows,&heights[i].to_le_bytes()[..]),(row_bytes,&row_sizes[i].to_le_bytes()[..])]{
                        if address!=0&&!mem.copy_out(address+i as u64*bytes.len()as u64,bytes){return POINTER;}
                    }
                }
                if total_out!=0&&!mem.copy_out(total_out,&total.to_le_bytes()){return POINTER;}
                OK
            }
            // CopyTextureRegion, marshalled by the original Win64 thunk.
            166 if i==4=>{
                if !self.recordable(){return self.bind_error();}
                let (Some(dst),Some(src))=(self.copy_location(mem,b),self.copy_location(mem,d))else{return self.bind_error();};
                let (x,y)=(c as u32,(c>>32)as u32);
                if x>COPY_TEXTURE_LIMIT||y>COPY_TEXTURE_LIMIT{return self.bind_error();}
                let region=if e==0{Region{left:0,top:0,right:src.width,bottom:src.height}}else{
                    let mut raw=[0;24];if !mem.copy_in(e,&mut raw){return self.bind_error();}
                    let word=|at|u32::from_le_bytes(raw[at..at+4].try_into().unwrap());
                    if word(8)!=0||word(20)!=1{return self.bind_error();}
                    let Some(r)=Region::checked_copy(word(0),word(4),word(12),word(16))else{return self.bind_error();};r
                };
                if src.buffer||dst.buffer||self.mip_levels[src.resource.slot]>1||self.mip_levels[dst.resource.slot]>1{
                    if !self.buffer_texture_copy_valid(dst,src,region,x as u8,y as u8){return self.bind_error();}
                    self.record(Work::BufferTextureCopy{dst,src,region,x:x as u8,y:y as u8})
                }else{
                    if dst.offset!=0||src.offset!=0||!self.texture_copy_valid(dst.resource,src.resource,region,x as u8,y as u8){return self.bind_error();}
                    self.record(Work::TextureCopy{dst:dst.resource,src:src.resource,region,x:x as u8,y:y as u8})
                }
            }
            #[cfg(any(feature="win32-d3d12-object-self-test",shader_draw_host))]
            171 if i==0=>{if e!=0{return INVALID;}self.create_guest_pipeline(mem,b,c,d)},
            #[cfg(any(feature="win32-d3d12-object-self-test",shader_draw_host))]
            172 if i==4=>{
                if !self.recordable()||e!=0||self.live(d)!=Some(9){return self.bind_error();}
                let Some(target)=self.resource(b)else{return self.bind_error();};let pipeline=self.pipeline_generation;
                if !self.guest_draw_valid(target,pipeline){return self.bind_error();}
                let mut raw=[0u8;80];if !mem.copy_in(c,&mut raw){return self.bind_error();}
                let regs:[[u32;4];5]=core::array::from_fn(|i|core::array::from_fn(|j|u32::from_le_bytes(raw[16*i+4*j..16*i+4*j+4].try_into().unwrap())));
                if regs.iter().flatten().any(|&x|!f32::from_bits(x).is_finite()){return self.bind_error();}
                // Limit expensive programmed work to four draws per list.
                if self.work[..self.count].iter().filter(|w|matches!(w,Work::Programmed{..})).count()>=4{return self.bind_error();}
                self.record(Work::Programmed{target,pipeline,positions:[regs[0],regs[1],regs[2]],vertex_uniform:regs[3],pixel_uniform:regs[4]})
            },
            #[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
            173 if i==0=>{if e!=0{return INVALID;}self.create_dxil_guest_pipeline(mem,b,c,d)},
            #[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
            174 if i==4=>self.record_dxil_guest_draw(mem,b,c,d,e),
            #[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
            175 if i==0=>{if e!=0{return INVALID;}self.create_dxil_public_pipeline(mem,b,c,d)},
            #[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
            176 if i==0=>self.create_dxil_serialized_root(mem,b,c,d,e),
            #[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
            179 if i==0=>self.create_srv_view(b,c,d),
            #[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
            180 if i==4=>self.bind_srv_heap(mem,b,c),
            #[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
            181 if i==4=>self.bind_srv_table(b,c),
            #[cfg(any(feature="dxil-stage-self-test",dxil_stage_host))]
            182 if i==0=>self.create_sampler(mem,b,c),
            _=>NOT_IMPL,
        }
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    struct M([u8;512]);
    impl ResourceMemory for M{}
    impl UserMemory for M{
        fn validate(&self,a:u64,n:usize,w:bool)->bool{a>=16&&a.checked_add(n as u64).is_some_and(|e|e<=512)&&(!w||a>=128)}
        fn copy_in(&self,a:u64,o:&mut[u8])->bool{if !self.validate(a,o.len(),false){return false;}o.copy_from_slice(&self.0[a as usize..a as usize+o.len()]);true}
        fn copy_out(&mut self,a:u64,b:&[u8])->bool{if !self.validate(a,b.len(),true){return false;}self.0[a as usize..a as usize+b.len()].copy_from_slice(b);true}
    }
    #[cfg(shader_draw_host)]
    #[test]
    fn guest_programmed_pipeline_snapshots_bytecode_and_draw_and_rejects_stale_generation(){
        use crate::shader_stage::FIXTURE;
        let mut d=Objects::new(48,56);let mut m=M([0;512]);
        d.refs[0]=4;d.refs[2]=1;d.refs[4]=1;d.refs[5]=1;
        d.open=true;d.list_epoch=d.epoch;
        d.buffers[0]=Buffer{size:4096,generation:1,texture:true,state:RENDER_TARGET,..Buffer::EMPTY};
        m.0[16..32].copy_from_slice(&PSO);
        m.0[128..136].copy_from_slice(b"SVSHDR01");
        for (at,v) in [(136,192u64),(144,FIXTURE.len()as u64),(152,192),(160,FIXTURE.len()as u64)]{m.0[at..at+8].copy_from_slice(&v.to_le_bytes());}
        m.0[192..192+FIXTURE.len()].copy_from_slice(FIXTURE);
        assert_eq!(d.call(&mut m,171,[48,128,16,176,0]),OK);
        assert_eq!(u64::from_le_bytes(m.0[176..184].try_into().unwrap()),d.address(9));
        let pipeline=d.address(9);let list=d.address(4);let resource=d.address(5);let queue=d.address(2);
        m.0[192..192+FIXTURE.len()].fill(0);
        let regs=[[-0.875f32,0.875,0.0,1.0],[0.375,0.875,0.0,1.0],[-0.875,-0.375,0.0,1.0],[0.125,-0.125,0.0,0.0],[0.25,0.125,0.5,0.25]];
        for (i,v) in regs.iter().flatten().enumerate(){m.0[280+4*i..284+4*i].copy_from_slice(&v.to_bits().to_le_bytes());}
        assert_eq!(d.call(&mut m,172,[list,resource,280,pipeline,0]),OK);
        m.0[280..360].fill(0xff);
        assert_eq!(d.call(&mut m,123,[list,0,0,0,0]),OK);
        m.0[384..392].copy_from_slice(&list.to_le_bytes());
        assert_eq!(d.call(&mut m,125,[queue,1,384,0,0]),OK);
        assert_eq!(d.submitted,1);
        for y in 0..32{for x in 0..32{
            let expected=if x>=4&&y>=4&&x+y<=27{let r=((x+8)*255+16)/32;let g=((y+4)*255+16)/32;r.min(255)as u32|((g.min(255)as u32)<<8)|(128<<16)|(64<<24)}else{0};
            let i=4*(y*32+x);assert_eq!(&d.storage[0][i..i+4],&expected.to_le_bytes());
        }}
        let saved=d.storage[0].to_vec();assert_eq!(d.call(&mut m,110,[pipeline,0,0,0,0]),0);
        assert_eq!(d.call(&mut m,125,[queue,1,384,0,0]),REMOVED);
        assert_eq!(d.submitted,1);assert_eq!(&d.storage[0],&saved[..]);assert!(d.guest_pipeline.is_none());
    }
    struct MappedMemory{base:M,pages:[[u8;BUFFER_CAPACITY];RESOURCE_SLOTS],active:[bool;RESOURCE_SLOTS],mapped_len:[usize;RESOURCE_SLOTS],pool:GraphicsPagePool}
    impl MappedMemory{
        fn new()->Self{Self{base:M([0;512]),pages:[[0;BUFFER_CAPACITY];RESOURCE_SLOTS],active:[false;RESOURCE_SLOTS],mapped_len:[0;RESOURCE_SLOTS],pool:GraphicsPagePool::new()}}
        fn span(&self,a:u64,n:usize)->Option<(usize,usize)>{
            (0..RESOURCE_SLOTS).find_map(|slot|{let base=4096+slot as u64*65536;
                (self.active[slot]&&a>=base&&a.checked_add(n as u64).is_some_and(|e|e<=base+self.mapped_len[slot] as u64)).then_some((slot,a.wrapping_sub(base)as usize))})
        }
    }
    impl UserMemory for MappedMemory{
        fn validate(&self,a:u64,n:usize,w:bool)->bool{self.base.validate(a,n,w)||self.span(a,n).is_some()}
        fn copy_in(&self,a:u64,out:&mut[u8])->bool{
            if let Some((s,o))=self.span(a,out.len()){out.copy_from_slice(&self.pages[s][o..o+out.len()]);true}else{self.base.copy_in(a,out)}
        }
        fn copy_out(&mut self,a:u64,b:&[u8])->bool{
            if let Some((s,o))=self.span(a,b.len()){self.pages[s][o..o+b.len()].copy_from_slice(b);true}else{self.base.copy_out(a,b)}
        }
    }
    impl ResourceMemory for MappedMemory{
        fn map_resource(&mut self,s:usize,initial:&[u8])->Option<u64>{
            if s>=RESOURCE_SLOTS||self.active[s]||initial.is_empty()||initial.len()>BUFFER_CAPACITY{return None;}
            self.pool.reserve(s,initial.len().div_ceil(COPY_CHUNK))?;
            self.pages[s].fill(0);self.pages[s][..initial.len()].copy_from_slice(initial);self.active[s]=true;self.mapped_len[s]=initial.len().div_ceil(COPY_CHUNK)*COPY_CHUNK;Some(4096+s as u64*65536)
        }
        fn unmap_resource(&mut self,a:u64)->bool{
            let Some(s)=(0..RESOURCE_SLOTS).find(|&s|a==4096+s as u64*65536&&self.active[s])else{return false;};
            if !self.pool.release(s){return false;}
            self.active[s]=false;self.mapped_len[s]=0;self.pages[s].fill(0);true
        }
    }
    fn create_heap_buffer(d:&mut Objects,m:&mut MappedMemory,heap:u32,state:u32)->u64{
        create_sized_heap_buffer(d,m,heap,state,256)
    }
    fn create_sized_heap_buffer(d:&mut Objects,m:&mut MappedMemory,heap:u32,state:u32,size:u64)->u64{
        m.base.0[32..48].copy_from_slice(&RESOURCE);m.base.0[160..180].fill(0);
        for (at,v) in [(160,heap),(172,1),(176,1)]{m.base.0[at..at+4].copy_from_slice(&v.to_le_bytes());}
        m.base.0[192..248].fill(0);
        for (at,v) in [(192,1u32),(216,1),(220,0x10001),(228,1),(236,1)]{m.base.0[at..at+4].copy_from_slice(&v.to_le_bytes());}
        m.base.0[208..216].copy_from_slice(&size.to_le_bytes());m.base.0[256..288].fill(0);
        m.base.0[256..260].copy_from_slice(&state.to_le_bytes());m.base.0[272..280].copy_from_slice(&32u64.to_le_bytes());m.base.0[280..288].copy_from_slice(&128u64.to_le_bytes());
        d.call(m,170,[d.device,160,192,256,0])
    }
    fn create_color_texture(d:&mut Objects,m:&mut MappedMemory,width:u32,height:u32,flags:u32)->u64{
        create_formatted_texture(d,m,width,height,flags,28)
    }
    fn create_formatted_texture(d:&mut Objects,m:&mut MappedMemory,width:u32,height:u32,flags:u32,format:u32)->u64{
        m.base.0[32..48].copy_from_slice(&RESOURCE);
        m.base.0[160..180].fill(0);
        for at in [160,172,176]{m.base.0[at..at+4].copy_from_slice(&1u32.to_le_bytes());}
        query_description(&mut m.base,width,height);
        m.base.0[288..292].copy_from_slice(&format.to_le_bytes());
        m.base.0[304..308].copy_from_slice(&flags.to_le_bytes());
        d.call(m,129,[d.device,160,256,32,128])
    }
    #[test]fn color_formats_exact_footprints_and_raw_copy_chains(){
        for (format,bpp) in [(28u32,4usize),(87,4),(49,2),(61,1)]{
            let mut d=Objects::new(16,24);d.refs[0]=1;let mut m=MappedMemory::new();
            assert_eq!(create_formatted_texture(&mut d,&mut m,13,7,0,format),OK);
            assert_eq!(create_formatted_texture(&mut d,&mut m,9,5,0,format),OK);
            assert_eq!(create_sized_heap_buffer(&mut d,&mut m,1,COMMON,8192),OK);
            let a=d.resource(d.address(5)).unwrap();let b=d.resource(d.address(7)).unwrap();let buf=d.resource(d.address(12)).unwrap();
            let ap=d.texture_location(a).unwrap();let bp=d.texture_location(b).unwrap();
            assert_eq!((ap.format,ap.pitch,d.buffers[0].size),(format,13*bpp,13*7*bpp));
            query_description(&mut m.base,13,7);
            m.base.0[288..292].copy_from_slice(&format.to_le_bytes());
            m.base.0[304..308].fill(0);
            query_arguments(&mut m.base,512,15);
            assert_eq!(d.call(&mut m,167,[16,256,1<<32,320,0]),OK);
            assert_eq!(u32::from_le_bytes(m.base.0[136..140].try_into().unwrap()),format);
            assert_eq!(u64::from_le_bytes(m.base.0[168..176].try_into().unwrap()),(13*bpp)as u64);
            assert_eq!(u64::from_le_bytes(m.base.0[176..184].try_into().unwrap()),(6*256+13*bpp)as u64);
            let src=CopyLocation{resource:buf,offset:0,pitch:256,width:13,height:7,format,buffer:true};
            let dst=CopyLocation{resource:buf,offset:4096,pitch:256,width:9,height:5,format,buffer:true};
            let whole=Region::checked(0,0,13,7).unwrap();
            let crop=Region::checked(3,2,12,7).unwrap();
            let out=Region::checked(0,0,9,5).unwrap();
            let wrong=if format==28{87}else{28};
            assert!(!d.buffer_texture_copy_valid(ap,CopyLocation{format:wrong,..src},whole,0,0));
            // Public placed-footprint decoding must retain the advertised format.
            footprint_location(&mut m.base,176,d.address(12),0,13,7,256);
            m.base.0[200..204].copy_from_slice(&format.to_le_bytes());
            assert_eq!(d.copy_location(&m,176),Some(src));
            d.storage[2].fill(0x5a);
            for y in 0..7{for x in 0..13*bpp{d.storage[2][y*256+x]=(x+17*y)as u8;}}
            let before=d.storage[2].to_vec();
            d.open=true;
            for w in [
                Work::Barrier{resource:a,before:COMMON,after:COPY_DEST},
                Work::BufferTextureCopy{dst:ap,src,region:whole,x:0,y:0},
                Work::Barrier{resource:a,before:COPY_DEST,after:COPY_SOURCE},
                Work::Barrier{resource:b,before:COMMON,after:COPY_DEST},
                Work::TextureCopy{dst:b,src:a,region:crop,x:0,y:0},
                Work::Barrier{resource:b,before:COPY_DEST,after:COPY_SOURCE},
                Work::Barrier{resource:buf,before:COPY_SOURCE,after:COPY_DEST},
                Work::BufferTextureCopy{dst,src:bp,region:out,x:0,y:0}
            ]{assert_eq!(d.record(w),OK);}
            assert!(d.execute_work());
            for j in 0..8192{
                let expected=if j>=4096&&(j-4096)/256<5&&(j-4096)%256<9*bpp{
                    before[((j-4096)/256+2)*256+(j-4096)%256+3*bpp]
                }else{before[j]};
                assert_eq!(d.storage[2][j],expected,"format={format} byte={j}");
            }
            assert!(d.storage[0][13*7*bpp..].iter().all(|&v|v==0));
            assert!(d.storage[1][9*5*bpp..].iter().all(|&v|v==0));
        }
    }
    #[test]fn reject_unsupported_color_formats_and_cross_format_copies(){
        for format in [0,27,45,55,71,88,103,u32::MAX]{
            let mut d=Objects::new(16,24);d.refs[0]=1;let mut m=MappedMemory::new();
            assert_eq!(create_formatted_texture(&mut d,&mut m,13,7,0,format),INVALID);
            assert_eq!(d.refs[5],0);
        }
        for format in [87,49,61]{
            let mut d=Objects::new(16,24);d.refs[0]=1;let mut m=MappedMemory::new();
            assert_eq!(create_formatted_texture(&mut d,&mut m,32,32,1,format),INVALID);
            assert_eq!(create_formatted_texture(&mut d,&mut m,8,8,0,format),OK);
            assert_eq!(create_formatted_texture(&mut d,&mut m,8,8,0,28),OK);
            let a=d.resource(d.address(5)).unwrap();let b=d.resource(d.address(7)).unwrap();
            assert!(!d.texture_copy_valid(b,a,Region::checked(0,0,8,8).unwrap(),0,0));
            assert!(!d.texture_copy_valid(a,b,Region::checked(0,0,8,8).unwrap(),0,0));
        }
    }
    #[test]fn backing_spans_resize_compact_and_scrub_without_touching_peers(){
        let mut store=BackingStore::new();let mut scratch=BackingStore::new();
        assert!(store.empty());assert!(store.plan(0,0).is_none());assert!(store.plan(0,BUFFER_CAPACITY+1).is_none());
        for (slot,size) in [(0,8192),(1,16384),(2,4097)]{
            let span=store.plan(slot,size).unwrap();store.install(slot,span);store[slot].fill((slot+1)as u8);
            assert_eq!(store[slot].len(),size.div_ceil(COPY_CHUNK)*COPY_CHUNK);
        }
        let old=store.slots[1].unwrap();store.release(0);store.compact();
        assert_ne!(store.slots[1],Some(old));assert!(store[1].iter().all(|&x|x==2));assert!(store[2].iter().all(|&x|x==3));
        assert!(store.bytes[6*COPY_CHUNK..].iter().all(|&x|x==0));
        let span=store.plan(0,16384).unwrap();store.install(0,span);
        assert!(store[0].iter().all(|&x|x==0));
        scratch.snapshot(&store);let (dst,src)=scratch.pair(0,1).unwrap();dst.copy_from_slice(src);
        assert!(store[0].iter().all(|&x|x==0));assert!(scratch[0].iter().all(|&x|x==2));
        scratch.clear();assert!(scratch.empty());
        assert!(store[1].iter().all(|&x|x==2));assert!(store[2].iter().all(|&x|x==3));
        store.clear();assert!(store.empty());
    }
    #[test]fn committed_resource_size_leases_and_scratch_retirement(){
        let mut d=Objects::new(16,24);d.refs[0]=1;d.storage.clear();let mut m=MappedMemory::new();
        assert_eq!(create_sized_heap_buffer(&mut d,&mut m,1,COMMON,1),OK);
        assert_eq!(create_sized_heap_buffer(&mut d,&mut m,1,COMMON,4097),OK);
        assert_eq!(create_sized_heap_buffer(&mut d,&mut m,1,COMMON,16384),OK);
        assert_eq!((d.storage[0].len(),d.storage[1].len(),d.storage[2].len()),(4096,8192,16384));
        let a=d.resource(d.address(5)).unwrap();let b=d.resource(d.address(7)).unwrap();
        d.storage[0][0]=0x9a;d.open=true;
        assert_eq!(d.record(Work::Copy{dst:b,src:a,dst_offset:4096,src_offset:0,len:1}),OK);
        assert!(d.execute_work());assert!(d.scratch.empty());assert_eq!(d.storage[1][4096],0x9a);
        assert_eq!(d.call(&mut m,110,[d.address(5),0,0,0,0]),0);
        assert!(d.storage[0].is_empty());assert_eq!(d.storage[1][4096],0x9a);
        assert_eq!(create_sized_heap_buffer(&mut d,&mut m,1,COMMON,8193),OK);
        assert_eq!(d.storage[0].len(),12288);assert!(d.storage[0].iter().all(|&x|x==0));
        assert!(!d.current(a));assert_eq!(d.storage[1][4096],0x9a);
    }
    #[test]fn large_texture_exact_aligned_footprints_and_eight_page_round_trip(){
        for (format,bpp,width,height,pitch) in [(28u32,4usize,128u8,64u8,512usize),(87,4,65,64,512),(49,2,128,128,256),(61,1,128,128,256)]{
            let mut d=Objects::new(16,24);d.refs[0]=1;let mut m=MappedMemory::new();
            assert_eq!(create_formatted_texture(&mut d,&mut m,width.into(),height.into(),0,format),OK);
            assert_eq!(create_sized_heap_buffer(&mut d,&mut m,2,GENERIC_READ,32768),OK);
            assert_eq!(create_sized_heap_buffer(&mut d,&mut m,3,COPY_DEST,32768),OK);
            let t=d.resource(d.address(5)).unwrap();let u=d.resource(d.address(7)).unwrap();let v=d.resource(d.address(12)).unwrap();
            let tex=d.texture_location(t).unwrap();let row=usize::from(width)*bpp;
            let src=CopyLocation{resource:u,offset:0,pitch,width,height,format,buffer:true};
            let dst=CopyLocation{resource:v,..src};let region=Region::checked_copy(0,0,width.into(),height.into()).unwrap();
            query_description(&mut m.base,width.into(),height.into());
            m.base.0[288..292].copy_from_slice(&format.to_le_bytes());m.base.0[304..308].fill(0);
            query_arguments(&mut m.base,0,15);
            assert_eq!(d.call(&mut m,167,[16,256,1<<32,320,0]),OK);
            assert_eq!(u32::from_le_bytes(m.base.0[152..156].try_into().unwrap()),pitch as u32);
            assert_eq!(u64::from_le_bytes(m.base.0[168..176].try_into().unwrap()),row as u64);
            assert_eq!(u64::from_le_bytes(m.base.0[176..184].try_into().unwrap()),((usize::from(height)-1)*pitch+row)as u64);
            assert_eq!(tex.pitch,row);assert_eq!(d.buffers[0].size,row*usize::from(height));
            assert!(!d.buffer_texture_copy_valid(tex,src,region,1,0));
            assert!(!d.buffer_texture_copy_valid(tex,CopyLocation{pitch:pitch-128,..src},region,0,0));
            assert_eq!(d.call(&mut m,168,[d.address(7),0,0,128,0]),OK);
            assert_eq!(d.call(&mut m,168,[d.address(12),0,0,136,0]),OK);
            let up=u64::from_le_bytes(m.base.0[128..136].try_into().unwrap());
            let mut payload=[0u8;32768];for (i,b) in payload.iter_mut().enumerate(){*b=(i^(i>>8)^0x65)as u8;}
            assert!(m.write_mapping(up,&payload));
            d.refs[2]=1;d.refs[3]=2;d.refs[4]=1;d.open=true;d.list_epoch=d.epoch;
            for w in [Work::Barrier{resource:t,before:COMMON,after:COPY_DEST},Work::BufferTextureCopy{dst:tex,src,region,x:0,y:0},
                Work::Barrier{resource:t,before:COPY_DEST,after:COPY_SOURCE},Work::BufferTextureCopy{dst,src:tex,region,x:0,y:0}]{assert_eq!(d.record(w),OK);}
            d.open=false;m.base.0[400..408].copy_from_slice(&d.address(4).to_le_bytes());
            assert_eq!(d.call(&mut m,125,[d.address(2),1,400,0,0]),OK);
            for i in 0..32768{assert_eq!(m.pages[2][i],if i%pitch<row&&i/pitch<usize::from(height){payload[i]}else{0});}
            assert!(d.scratch.empty());assert!(d.clear(&mut m));assert!(m.pool.empty());
        }
    }
    #[test]fn full_64_square_texture_four_page_round_trip(){
        for (format,bpp) in [(28u32,4usize),(87,4),(49,2),(61,1)]{
            let mut d=Objects::new(16,24);d.refs[0]=1;let mut m=MappedMemory::new();
            assert_eq!(create_formatted_texture(&mut d,&mut m,64,64,0,format),OK);
            assert_eq!(create_sized_heap_buffer(&mut d,&mut m,2,GENERIC_READ,16384),OK);
            assert_eq!(create_sized_heap_buffer(&mut d,&mut m,3,COPY_DEST,16384),OK);
            let t=d.resource(d.address(5)).unwrap();let u=d.resource(d.address(7)).unwrap();let v=d.resource(d.address(12)).unwrap();
            let tex=d.texture_location(t).unwrap();
            let src=CopyLocation{resource:u,offset:0,pitch:256,width:64,height:64,format,buffer:true};
            let dst=CopyLocation{resource:v,..src};
            let region=Region::checked_copy(0,0,64,64).unwrap();
            assert!(Region::checked(0,0,64,64).is_none());
            assert_eq!(tex.pitch,64*bpp);assert_eq!(d.buffers[0].size,4096*bpp);
            query_description(&mut m.base,64,64);
            m.base.0[288..292].copy_from_slice(&format.to_le_bytes());m.base.0[304..308].fill(0);
            query_arguments(&mut m.base,0,15);
            assert_eq!(d.call(&mut m,167,[16,256,1<<32,320,0]),OK);
            assert_eq!(u64::from_le_bytes(m.base.0[168..176].try_into().unwrap()),(64*bpp)as u64);
            assert_eq!(u64::from_le_bytes(m.base.0[176..184].try_into().unwrap()),(63*256+64*bpp)as u64);
            assert_eq!(d.call(&mut m,168,[d.address(7),0,0,128,0]),OK);
            assert_eq!(d.call(&mut m,168,[d.address(12),0,0,136,0]),OK);
            let up=u64::from_le_bytes(m.base.0[128..136].try_into().unwrap());
            let mut payload=[0u8;16384];
            for (i,b) in payload.iter_mut().enumerate(){*b=(i^(i>>8)^0xb5)as u8;}
            assert!(m.write_mapping(up,&payload));
            assert!(!d.buffer_texture_copy_valid(tex,src,region,1,0));
            assert!(!d.buffer_texture_copy_valid(tex,CopyLocation{offset:512,..src},region,0,0));
            d.refs[2]=1;d.refs[3]=2;d.refs[4]=1;d.open=true;d.list_epoch=d.epoch;
            for w in [Work::Barrier{resource:t,before:COMMON,after:COPY_DEST},
                Work::BufferTextureCopy{dst:tex,src,region,x:0,y:0},
                Work::Barrier{resource:t,before:COPY_DEST,after:COPY_SOURCE},
                Work::BufferTextureCopy{dst,src:tex,region,x:0,y:0}]{
                assert_eq!(d.record(w),OK);
            }
            d.open=false;m.base.0[400..408].copy_from_slice(&d.address(4).to_le_bytes());
            let q=d.address(2);assert_eq!(d.call(&mut m,125,[q,1,400,0,0]),OK);
            for i in 0..16384{
                assert_eq!(m.pages[2][i],if i%256<64*bpp{payload[i]}else{0},"format={format} byte={i}");
            }
            assert!(d.clear(&mut m));assert!(m.pool.empty());
        }
    }
    #[test]fn variable_texture_construction_and_copy_only_contract(){
        for (w,h,flags,expected) in [(1,1,0,OK),(13,7,0,OK),(32,32,0,OK),(32,32,1,OK),
            (33,7,0,OK),(7,33,0,OK),(64,64,0,OK),(0,7,0,INVALID),(65,7,0,OK),(7,65,0,OK),(128,64,0,OK),(64,128,0,OK),(128,65,0,INVALID),(128,128,0,INVALID),(129,7,0,INVALID),(7,129,0,INVALID),(64,64,1,INVALID),(13,7,1,INVALID),(32,32,2,INVALID)]{
            let mut d=Objects::new(16,24);d.refs[0]=1;let mut m=MappedMemory::new();
            assert_eq!(create_color_texture(&mut d,&mut m,w,h,flags),expected);
            if expected==OK{
                let tex=d.resource(d.address(5)).unwrap();let p=d.texture_location(tex).unwrap();
                assert_eq!((p.width,p.height,p.pitch),(w as u8,h as u8,w as usize*4));
                assert_eq!(d.buffers[0].size,(w*h*4)as usize);
                assert_eq!(d.buffers[0].rt_allowed,flags==1);
                assert_eq!(d.call(&mut m,168,[d.address(5),0,0,128,0]),INVALID);
                d.open=true;
                assert_eq!(d.record(Work::Barrier{resource:tex,before:COMMON,after:RENDER_TARGET}),OK);
                assert_eq!(d.execute_work(),flags==1);
            }else{assert_eq!(d.refs[5],0);assert_eq!(&m.base.0[128..136],&[0;8]);}
        }
    }
    #[test]fn variable_texture_mixed_pitch_chain_and_rollback(){
        let mut d=Objects::new(16,24);d.refs[0]=1;let mut m=MappedMemory::new();
        assert_eq!(create_color_texture(&mut d,&mut m,13,7,0),OK);
        assert_eq!(create_color_texture(&mut d,&mut m,9,5,0),OK);
        assert_eq!(create_sized_heap_buffer(&mut d,&mut m,1,COMMON,8192),OK);
        let a=d.resource(d.address(5)).unwrap();let b=d.resource(d.address(7)).unwrap();let buf=d.resource(d.address(12)).unwrap();
        let ap=d.texture_location(a).unwrap();let bp=d.texture_location(b).unwrap();
        let src=CopyLocation{resource:buf,offset:0,pitch:256,width:13,height:7,format:28,buffer:true};
        let dst=CopyLocation{resource:buf,offset:4096,pitch:256,width:9,height:5,format:28,buffer:true};
        d.storage[2].fill(0x5a);
        for y in 0..7{for x in 0..13{
            let j=y*256+x*4;d.storage[2][j..j+4].copy_from_slice(&[x as u8,y as u8,0x81,0xff]);
        }}
        let before=d.storage[2].to_vec();
        let whole=Region::checked(0,0,13,7).unwrap();
        let crop=Region::checked(3,2,12,7).unwrap();
        let out=Region::checked(0,0,9,5).unwrap();
        assert!(!d.texture_copy_valid(b,a,whole,0,0));
        assert!(!d.texture_copy_valid(b,a,crop,1,0));
        assert!(!d.buffer_texture_copy_valid(bp,src,whole,0,0));
        d.open=true;
        for w in [
            Work::Barrier{resource:a,before:COMMON,after:COPY_DEST},
            Work::BufferTextureCopy{dst:ap,src,region:whole,x:0,y:0},
            Work::Barrier{resource:a,before:COPY_DEST,after:COPY_SOURCE},
            Work::Barrier{resource:b,before:COMMON,after:COPY_DEST},
            Work::TextureCopy{dst:b,src:a,region:crop,x:0,y:0},
            Work::Barrier{resource:b,before:COPY_DEST,after:COPY_SOURCE},
            Work::Barrier{resource:buf,before:COPY_SOURCE,after:COPY_DEST},
            Work::BufferTextureCopy{dst,src:bp,region:out,x:0,y:0}
        ]{assert_eq!(d.record(w),OK);}
        // An invalid trailing state transition must roll back all three images.
        assert_eq!(d.record(Work::Barrier{resource:b,before:COPY_SOURCE,after:RENDER_TARGET}),OK);
        assert!(!d.execute_work());assert_eq!(&d.storage[2],&before[..]);
        assert!(d.storage[0].iter().chain(d.storage[1].iter()).all(|&x|x==0));
        d.count-=1;assert!(d.execute_work());
        for y in 0..5{for x in 0..9{
            let j=4096+y*256+x*4;
            assert_eq!(&d.storage[2][j..j+4],&[(x+3)as u8,(y+2)as u8,0x81,0xff]);
        }}
        for j in 0..8192{
            if j>=4096&&(j-4096)/256<5&&(j-4096)%256<36{continue;}
            assert_eq!(d.storage[2][j],before[j]);
        }
        assert!(d.storage[0][13*7*4..].iter().all(|&v|v==0));
        assert!(d.storage[1][9*5*4..].iter().all(|&v|v==0));
    }
    #[test]fn graphics_pool_fragmentation_exhaustion_and_reuse(){
        let mut pool=GraphicsPagePool::new();
        assert!(pool.empty());assert!(pool.reserve(3,1).is_none());
        assert!(pool.reserve(0,0).is_none());assert!(pool.reserve(0,9).is_none());
        let a=pool.reserve(0,7).unwrap();
        let b=pool.reserve(1,8).unwrap();
        assert!(pool.reserve(0,1).is_none());
        assert!(pool.reserve(2,2).is_none());
        assert_eq!(pool.lease(0),Some(a));assert_eq!(pool.lease(1),Some(b));
        assert!(pool.reserve(2,1).is_some());assert!(pool.release(0));
        assert!(!pool.release(0));assert!(pool.release(2));
        let c=pool.reserve(2,8).unwrap();
        assert_eq!(&c.indices[..8],&[0,1,2,3,4,5,6,15]);
        for i in &c.indices[..c.pages]{assert!(!b.indices[..b.pages].contains(i));}
        assert!(pool.release(1));assert!(pool.release(2));assert!(pool.empty());
    }
    #[test]fn eight_page_resources_exhaust_pool_and_reuse_without_disclosure(){
        let mut d=Objects::new(16,24);d.refs[0]=1;let mut m=MappedMemory::new();
        assert_eq!(create_sized_heap_buffer(&mut d,&mut m,2,GENERIC_READ,32768),OK);
        assert_eq!(create_sized_heap_buffer(&mut d,&mut m,3,COPY_DEST,32768),OK);
        assert_eq!(create_sized_heap_buffer(&mut d,&mut m,2,GENERIC_READ,8192),OK);
        let a=d.address(5);let b=d.address(7);let c=d.address(12);
        assert_eq!(d.call(&mut m,168,[a,0,0,128,0]),OK);
        assert_eq!(d.call(&mut m,168,[b,0,0,136,0]),OK);
        assert_eq!(d.call(&mut m,168,[c,0,0,144,0]),FAIL);
        assert_eq!(d.buffers[2].maps,0);
        let src=u64::from_le_bytes(m.base.0[128..136].try_into().unwrap());
        let dst=u64::from_le_bytes(m.base.0[136..144].try_into().unwrap());
        assert!(m.validate(src+32767,1,true));assert!(!m.validate(src+32768,1,false));
        let mut payload=[0u8;32768];
        for (i,v) in payload.iter_mut().enumerate(){*v=(i^(i>>8)^0x79)as u8;}
        assert!(m.write_mapping(src,&payload));
        let ar=d.resource(a).unwrap();let br=d.resource(b).unwrap();
        let av=d.va(0);let bv=d.va(1);
        assert_eq!(d.resolve_range(av+32767,1).unwrap().resource,ar);
        assert_eq!(d.resolve_range(bv+32767,1).unwrap().resource,br);
        assert!(d.resolve_range(av+32767,2).is_none());
        d.refs[2]=1;d.refs[3]=2;d.refs[4]=1;d.open=true;d.list_epoch=d.epoch;
        assert_eq!(d.record(Work::Copy{dst:br,src:ar,dst_offset:0,src_offset:0,len:32768}),OK);
        d.open=false;m.base.0[400..408].copy_from_slice(&d.address(4).to_le_bytes());
        let q=d.address(2);assert_eq!(d.call(&mut m,125,[q,1,400,0,0]),OK);
        assert_eq!(&m.pages[1][..],&payload[..]);
        assert_eq!(d.call(&mut m,169,[a,0,0,0,0]),OK);
        assert!(!m.validate(src+28672,1,false));
        assert_eq!(d.call(&mut m,168,[c,0,0,144,0]),OK);
        let new=u64::from_le_bytes(m.base.0[144..152].try_into().unwrap());
        assert!(m.validate(new+8191,1,true));assert!(!m.validate(new+8192,1,false));
        assert!(m.pages[2].iter().all(|&v|v==0));assert_eq!(&m.pages[1][..],&payload[..]);
        assert!(d.clear(&mut m));assert!(m.pool.empty());
        assert!(m.pages.iter().flatten().all(|&v|v==0));
    }
    #[test]fn full_texture_two_page_upload_and_readback(){
        let mut d=Objects::new(16,24);d.refs[0]=1;let mut m=MappedMemory::new();
        assert_eq!(create_sized_heap_buffer(&mut d,&mut m,2,GENERIC_READ,32769),INVALID);
        assert_eq!(create_sized_heap_buffer(&mut d,&mut m,2,GENERIC_READ,8192),OK);
        assert_eq!(create_sized_heap_buffer(&mut d,&mut m,3,COPY_DEST,8064),OK);
        let u=d.address(5);let r=d.address(7);let t=d.address(12);
        assert_eq!(create_heap_buffer(&mut d,&mut m,1,COMMON),OK);
        let texture=d.resource(t).unwrap();
        d.buffers[2].texture=true;d.buffers[2].size=4096;d.buffers[2].width=32;d.buffers[2].height=32;d.buffers[2].rt_allowed=true;
        assert_eq!(d.call(&mut m,168,[u,0,0,128,0]),OK);
        assert_eq!(d.call(&mut m,168,[r,0,0,136,0]),OK);
        let up=u64::from_le_bytes(m.base.0[128..136].try_into().unwrap());
        let down=u64::from_le_bytes(m.base.0[136..144].try_into().unwrap());
        assert!(m.validate(up+8191,1,true));assert!(!m.validate(up+8192,1,false));
        let mut payload=[0u8;8192];
        for (i,b) in payload.iter_mut().enumerate(){*b=(i^(i>>8)) as u8;}
        assert!(m.write_mapping(up,&payload));
        let src=CopyLocation{resource:d.resource(u).unwrap(),offset:0,pitch:256,width:32,height:32,format:28,buffer:true};
        let dst=CopyLocation{resource:d.resource(r).unwrap(),..src};
        let tex=CopyLocation::texture(texture);
        let region=Region::checked(0,0,32,32).unwrap();
        d.refs[2]=1;d.refs[3]=2;d.refs[4]=1;d.open=true;d.list_epoch=d.epoch;
        assert_eq!(d.record(Work::Barrier{resource:texture,before:COMMON,after:COPY_DEST}),OK);
        assert_eq!(d.record(Work::BufferTextureCopy{dst:tex,src,region,x:0,y:0}),OK);
        assert_eq!(d.record(Work::Barrier{resource:texture,before:COPY_DEST,after:COPY_SOURCE}),OK);
        assert_eq!(d.record(Work::BufferTextureCopy{dst,src:tex,region,x:0,y:0}),OK);
        d.open=false;m.base.0[400..408].copy_from_slice(&d.address(4).to_le_bytes());
        let q=d.address(2);assert_eq!(d.call(&mut m,125,[q,1,400,0,0]),OK);
        let mut out=[0u8;8192];assert!(m.read_mapping(down,&mut out[..8064]));
        for y in 0..32{assert_eq!(&out[y*256..y*256+128],&payload[y*256..y*256+128]);assert!(out[y*256+128..(y+1)*256].iter().all(|&v|v==0));}
        assert!(d.clear(&mut m));assert!(!m.validate(up+4096,1,false));assert!(!m.validate(down+4096,1,false));
        assert!(m.pages.iter().flatten().all(|&v|v==0));
    }
    #[test]fn three_live_resources_mapped_texture_chain_and_stale_rollback(){
        // All immutable mock COM identities lie in the read-only address range.
        let mut d=Objects::new(16,24);d.refs[0]=1;let mut m=MappedMemory::new();
        assert_eq!(create_heap_buffer(&mut d,&mut m,2,GENERIC_READ),OK);
        let upload=d.resource(d.address(5)).unwrap();
        // Allocate a DEFAULT texture through the public constructor.
        assert_eq!(create_heap_buffer(&mut d,&mut m,1,COMMON),OK);
        let placeholder=d.address(7);
        assert_eq!(d.call(&mut m,110,[placeholder,0,0,0,0]),0);
        m.base.0[192..248].fill(0);
        for (at,v) in [(192,3u32),(216,32),(220,0x10001),(224,28),(228,1),(240,1)]{m.base.0[at..at+4].copy_from_slice(&v.to_le_bytes());}
        m.base.0[208..216].copy_from_slice(&32u64.to_le_bytes());
        assert_eq!(d.call(&mut m,170,[16,160,192,256,0]),OK);
        let texture=d.resource(placeholder).unwrap();
        assert_eq!(create_heap_buffer(&mut d,&mut m,3,COPY_DEST),OK);
        let readback=d.resource(d.address(12)).unwrap();
        assert_eq!(readback.slot,2);
        assert_eq!(create_heap_buffer(&mut d,&mut m,1,COMMON),FAIL);
        assert_eq!(&m.base.0[128..136],&[0;8]);
        let u=d.address(5);let r=d.address(12);
        assert_eq!(d.call(&mut m,168,[u,0,0,128,0]),OK);
        assert_eq!(d.call(&mut m,168,[r,0,0,136,0]),OK);
        let uptr=u64::from_le_bytes(m.base.0[128..136].try_into().unwrap());
        let rptr=u64::from_le_bytes(m.base.0[136..144].try_into().unwrap());
        assert_ne!(uptr,rptr);
        let pixels=[1u8,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16];
        let src=CopyLocation{resource:upload,offset:0,pitch:256,width:4,height:1,format:28,buffer:true};
        let dst=CopyLocation{resource:readback,..src};
        let tex=CopyLocation::texture(texture);
        let region=Region::checked(0,0,4,1).unwrap();
        let crop=Region::checked(2,3,6,4).unwrap();
        d.refs[2]=1;d.refs[3]=2;d.refs[4]=1;d.open=true;d.list_epoch=d.epoch;
        assert_eq!(d.record(Work::Barrier{resource:texture,before:COMMON,after:COPY_DEST}),OK);
        assert_eq!(d.record(Work::BufferTextureCopy{dst:tex,src,region,x:2,y:3}),OK);
        assert_eq!(d.record(Work::Barrier{resource:texture,before:COPY_DEST,after:COPY_SOURCE}),OK);
        assert_eq!(d.record(Work::BufferTextureCopy{dst,src:tex,region:crop,x:0,y:0}),OK);
        d.open=false;
        assert!(m.copy_out(uptr,&pixels));
        assert!(m.pages[2].iter().all(|&v|v==0));
        m.base.0[400..408].copy_from_slice(&d.address(4).to_le_bytes());
        let q=d.address(2);
        assert_eq!(d.call(&mut m,125,[q,1,400,0,0]),OK);
        assert_eq!(&m.pages[2][..16],&pixels);
        assert!(m.pages[2][16..].iter().all(|&v|v==0));
        let old=d.va(2);
        assert_eq!(d.call(&mut m,110,[r,0,0,0,0]),0);
        assert!(!m.validate(rptr,1,false));
        assert_eq!(create_heap_buffer(&mut d,&mut m,3,COPY_DEST),OK);
        assert!(d.resolve_range(old,1).is_none());
        assert_ne!(d.resource(r).unwrap().generation,readback.generation);
        // A valid first write followed by a stale destination must not commit.
        d.reset_work();d.open=true;
        let before=d.storage[1].to_vec();
        assert_eq!(d.record(Work::Barrier{resource:texture,before:COPY_SOURCE,after:COPY_DEST}),OK);
        assert_eq!(d.record(Work::BufferTextureCopy{dst:tex,src,region,x:0,y:0}),OK);
        assert_eq!(d.record(Work::Barrier{resource:texture,before:COPY_DEST,after:COPY_SOURCE}),OK);
        assert_eq!(d.record(Work::BufferTextureCopy{dst,src:tex,region:crop,x:0,y:0}),OK);
        assert!(!d.execute_work());
        assert_eq!(&d.storage[1],&before[..]);
        assert_eq!(d.buffers[1].state,COPY_SOURCE);
        assert!(d.clear(&mut m));assert!(m.active.iter().all(|&v|!v));
    }
    #[test]fn cpu_heap_creation_properties_and_fixed_state_rejection(){
        for (heap,state) in [(1,COMMON),(2,GENERIC_READ),(3,COPY_DEST)]{
            let mut d=Objects::new(48,56);d.refs[0]=1;let mut m=MappedMemory::new();
            assert_eq!(create_heap_buffer(&mut d,&mut m,heap,state),OK);assert_eq!(d.buffers[0].heap,heap);assert_eq!(d.buffers[0].state,state);
            assert_eq!(d.call(&mut m,132,[88,300,324,0,0]),OK);assert_eq!(&m.base.0[300..304],&heap.to_le_bytes());
            assert_eq!(d.call(&mut m,168,[88,0,0,128,0]),if heap==1{INVALID}else{OK});
            assert!(d.release_maps(&mut m));
        }
        for (heap,state) in [(1,GENERIC_READ),(2,COMMON),(2,COPY_DEST),(3,COMMON),(3,GENERIC_READ),(4,COMMON)]{
            let mut d=Objects::new(48,56);d.refs[0]=1;let mut m=MappedMemory::new();
            assert_eq!(create_heap_buffer(&mut d,&mut m,heap,state),INVALID);assert_eq!(d.refs[5],0);assert!(!m.active[0]);
        }
    }
    #[test]fn nested_mapping_hints_and_final_revocation(){
        let mut d=Objects::new(48,56);d.refs[0]=1;let mut m=MappedMemory::new();assert_eq!(create_heap_buffer(&mut d,&mut m,2,GENERIC_READ),OK);
        m.base.0[288..296].copy_from_slice(&8u64.to_le_bytes());m.base.0[296..304].copy_from_slice(&12u64.to_le_bytes());
        assert_eq!(d.call(&mut m,168,[88,0,288,128,0]),OK);let ptr=u64::from_le_bytes(m.base.0[128..136].try_into().unwrap());assert_eq!(ptr,4096);
        assert!(m.copy_out(ptr+64,&0x12345678u32.to_le_bytes()));
        assert_eq!(d.call(&mut m,168,[88,0,0,136,0]),OK);assert_eq!(&m.base.0[128..136],&m.base.0[136..144]);assert_eq!(&m.pages[0][64..68],&0x12345678u32.to_le_bytes());
        assert_eq!(d.call(&mut m,168,[88,0,0,0,0]),OK);assert_eq!(d.buffers[0].maps,3);
        // Hints do not limit writes: an empty Unmap range still preserves byte 64.
        m.base.0[288..304].fill(0);
        for remaining in [2,1,0]{assert_eq!(d.call(&mut m,169,[88,0,288,0,0]),OK);assert_eq!(d.buffers[0].maps,remaining);assert_eq!(m.validate(ptr,1,false),remaining!=0);}
        assert_eq!(&d.storage[0][64..68],&0x12345678u32.to_le_bytes());assert!(m.pages[0].iter().all(|&b|b==0));
        assert_eq!(d.call(&mut m,168,[88,0,0,128,0]),OK);assert_eq!(&m.pages[0][64..68],&0x12345678u32.to_le_bytes());
        assert!(d.release_maps(&mut m));assert!(!m.active[0]);
    }
    #[test]fn invalid_map_arguments_preserve_existing_mapping(){
        let mut d=Objects::new(48,56);d.refs[0]=1;let mut m=MappedMemory::new();assert_eq!(create_heap_buffer(&mut d,&mut m,2,GENERIC_READ),OK);
        assert_eq!(d.call(&mut m,168,[88,0,0,128,0]),OK);
        m.base.0[288..296].fill(0);m.base.0[296..304].copy_from_slice(&257u64.to_le_bytes());
        for (args,status) in [([88,1,0,128,0],INVALID),([88,0,288,128,0],INVALID),([88,0,500,128,0],POINTER),([88,0,0,508,0],POINTER)]{
            assert_eq!(d.call(&mut m,168,args),status);assert_eq!(d.buffers[0].maps,1);assert!(m.active[0]);
        }
        assert_eq!(d.call(&mut m,169,[88,1,0,0,0]),INVALID);assert_eq!(d.buffers[0].maps,1);assert!(d.release_maps(&mut m));
    }
    #[test]fn persistent_upload_readback_and_failed_submission_visibility(){
        let mut d=Objects::new(48,56);d.refs[0]=1;let mut m=MappedMemory::new();
        assert_eq!(create_heap_buffer(&mut d,&mut m,2,GENERIC_READ),OK);assert_eq!(create_heap_buffer(&mut d,&mut m,3,COPY_DEST),OK);
        for address in [88,104]{assert_eq!(d.call(&mut m,168,[address,0,0,128,0]),OK);}
        d.refs[2]=1;d.refs[3]=2;d.refs[4]=1;d.open=true;d.list_epoch=d.epoch;
        for value in [0x12345678u32,0xabcdef01]{
            assert!(m.copy_out(4096,&value.to_le_bytes()));if !d.open{assert_eq!(d.call(&mut m,124,[80,72,0,0,0]),OK);}d.reset_work();
            assert_eq!(d.record(Work::Copy{dst:d.resource(104).unwrap(),src:d.resource(88).unwrap(),dst_offset:0,src_offset:0,len:4}),OK);
            d.open=false;m.base.0[400..408].copy_from_slice(&80u64.to_le_bytes());assert_eq!(d.call(&mut m,125,[64,1,400,0,0]),OK);
            assert_eq!(&m.pages[1][..4],&value.to_le_bytes());assert_eq!(d.buffers[0].state,GENERIC_READ);assert_eq!(d.buffers[1].state,COPY_DEST);
        }
        let prior=m.pages[1];assert!(m.copy_out(4096,&0x98765432u32.to_le_bytes()));assert_eq!(d.call(&mut m,124,[80,72,0,0,0]),OK);d.reset_work();
        assert_eq!(d.record(Work::Copy{dst:d.resource(104).unwrap(),src:d.resource(88).unwrap(),dst_offset:0,src_offset:0,len:4}),OK);
        assert_eq!(d.record(Work::Barrier{resource:d.resource(88).unwrap(),before:GENERIC_READ,after:COMMON}),OK);
        d.open=false;assert_eq!(d.call(&mut m,125,[64,1,400,0,0]),REMOVED);assert_eq!(m.pages[1],prior);assert_eq!(&m.pages[0][..4],&0x98765432u32.to_le_bytes());
        assert!(d.release_maps(&mut m));assert_eq!(m.active,[false;RESOURCE_SLOTS]);
    }
    #[test]fn mapped_upload_texture_readback_with_cpu_heap_states(){
        let mut d=Objects::new(48,56);d.refs[0]=1;let mut m=MappedMemory::new();
        assert_eq!(create_heap_buffer(&mut d,&mut m,2,GENERIC_READ),OK);
        d.refs[7]=1;d.refs[0]+=1;d.buffers[1]=Buffer{size:4096,generation:1,texture:true,state:COPY_DEST,..Buffer::EMPTY};
        assert_eq!(d.call(&mut m,168,[88,0,0,128,0]),OK);assert!(m.copy_out(4096,&[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16]));
        m.base.0[128..176].fill(0);m.base.0[128..136].copy_from_slice(&104u64.to_le_bytes());
        footprint_location(&mut m.base,176,88,0,4,1,256);
        d.refs[2]=1;d.refs[3]=2;d.refs[4]=1;d.open=true;d.list_epoch=d.epoch;
        assert_eq!(d.call(&mut m,166,[80,128,2|(3<<32),176,0]),OK);
        d.open=false;m.base.0[400..408].copy_from_slice(&80u64.to_le_bytes());
        assert_eq!(d.call(&mut m,125,[64,1,400,0,0]),OK);
        assert_eq!(&d.storage[1][4*(3*32+2)..4*(3*32+2)+16],&[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16]);
        assert_eq!(d.call(&mut m,110,[88,0,0,0,0]),0);assert!(!m.active[0]);
        assert_eq!(create_heap_buffer(&mut d,&mut m,3,COPY_DEST),OK);assert_eq!(d.call(&mut m,168,[88,0,0,128,0]),OK);
        assert!(m.pages[0].iter().all(|&v|v==0));assert_eq!(d.call(&mut m,124,[80,72,0,0,0]),OK);
        assert_eq!(d.record(Work::Barrier{resource:d.resource(104).unwrap(),before:COPY_DEST,after:COPY_SOURCE}),OK);
        m.base.0[128..176].fill(0);m.base.0[128..136].copy_from_slice(&104u64.to_le_bytes());
        footprint_location(&mut m.base,176,88,0,4,1,256);source_box(&mut m.base,2,3,6,4);
        assert_eq!(d.call(&mut m,166,[80,176,0,128,240]),OK);d.open=false;
        assert_eq!(d.call(&mut m,125,[64,1,400,0,0]),OK);
        assert_eq!(&m.pages[0][..16],&[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16]);
        assert!(m.pages[0][16..].iter().all(|&v|v==0));assert!(d.clear(&mut m));
    }
    #[test]fn mapped_resource_release_recreation_zeroing_and_task_isolation(){
        let mut d=Objects::new(48,56);d.refs[0]=1;let mut m=MappedMemory::new();assert_eq!(create_heap_buffer(&mut d,&mut m,2,GENERIC_READ),OK);
        assert_eq!(d.call(&mut m,168,[88,0,0,128,0]),OK);assert!(m.copy_out(4096,&[99;256]));
        assert_eq!(d.call(&mut m,110,[88,0,0,0,0]),0);assert!(!m.validate(4096,1,false));assert!(m.pages[0].iter().all(|&b|b==0));
        assert_eq!(create_heap_buffer(&mut d,&mut m,3,COPY_DEST),OK);assert_eq!(d.buffers[0].generation,2);
        assert_eq!(d.call(&mut m,168,[88,0,0,128,0]),OK);assert!(m.pages[0].iter().all(|&b|b==0));
        let mut other=Objects::new(48,56);other.refs[0]=1;let mut peer=MappedMemory::new();assert_eq!(create_heap_buffer(&mut other,&mut peer,2,GENERIC_READ),OK);
        assert_eq!(other.call(&mut peer,168,[88,0,0,128,0]),OK);assert!(peer.copy_out(4096,&[55;256]));assert!(m.pages[0].iter().all(|&b|b==0));
        assert!(other.clear(&mut peer));assert!(other.empty());assert_eq!(peer.active,[false;RESOURCE_SLOTS]);
        assert!(m.active[0]);assert!(d.clear(&mut m));assert!(d.empty());assert_eq!(m.active,[false;RESOURCE_SLOTS]);
    }
    fn query_description(m:&mut M,width:u32,height:u32){
        m.0[256..312].fill(0);
        for (at,value) in [(0,3u32),(24,height),(28,0x10001),(32,28),(36,1),(48,1)]{m.0[256+at..260+at].copy_from_slice(&value.to_le_bytes());}
        m.0[272..280].copy_from_slice(&u64::from(width).to_le_bytes());
    }
    fn query_arguments(m:&mut M,base:u64,mask:u8){
        for (i,v) in [base,if mask&1!=0{128}else{0},if mask&2!=0{160}else{0},if mask&4!=0{168}else{0},if mask&8!=0{176}else{0}].into_iter().enumerate(){m.0[320+i*8..328+i*8].copy_from_slice(&v.to_le_bytes());}
    }
    #[test]fn layout_query_all_dimensions_offsets_and_optional_outputs(){
        for width in 1..=32u32{for height in 1..=32u32{for base in [0,512,1024]{
            let (mut d,mut m)=texture_copy_fixture();query_description(&mut m,width,height);query_arguments(&mut m,base,15);
            assert_eq!(d.call(&mut m,167,[48,256,1<<32,320,0]),OK);
            assert_eq!(u64::from_le_bytes(m.0[128..136].try_into().unwrap()),base);
            for (at,n) in [(136,28),(140,width),(144,height),(148,1),(152,256),(160,height)]{assert_eq!(&m.0[at..at+4],&n.to_le_bytes());}
            assert_eq!(&m.0[168..176],&u64::from(width*4).to_le_bytes());
            assert_eq!(&m.0[176..184],&(u64::from(height-1)*256+u64::from(width)*4).to_le_bytes());
            assert!(!d.removed);assert_eq!(d.count,0);
        }}}
        for mask in 0..16{
            let (mut d,mut m)=texture_copy_fixture();query_description(&mut m,8,8);query_arguments(&mut m,512,mask);m.0[128..184].fill(165);
            assert_eq!(d.call(&mut m,167,[48,256,1<<32,320,0]),OK);
            for (bit,at,len) in [(1,128,32),(2,160,4),(4,168,8),(8,176,8)]{
                if mask&bit==0{assert_eq!(&m.0[at..at+len],&[165;32][..len]);}
            }
            if mask&8!=0{assert_eq!(&m.0[176..184],&1824u64.to_le_bytes());}
        }
    }
    #[test]fn layout_query_failure_sentinels_pointer_atomicity_and_zero_count(){
        for (at,value) in [(0,1u32),(24,0),(28,0x20001),(32,27),(36,2),(40,1),(44,1),(48,2)]{
            let (mut d,mut m)=texture_copy_fixture();query_description(&mut m,8,8);query_arguments(&mut m,0,15);m.0[128..184].fill(165);
            m.0[256+at..260+at].copy_from_slice(&value.to_le_bytes());
            assert_eq!(d.call(&mut m,167,[48,256,1<<32,320,0]),INVALID);
            assert_eq!(&m.0[128..176],&[165;48]);assert_eq!(&m.0[176..184],&u64::MAX.to_le_bytes());assert!(!d.removed);
        }
        for case in 0..5{
            let (mut d,mut m)=texture_copy_fixture();query_description(&mut m,8,8);query_arguments(&mut m,0,15);m.0[128..184].fill(165);
            let mut desc=256;let mut args=320;
            match case{0=>desc=500,1=>args=500,2=>m.0[328..336].copy_from_slice(&500u64.to_le_bytes()),
                3=>m.0[336..344].copy_from_slice(&140u64.to_le_bytes()),
                4=>m.0[328..336].copy_from_slice(&(u64::MAX-15).to_le_bytes()),_=>unreachable!()}
            assert_eq!(d.call(&mut m,167,[48,desc,1<<32,args,0]),POINTER);assert_eq!(&m.0[128..184],&[165;56]);assert!(!d.removed);
        }
        for first in [0,1]{
            let (mut d,mut m)=texture_copy_fixture();query_description(&mut m,8,8);query_arguments(&mut m,0,15);
            m.0[328..352].fill(255);m.0[128..184].fill(165);
            assert_eq!(d.call(&mut m,167,[48,256,first,320,0]),OK);
            assert_eq!(&m.0[128..176],&[165;48]);assert_eq!(&m.0[176..184],&0u64.to_le_bytes());
        }
        for packed in [1|(1<<32),2,2<<32]{
            let (mut d,mut m)=texture_copy_fixture();query_description(&mut m,8,8);query_arguments(&mut m,0,15);
            assert_eq!(d.call(&mut m,167,[48,256,packed,320,0]),INVALID);assert_eq!(&m.0[176..184],&u64::MAX.to_le_bytes());
        }
    }
    #[test]fn queried_minimum_size_supports_exact_upload_and_readback(){
        for base in [0u64,512]{
            let (mut d,mut m)=texture_copy_fixture();query_description(&mut m,8,8);query_arguments(&mut m,base,15);
            assert_eq!(d.call(&mut m,167,[48,256,1<<32,320,0]),OK);
            let layout:[u8;32]=m.0[128..160].try_into().unwrap();let total=u64::from_le_bytes(m.0[176..184].try_into().unwrap());
            assert_eq!(total,1824);d.buffers[0].size=(base+total)as usize;d.buffers[0].texture=false;d.buffers[0].state=COMMON;d.storage[0].fill(90);
            for y in 0..8{for x in 0..8{let at=base as usize+y*256+x*4;d.storage[0][at..at+4].copy_from_slice(&footprint_color(x,y));}}
            let mut expected=d.storage[0].to_vec();
            m.0[128..176].fill(0);m.0[128..136].copy_from_slice(&104u64.to_le_bytes());
            footprint_location(&mut m,176,88,base,8,8,256);m.0[192..224].copy_from_slice(&layout);
            assert_eq!(d.call(&mut m,166,[80,128,4|(6<<32),176,0]),OK);assert!(d.execute_work());
            d.reset_work();d.storage[0].fill(90);source_box(&mut m,4,6,12,14);
            assert_eq!(d.record(Work::Barrier{resource:d.resource(104).unwrap(),before:COPY_DEST,after:COPY_SOURCE}),OK);
            assert_eq!(d.call(&mut m,166,[80,176,0,128,240]),OK);assert!(d.execute_work());
            // The entire backing, including guard bytes outside logical size, is preserved.
            for y in 0..8{for x in 0..8{let at=base as usize+y*256+x*4;expected[at..at+4].copy_from_slice(&footprint_color(x,y));}}
            assert_eq!(&d.storage[0],&expected[..]);
        }
    }
    #[test]fn layout_query_checks_base_alignment_and_overflow_without_device_removal(){
        let (mut d,mut m)=texture_copy_fixture();query_description(&mut m,1,1);
        query_arguments(&mut m,u64::MAX-511,15);assert_eq!(d.call(&mut m,167,[48,256,1<<32,320,0]),OK);
        assert_eq!(&m.0[176..184],&4u64.to_le_bytes());
        query_description(&mut m,32,32);assert_eq!(d.call(&mut m,167,[48,256,1<<32,320,0]),INVALID);
        assert_eq!(&m.0[176..184],&u64::MAX.to_le_bytes());assert!(!d.removed);
        query_arguments(&mut m,1,15);assert_eq!(d.call(&mut m,167,[48,256,1<<32,320,0]),INVALID);
        query_arguments(&mut m,0,15);assert_eq!(d.call(&mut m,167,[48,256,1<<32,320,0]),OK);
        assert_eq!(&m.0[176..184],&8064u64.to_le_bytes());
    }
    fn footprint_location(m:&mut M,at:usize,address:u64,offset:u64,width:u32,height:u32,pitch:u32){
        m.0[at..at+48].fill(165);m.0[at..at+8].copy_from_slice(&address.to_le_bytes());
        m.0[at+8..at+12].copy_from_slice(&1u32.to_le_bytes());m.0[at+16..at+24].copy_from_slice(&offset.to_le_bytes());
        for (i,v) in [28,width,height,1,pitch].into_iter().enumerate(){m.0[at+24+4*i..at+28+4*i].copy_from_slice(&v.to_le_bytes());}
    }
    fn footprint_color(x:usize,y:usize)->[u8;4]{[(3*x+1)as u8,(5*y+2)as u8,(x+7*y)as u8,127]}
    #[cfg(dxil_stage_host)]
    #[test]fn mip_footprint_arrays_use_independent_aligned_offsets(){
        let (mut d,mut m)=texture_copy_fixture();query_description(&mut m,4,5);
        m.0[286..288].copy_from_slice(&3u16.to_le_bytes());m.0[304..308].fill(0);
        for (i,v) in [512u64,128,224,368,400].into_iter().enumerate(){m.0[320+8*i..328+8*i].copy_from_slice(&v.to_le_bytes());}
        assert_eq!(d.call(&mut m,167,[48,256,3u64<<32,320,0]),OK);
        for (i,(offset,width,height)) in [(512u64,4u32,5u32),(2048,2,2),(2560,1,1)].into_iter().enumerate(){
            let at=128+i*32;
            assert_eq!(u64::from_le_bytes(m.0[at..at+8].try_into().unwrap()),offset);
            assert_eq!(u32::from_le_bytes(m.0[at+12..at+16].try_into().unwrap()),width);
            assert_eq!(u32::from_le_bytes(m.0[224+i*4..228+i*4].try_into().unwrap()),height);
            assert_eq!(u64::from_le_bytes(m.0[368+i*8..376+i*8].try_into().unwrap()),u64::from(width*4));
        }
        // Final row has four data bytes; total excludes base and tail padding.
        assert_eq!(u64::from_le_bytes(m.0[400..408].try_into().unwrap()),2052);
        let prior=m.0[128..224].to_vec();
        assert_eq!(d.call(&mut m,167,[48,256,(2u64<<32)|2,320,0]),INVALID);
        assert_eq!(&m.0[128..224],&prior[..]);assert_eq!(&m.0[400..408],&u64::MAX.to_le_bytes());
    }
    #[test]fn mip_subresource_transitions_and_copy_rollback(){
        let (mut d,mut m)=texture_copy_fixture();
        for slot in 0..2{
            d.buffers[slot].width=4;d.buffers[slot].height=5;d.buffers[slot].size=100;d.buffers[slot].rt_allowed=false;
            d.mip_levels[slot]=3;d.mip_states[slot]=[COMMON;8];
        }
        d.storage[0][80..96].fill(0x7b);d.storage[1][..100].fill(0x31);
        let src=d.resource(88).unwrap();let dst=d.resource(104).unwrap();
        assert_eq!(d.record(Work::MipBarrier{resource:src,index:1,before:COMMON,after:COPY_SOURCE}),OK);
        assert_eq!(d.record(Work::MipBarrier{resource:dst,index:1,before:COMMON,after:COPY_DEST}),OK);
        m.0[144..148].copy_from_slice(&1u32.to_le_bytes());m.0[192..196].copy_from_slice(&1u32.to_le_bytes());
        assert_eq!(d.call(&mut m,166,[80,128,0,176,0]),OK);
        assert!(d.execute_work());
        assert_eq!(&d.storage[1][80..96],&[0x7b;16]);assert_eq!(&d.storage[1][..80],&[0x31;80]);assert_eq!(&d.storage[1][96..100],&[0x31;4]);
        assert_eq!(&d.mip_states[0][..3],&[COMMON,COPY_SOURCE,COMMON]);assert_eq!(&d.mip_states[1][..3],&[COMMON,COPY_DEST,COMMON]);
        d.reset_work();
        assert_eq!(d.record(Work::MipBarrier{resource:dst,index:2,before:COMMON,after:COPY_DEST}),OK);
        assert_eq!(d.record(Work::Barrier{resource:dst,before:COPY_DEST,after:PIXEL_SHADER_RESOURCE}),OK);
        assert!(!d.execute_work());
        assert_eq!(&d.mip_states[1][..3],&[COMMON,COPY_DEST,COMMON]);
        assert_eq!(&d.storage[1][80..96],&[0x7b;16]);
    }
    #[test]fn packed_mip_layout_is_bounded_and_disjoint(){
        assert_eq!(mip_layout(4,5,28,3,0),Some((0,4,5,100)));
        assert_eq!(mip_layout(4,5,28,3,1),Some((80,2,2,100)));
        assert_eq!(mip_layout(4,5,28,3,2),Some((96,1,1,100)));
        assert!(mip_layout(4,5,28,4,0).is_none());assert!(mip_layout(4,5,28,3,3).is_none());
        assert!(mip_layout(0,5,28,3,0).is_none());assert!(mip_layout(4,5,0,3,0).is_none());
    }
    #[test]fn footprint_upload_readback_matrix_preserves_guards_and_padding(){
        for offset in [0usize,512,1024]{for pitch in [256usize,512]{for width in [1usize,8,32]{for height in [1usize,2,4]{
            let (mut d,mut m)=texture_copy_fixture();d.buffers[0].texture=false;d.buffers[0].size=4096;d.buffers[0].state=COMMON;d.storage[0].fill(165);
            d.buffers[1].state=COPY_DEST;let prior=d.storage[1].to_vec();
            footprint_location(&mut m,176,88,offset as u64,width as u32,height as u32,pitch as u32);
            for y in 0..height{for x in 0..width{let at=offset+y*pitch+x*4;d.storage[0][at..at+4].copy_from_slice(&footprint_color(x,y));}}
            let source=d.storage[0].to_vec();let dx=32-width;let dy=32-height;
            assert_eq!(d.call(&mut m,166,[80,128,(dx as u64)|((dy as u64)<<32),176,0]),OK);
            m.0[176..224].fill(0);assert_eq!(&d.storage[1],&prior[..]);assert!(d.execute_work());
            for y in 0..32{for x in 0..32{let at=4*(y*32+x);let expected=if x>=dx&&y>=dy{footprint_color(x-dx,y-dy)}else{prior[at..at+4].try_into().unwrap()};assert_eq!(&d.storage[1][at..at+4],&expected);}}
            assert_eq!(&d.storage[0],&source[..]);assert_eq!(d.buffers[0].state,COMMON);
            d.reset_work();d.storage[0].fill(90);let guard=d.storage[0].to_vec();
            footprint_location(&mut m,176,88,offset as u64,width as u32,height as u32,pitch as u32);
            source_box(&mut m,dx as u32,dy as u32,32,32);
            assert_eq!(d.record(Work::Barrier{resource:d.resource(104).unwrap(),before:COPY_DEST,after:COPY_SOURCE}),OK);
            assert_eq!(d.call(&mut m,166,[80,176,0,128,240]),OK);assert!(d.execute_work());
            let mut expected=guard;for y in 0..height{for x in 0..width{let at=offset+y*pitch+x*4;expected[at..at+4].copy_from_slice(&footprint_color(x,y));}}
            assert_eq!(&d.storage[0],&expected[..]);assert_eq!(d.buffers[0].state,COMMON);assert_eq!(d.buffers[1].state,COPY_SOURCE);
        }}}}
    }
    #[test]fn footprint_partial_origins_and_destination_offsets(){
        let (mut d,mut m)=texture_copy_fixture();d.buffers[0].texture=false;d.buffers[0].state=COMMON;d.storage[0].fill(165);
        for y in 0..8{for x in 0..8{let at=512+y*256+x*4;d.storage[0][at..at+4].copy_from_slice(&footprint_color(x,y));}}
        footprint_location(&mut m,176,88,512,8,8,256);source_box(&mut m,2,1,7,6);
        assert_eq!(d.call(&mut m,166,[80,128,10|(12<<32),176,240]),OK);assert!(d.execute_work());
        d.reset_work();let before=d.storage[0].to_vec();
        footprint_location(&mut m,176,88,1024,8,8,256);source_box(&mut m,10,12,15,17);
        assert_eq!(d.record(Work::Barrier{resource:d.resource(104).unwrap(),before:COPY_DEST,after:COPY_SOURCE}),OK);
        assert_eq!(d.call(&mut m,166,[80,176,1|(2<<32),128,240]),OK);assert!(d.execute_work());
        let mut expected=before;for y in 0..5{for x in 0..5{let at=1024+(2+y)*256+(1+x)*4;expected[at..at+4].copy_from_slice(&footprint_color(2+x,1+y));}}
        assert_eq!(&d.storage[0],&expected[..]);
    }
    #[test]fn footprint_rejects_formats_alignment_span_and_overflow(){
        for case in 0..17{
            let (mut d,mut m)=texture_copy_fixture();d.buffers[0].texture=false;d.buffers[0].state=COMMON;
            footprint_location(&mut m,176,88,512,8,4,256);
            let mut bbox=0;
            match case{
                0=>m.0[192..200].copy_from_slice(&1u64.to_le_bytes()),
                1=>m.0[192..200].copy_from_slice(&(u64::MAX-511).to_le_bytes()),
                2=>m.0[216..220].copy_from_slice(&0u32.to_le_bytes()),
                3=>m.0[216..220].copy_from_slice(&128u32.to_le_bytes()),
                4=>m.0[216..220].copy_from_slice(&257u32.to_le_bytes()),
                5=>m.0[216..220].copy_from_slice(&0xffffff00u32.to_le_bytes()),
                6=>m.0[200..204].copy_from_slice(&27u32.to_le_bytes()),
                7=>m.0[212..216].copy_from_slice(&2u32.to_le_bytes()),
                8=>m.0[204..208].fill(0),9=>m.0[204..208].copy_from_slice(&33u32.to_le_bytes()),
                10=>m.0[208..212].fill(0),11=>m.0[208..212].copy_from_slice(&33u32.to_le_bytes()),
                12=>d.buffers[0].size=1311,
                13=>{d.buffers[1].texture=false;footprint_location(&mut m,128,104,0,8,4,256);},
                14=>{source_box(&mut m,0,0,9,4);bbox=240;},
                15=>d.buffers[0].texture=true,
                16=>m.0[184..188].fill(0),_=>unreachable!()
            }
            let before=d.storage[1].to_vec();
            assert_eq!(d.call(&mut m,166,[80,128,0,176,bbox]),INVALID,"case {case}");assert!(d.poisoned);assert_eq!(d.count,0);assert_eq!(&d.storage[1],&before[..]);
        }
    }
    #[test]fn footprint_chains_and_late_failure_remain_transactional(){
        for fail in 0..3{
            let (mut d,mut m)=texture_copy_fixture();d.buffers[0].texture=false;d.buffers[0].state=COMMON;d.storage[0].fill(165);
            for y in 0..4{for x in 0..8{let at=512+y*256+x*4;d.storage[0][at..at+4].copy_from_slice(&footprint_color(x,y));}}
            footprint_location(&mut m,176,88,512,8,4,256);
            let source=d.storage[0].to_vec();let target=d.storage[1].to_vec();let depth=d.depth;let stencil=d.stencil;
            assert_eq!(d.call(&mut m,166,[80,128,4|(6<<32),176,0]),OK);
            assert_eq!(d.record(Work::Barrier{resource:d.resource(104).unwrap(),before:COPY_DEST,after:COPY_SOURCE}),OK);
            assert_eq!(d.record(Work::Barrier{resource:d.resource(88).unwrap(),before:COPY_SOURCE,after:COPY_DEST}),OK);
            footprint_location(&mut m,176,88,2048,8,4,256);source_box(&mut m,4,6,12,10);
            assert_eq!(d.call(&mut m,166,[80,176,0,128,240]),OK);m.0[128..264].fill(0);
            if fail==1{assert_eq!(d.record(Work::Barrier{resource:d.resource(104).unwrap(),before:RENDER_TARGET,after:COMMON}),OK);}
            if fail==2{d.buffers[0].generation=2;}
            if fail!=0{
                d.refs[2]=1;d.open=false;d.list_epoch=d.epoch;m.0[320..328].copy_from_slice(&80u64.to_le_bytes());
                assert_eq!(d.call(&mut m,125,[64,1,320,0,0]),REMOVED);
                assert_eq!(&d.storage[0],&source[..]);assert_eq!(&d.storage[1],&target[..]);
                assert_eq!(d.buffers[1].state,COPY_DEST);
            }else{
                assert!(d.execute_work());for y in 0..4{for x in 0..8{let at=2048+y*256+x*4;assert_eq!(&d.storage[0][at..at+4],&footprint_color(x,y));}}
                assert_eq!(d.buffers[0].state,COMMON);assert_eq!(d.buffers[1].state,COPY_SOURCE);
            }
            assert_eq!(d.depth,depth);assert_eq!(d.stencil,stencil);
        }
    }
    fn texture_copy_fixture()->(Objects,M){
        let mut d=indexed_blend_fixture();let mut m=M([0;512]);
        d.buffers[0].texture=true;d.buffers[0].size=4096;d.buffers[0].state=COPY_SOURCE;
        d.buffers[1].state=COPY_DEST;
        for y in 0..32{for x in 0..32{let j=4*(y*32+x);let color=0x80000000u32|((x as u32)<<16)|((y as u32)<<8)|((x+y)as u32);
            d.storage[0][j..j+4].copy_from_slice(&color.to_le_bytes());d.storage[1][j..j+4].copy_from_slice(&0x11223344u32.to_le_bytes());
        }}
        // Padding and unused union bytes are intentionally nonzero.
        m.0[128..224].fill(165);
        for (at,address) in [(128,104u64),(176,88u64)]{
            m.0[at..at+8].copy_from_slice(&address.to_le_bytes());m.0[at+8..at+12].fill(0);m.0[at+16..at+20].fill(0);
        }
        (d,m)
    }
    fn source_box(m:&mut M,l:u32,t:u32,r:u32,b:u32){
        for (i,v) in [l,t,0,r,b,1].into_iter().enumerate(){m.0[240+i*4..244+i*4].copy_from_slice(&v.to_le_bytes());}
    }
    #[test]fn texture_copy_regions_edges_empty_and_owned_descriptors(){
        for (l,t,r,b) in [(0,0,32,32),(0,0,1,1),(31,31,32,32),(3,5,12,14),(32,0,32,32),(0,32,32,32)]{
            for right in [false,true]{for bottom in [false,true]{
                let (mut d,mut m)=texture_copy_fixture();let source=d.storage[0].to_vec();let prior=d.storage[1].to_vec();
                let x=if right{32-(r-l)}else{0};let y=if bottom{32-(b-t)}else{0};source_box(&mut m,l,t,r,b);
                let depth=d.depth;let stencil=d.stencil;
                assert_eq!(d.call(&mut m,166,[80,128,u64::from(x)|(u64::from(y)<<32),176,240]),OK);
                assert_eq!(&d.storage[1],&prior[..]);m.0[128..264].fill(0);
                assert!(d.execute_work());
                for yy in 0..32{for xx in 0..32{let j=4*(yy*32+xx);
                    let inside=xx>=x&&xx<x+r-l&&yy>=y&&yy<y+b-t;
                    let from=if inside{4*((t+yy-y)*32+l+xx-x)}else{j};
                    assert_eq!(&d.storage[1][j as usize..j as usize+4],if inside{&source[from as usize..from as usize+4]}else{&prior[j as usize..j as usize+4]});
                }}
                assert_eq!(&d.storage[0],&source[..]);assert_eq!(d.depth,depth);assert_eq!(d.stencil,stencil);
                assert_eq!(d.buffers[0].state,COPY_SOURCE);assert_eq!(d.buffers[1].state,COPY_DEST);
            }}
        }
        let (mut d,mut m)=texture_copy_fixture();assert_eq!(d.call(&mut m,166,[80,128,0,176,0]),OK);
        // Content is consumed at submission, while descriptors were captured at record time.
        d.storage[0][0]=99;assert!(d.execute_work());assert_eq!(d.storage[1],d.storage[0]);
    }
    #[test]fn texture_copy_rejects_invalid_locations_boxes_and_overflow(){
        for case in 0..15{
            let (mut d,mut m)=texture_copy_fixture();source_box(&mut m,0,0,1,1);
            let mut dst=128;let mut src=176;let mut xy=0;let mut bbox=240;
            match case{
                0=>dst=500,1=>src=500,2=>bbox=500,
                3=>m.0[136..140].copy_from_slice(&1u32.to_le_bytes()),
                4=>m.0[192..196].copy_from_slice(&1u32.to_le_bytes()),
                5=>m.0[128..136].copy_from_slice(&88u64.to_le_bytes()),
                6=>d.buffers[0].texture=false,7=>d.buffers[1].texture=false,
                8=>source_box(&mut m,2,0,1,1),9=>source_box(&mut m,0,0,33,1),
                10=>m.0[248..252].copy_from_slice(&1u32.to_le_bytes()),
                11=>m.0[260..264].fill(0),12=>xy=u64::MAX,
                13=>xy=32,14=>xy=32u64<<32,_=>unreachable!()
            }
            let source=d.storage[0].to_vec();let target=d.storage[1].to_vec();
            assert_eq!(d.call(&mut m,166,[80,dst,xy,src,bbox]),INVALID,"case {case}");assert!(d.poisoned);assert_eq!(d.count,0);
            assert_eq!(&d.storage[0],&source[..]);assert_eq!(&d.storage[1],&target[..]);
        }
    }
    #[test]fn texture_copy_chains_observe_staging_and_persist_states(){
        let (mut d,mut m)=texture_copy_fixture();let initial=d.storage[0].to_vec();let untouched=d.storage[1].to_vec();
        let src=d.resource(88).unwrap();let dst=d.resource(104).unwrap();
        source_box(&mut m,3,5,12,14);assert_eq!(d.call(&mut m,166,[80,128,10|(16<<32),176,240]),OK);
        assert_eq!(d.record(Work::Barrier{resource:src,before:COPY_SOURCE,after:COPY_DEST}),OK);
        assert_eq!(d.record(Work::Barrier{resource:dst,before:COPY_DEST,after:COPY_SOURCE}),OK);
        assert_eq!(d.record(Work::TextureCopy{dst:src,src:dst,region:Region::checked(10,16,19,25).unwrap(),x:20,y:0}),OK);
        assert!(d.execute_work());
        for y in 0..32{for x in 0..32{let j=4*(y*32+x);
            let moved=(20..29).contains(&x)&&y<9;let from=if moved{4*((5+y)*32+3+x-20)}else{j};
            assert_eq!(&d.storage[0][j..j+4],&initial[from..from+4]);
            let copied=(10..19).contains(&x)&&(16..25).contains(&y);let from=if copied{4*((5+y-16)*32+3+x-10)}else{j};
            assert_eq!(&d.storage[1][j..j+4],if copied{&initial[from..from+4]}else{&untouched[j..j+4]});
        }}
        assert_eq!(d.buffers[0].state,COPY_DEST);assert_eq!(d.buffers[1].state,COPY_SOURCE);
        d.reset_work();assert_eq!(d.record(Work::Barrier{resource:dst,before:COPY_SOURCE,after:RENDER_TARGET}),OK);
        assert_eq!(d.record(Work::Clear{target:dst,color:0xaabbccdd}),OK);
        assert_eq!(d.record(Work::Barrier{resource:dst,before:RENDER_TARGET,after:COPY_SOURCE}),OK);
        assert_eq!(d.record(Work::TextureCopy{dst:src,src:dst,region:Region::FULL,x:0,y:0}),OK);assert!(d.execute_work());
        assert!(d.storage[0][..4096].chunks_exact(4).all(|p|p==0xaabbccddu32.to_le_bytes()));
    }
    #[test]fn texture_copy_late_state_or_generation_failure_rolls_back_submission(){
        for stale in [false,true]{
            let (mut d,mut m)=texture_copy_fixture();let source=d.storage[0].to_vec();let target=d.storage[1].to_vec();
            let depth=d.depth;let stencil=d.stencil;
            assert_eq!(d.call(&mut m,166,[80,128,0,176,0]),OK);
            if stale{d.buffers[0].generation=2;}else{
                assert_eq!(d.record(Work::Barrier{resource:d.resource(88).unwrap(),before:COPY_DEST,after:COMMON}),OK);
            }
            d.refs[2]=1;d.open=false;d.list_epoch=d.epoch;m.0[320..328].copy_from_slice(&80u64.to_le_bytes());
            assert_eq!(d.call(&mut m,125,[64,1,320,0,0]),REMOVED);assert!(d.removed);assert_eq!(d.submitted,0);
            assert_eq!(&d.storage[0],&source[..]);assert_eq!(&d.storage[1],&target[..]);
            assert_eq!(d.buffers[0].state,COPY_SOURCE);assert_eq!(d.buffers[1].state,COPY_DEST);
            assert_eq!(d.depth,depth);assert_eq!(d.stencil,stencil);
        }
        for state in [COMMON,RENDER_TARGET,COPY_DEST]{
            let (mut d,mut m)=texture_copy_fixture();d.buffers[0].state=state;
            assert_eq!(d.call(&mut m,166,[80,128,0,176,0]),OK);let saved=d.storage[1].to_vec();
            assert!(!d.execute_work());assert_eq!(&d.storage[1],&saved[..]);
        }
    }
    fn descriptor_v2(selector:u64,front:StencilPolicy,back:StencilPolicy)->[u8;32]{
        let mut raw=[0;32];raw[..8].copy_from_slice(b"SVPSO002");raw[8..16].copy_from_slice(&selector.to_le_bytes());
        raw[16]=front.read;raw[17]=front.write;
        raw[18..22].copy_from_slice(&[front.compare,front.fail,front.depth_fail,front.pass]);
        raw[22..26].copy_from_slice(&[back.compare,back.fail,back.depth_fail,back.pass]);raw
    }
    #[test]fn two_sided_descriptor_validation_copy_lifetime_and_v1_reset(){
        let mut d=indexed_blend_fixture();let mut m=M([0;512]);m.0[16..32].copy_from_slice(&PSO);
        let front=StencilPolicy{read:15,write:240,compare:8,fail:4,depth_fail:5,pass:3};
        let back=StencilPolicy{compare:1,fail:6,depth_fail:7,pass:2,..front};
        let raw=descriptor_v2(0x110304,front,back);let generation=d.pipeline_generation;
        for at in [0,7,18,19,20,21,22,23,24,25,26,31]{
            let mut bad=raw;bad[at]=if at<8||at>=26{1}else{0};m.0[160..192].copy_from_slice(&bad);
            assert_eq!(d.call(&mut m,165,[48,112,160,16,128]),INVALID);
            assert_eq!(d.pipeline_generation,generation);assert_eq!(d.pipeline_back,None);assert!(!d.removed);
        }
        for selector in [2,3,0x110302,stencil_selector(front),0x8000000000000001]{
            m.0[160..192].copy_from_slice(&descriptor_v2(selector,front,back));
            assert_eq!(d.call(&mut m,165,[48,112,160,16,128]),INVALID);
        }
        assert_eq!(d.call(&mut m,165,[48,112,500,16,128]),POINTER);
        m.0[160..192].copy_from_slice(&raw);
        assert_eq!(d.call(&mut m,165,[48,112,160,16,128]),FAIL);
        assert_eq!(d.pipeline_back,None);assert_eq!(d.pipeline_generation,generation);
        assert_eq!(d.call(&mut m,110,[120,0,0,0,0]),0);
        assert_eq!(d.call(&mut m,165,[48,112,160,16,128]),OK);
        m.0[160..192].fill(0); // Descriptor memory is not retained by the PSO.
        assert_eq!(d.pipeline_stencil,Some(front));assert_eq!(d.pipeline_back,Some(back));
        assert_eq!(d.call(&mut m,154,[80,6,1,0,0]),INVALID);d.poisoned=false;
        assert_eq!(d.call(&mut m,110,[120,0,0,0,0]),0);
        assert_eq!(d.call(&mut m,148,[48,112,3,16,128]),OK);
        assert_eq!(d.pipeline_back,None);assert_eq!(d.pipeline_stencil,None);
        assert_eq!(d.stencil_policy(),StencilPolicy::legacy(3));
    }
    #[test]fn two_sided_comparisons_select_face_after_orientation(){
        let truth=[[false,false,false],[true,false,false],[false,true,false],[true,true,false],
            [false,false,true],[true,false,true],[false,true,true],[true,true,true]];
        for a in 1..=8{for b in 1..=8{for ccw in [false,true]{for reverse in [false,true]{for reference in [0x94u8,0xa5,0xb6]{
            let mut d=indexed_blend_fixture();let mut m=M([0;512]);
            let front=StencilPolicy{read:15,write:240,compare:a,fail:6,depth_fail:1,pass:3};
            let back=StencilPolicy{compare:b,..front};d.pipeline_stencil=Some(front);d.pipeline_back=Some(back);
            d.raster_policy=RasterPolicy{front_ccw:ccw,cull:1};d.depth_policy=DepthPolicy{compare:8,write:false};
            d.depth_bound=Some(1);d.depth_generation=1;d.depth_state=DEPTH_WRITE;d.depth_initialized=true;
            d.stencil_enabled=true;d.stencil_initialized=true;d.stencil.fill(165);d.stencil_ref=reference;
            if reverse{d.storage[0][256..268].copy_from_slice(&[2,0,1,0,0,0,3,0,1,0,2,0]);}
            let target=d.target.unwrap();assert_eq!(d.record(Work::Clear{target,color:0xffff0000}),OK);
            assert_eq!(d.call(&mut m,154,[80,6,1,0,0]),OK);assert!(d.execute_work());
            let compare=if reverse==ccw{a}else{b};let x=reference&15;let y=165&15;let col=if x<y{0}else if x==y{1}else{2};
            let pass=truth[compare as usize-1][col];let stencil=(165&15)|((if pass{reference}else{90})&240);
            for y in 0..32{for x in 0..32{let j=y*32+x;let inside=(4..24).contains(&x)&&(4..24).contains(&y);
                assert_eq!(d.stencil[j],if inside{stencil}else{165});
                let color=if inside&&pass{0xffff0080u32}else{0xffff0000};assert_eq!(&d.storage[1][4*j..4*j+4],&color.to_le_bytes());
            }}
        }}}}}
    }
    #[test]fn two_sided_mixed_windings_independent_outcomes_and_culling(){
        for ccw in [false,true]{for cull in 1..=3{for outcome in 0..3{
            let mut d=indexed_blend_fixture();let mut m=M([0;512]);
            let front=StencilPolicy{read:255,write:255,compare:if outcome==0{1}else{8},fail:4,depth_fail:4,pass:3};
            let back=StencilPolicy{fail:6,depth_fail:6,pass:2,..front};
            d.pipeline_stencil=Some(front);d.pipeline_back=Some(back);d.raster_policy=RasterPolicy{front_ccw:ccw,cull};
            d.depth_policy=DepthPolicy{compare:if outcome==1{1}else{8},write:true};
            d.depth_bound=Some(1);d.depth_generation=1;d.depth_state=DEPTH_WRITE;d.depth_initialized=true;d.depth.fill(123);
            d.stencil_enabled=true;d.stencil_initialized=true;d.stencil.fill(165);d.stencil_ref=9;
            d.storage[0][262..268].copy_from_slice(&[3,0,1,0,2,0]);
            let target=d.target.unwrap();assert_eq!(d.record(Work::Clear{target,color:0xffff0000}),OK);
            assert_eq!(d.call(&mut m,154,[80,6,1,0,0]),OK);assert!(d.execute_work());
            for y in 0..32{for x in 0..32{let j=y*32+x;let inside=(4..24).contains(&x)&&(4..24).contains(&y);
                let reversed=x+y>=27;let front=reversed==ccw;let draw=inside&&(cull==1||(cull==2&&!front)||(cull==3&&front));
                let stencil=if !draw{165}else if outcome==2{if front{9}else{0}}else if front{166}else{90};
                assert_eq!(d.stencil[j],stencil);assert_eq!(d.depth[j],if draw&&outcome==2{65535}else{123});
                let color=if draw&&outcome==2{0xffff0080u32}else{0xffff0000};assert_eq!(&d.storage[1][4*j..4*j+4],&color.to_le_bytes());
            }}
            let color=d.storage[1].to_vec();let depth=d.depth;let stencil=d.stencil;
            d.storage[0][12]=99;assert!(!d.execute_work());
            assert_eq!(&d.storage[1],&color[..]);assert_eq!(d.depth,depth);assert_eq!(d.stencil,stencil);
        }}}
    }
    #[test]fn raster_policy_constructor_validation_lifetime_and_reset(){
        let mut d=indexed_blend_fixture();let mut m=M([0;512]);m.0[16..32].copy_from_slice(&PSO);
        for bits in [1u64,2,3,4,6,8,10,12,14,16,256]{
            let prior=d.pipeline_generation;
            assert_eq!(d.call(&mut m,148,[48,112,(bits<<55)|0x304,16,128]),INVALID);
            assert_eq!(d.raster_policy,RasterPolicy::DEFAULT);assert_eq!(d.pipeline_generation,prior);assert!(!d.removed);
        }
        for ccw in [false,true]{for cull in 1..=3u8{
            let selector=((1|((ccw as u64)<<1)|(u64::from(cull)<<2))<<55)|0x304;
            assert_eq!(d.call(&mut m,148,[48,112,selector,16,128]),FAIL);
            assert_eq!(d.call(&mut m,110,[120,0,0,0,0]),0);
            assert_eq!(d.call(&mut m,148,[48,112,selector,16,128]),OK);
            assert_eq!(d.raster_policy,RasterPolicy{front_ccw:ccw,cull});
            assert_eq!(d.depth_policy,DepthPolicy::DEFAULT);assert_eq!(d.pipeline_stencil,None);
            assert_eq!(d.call(&mut m,154,[80,6,1,0,0]),INVALID);
            d.poisoned=false;
        }}
        assert_eq!(d.call(&mut m,110,[120,0,0,0,0]),0);
        assert_eq!(d.call(&mut m,148,[48,112,1,16,128]),OK);
        assert_eq!(d.raster_policy,RasterPolicy::DEFAULT);
    }
    #[test]fn culling_windings_viewport_scissor_depth_stencil_and_blend(){
        for ccw in [false,true]{for cull in 1..=3{for reverse in [false,true]{for indexed in [false,true]{for small in [false,true]{for clip in [false,true]{
            let mut d=indexed_blend_fixture();let mut m=M([0;512]);
            d.raster_policy=RasterPolicy{front_ccw:ccw,cull};
            d.depth_bound=Some(1);d.depth_generation=1;d.depth_state=DEPTH_WRITE;d.depth_initialized=true;d.depth.fill(123);
            d.depth_policy=DepthPolicy{compare:8,write:true};d.stencil_enabled=true;d.stencil_initialized=true;d.stencil.fill(165);
            d.stencil_ref=9;d.pipeline_stencil=Some(StencilPolicy{read:255,write:255,compare:8,fail:1,depth_fail:1,pass:3});
            if reverse{d.storage[0][256..268].copy_from_slice(&[2,0,1,0,0,0,3,0,1,0,2,0]);}
            if small{d.viewport=Region::checked(8,4,24,20).unwrap();}
            if clip{d.scissor=Region::checked(0,0,12,32).unwrap();}
            let target=d.target.unwrap();assert_eq!(d.record(Work::Clear{target,color:0xffff0000}),OK);
            if indexed{assert_eq!(d.call(&mut m,154,[80,6,1,0,0]),OK);}else{
                if reverse{let first:[u8;4]=d.storage[0][..4].try_into().unwrap();let last:[u8;4]=d.storage[0][8..12].try_into().unwrap();d.storage[0][..4].copy_from_slice(&last);d.storage[0][8..12].copy_from_slice(&first);}
                assert_eq!(d.call(&mut m,152,[80,3,1,0,0]),OK);
            }
            assert!(d.execute_work());
            let front=reverse==ccw;let draw=cull==1||(cull==2&&!front)||(cull==3&&front);
            for y in 0..32{for x in 0..32{let j=y*32+x;
                let geometry=if small{if indexed{(10..20).contains(&x)&&(6..16).contains(&y)}else{x>=10&&y>=6&&x+y<=25}}
                    else if indexed{(4..24).contains(&x)&&(4..24).contains(&y)}else{x>=4&&y>=4&&x+y<=27};
                let inside=draw&&geometry&&(!clip||x<12);
                let color=if inside{0xffff0080u32}else{0xffff0000};
                assert_eq!(&d.storage[1][4*j..4*j+4],&color.to_le_bytes(),"ccw={ccw} cull={cull} reverse={reverse} indexed={indexed} small={small} clip={clip} x={x} y={y}");
                assert_eq!(d.depth[j],if inside{65535}else{123});assert_eq!(d.stencil[j],if inside{9}else{165});
            }}
        }}}}}}
    }
    #[test]fn mixed_winding_culls_per_primitive_and_keeps_validation_transactional(){
        let mut d=indexed_blend_fixture();let mut m=M([0;512]);
        d.raster_policy=RasterPolicy{front_ccw:false,cull:3};
        // First triangle clockwise, second counter-clockwise in one indexed draw.
        d.storage[0][262..268].copy_from_slice(&[3,0,1,0,2,0]);
        let target=d.target.unwrap();assert_eq!(d.record(Work::Clear{target,color:0xffff0000}),OK);
        assert_eq!(d.call(&mut m,154,[80,6,1,0,0]),OK);assert!(d.execute_work());
        for y in 0..32{for x in 0..32{let j=y*32+x;let expected=if x>=4&&y>=4&&x+y<27{0xffff0080u32}else{0xffff0000};assert_eq!(&d.storage[1][4*j..4*j+4],&expected.to_le_bytes());}}
        // Even an otherwise culled primitive must reject malformed source geometry.
        let color=d.storage[1].to_vec();d.storage[0][12]=99;
        assert!(!d.execute_work());assert_eq!(&d.storage[1],&color[..]);
        d.storage[0][12]=24;d.storage[0][266]=64;
        assert!(!d.execute_work());assert_eq!(&d.storage[1],&color[..]);
    }
    #[test]fn fully_culled_or_collapsed_draw_preserves_private_buffer(){
        let mut d=indexed_blend_fixture();let mut m=M([0;512]);
        d.pipeline_mode=1;d.buffers[1].texture=false;d.buffers[1].state=COMMON;d.storage[1].fill(171);
        d.raster_policy=RasterPolicy{front_ccw:false,cull:2};
        let color=d.storage[1].to_vec();let depth=d.depth;let stencil=d.stencil;
        assert_eq!(d.call(&mut m,154,[80,6,1,0,0]),OK);assert!(d.execute_work());
        assert_eq!(&d.storage[1],&color[..]);assert_eq!(d.depth,depth);assert_eq!(d.stencil,stencil);
        d.count=0;d.raster_policy=RasterPolicy::DEFAULT;d.viewport=Region::checked(0,0,1,1).unwrap();
        assert_eq!(d.call(&mut m,154,[80,6,1,0,0]),OK);assert!(d.execute_work());assert_eq!(&d.storage[1],&color[..]);
        // Culled draws still enforce captured resource generations.
        d.buffers[0].generation=2;assert!(!d.execute_work());assert_eq!(&d.storage[1],&color[..]);
    }
    fn stencil_selector(p:StencilPolicy)->u64{
        ((1u64|(u64::from(p.read)<<1)|(u64::from(p.write)<<9)|(u64::from(p.compare)<<17)
            |(u64::from(p.fail)<<21)|(u64::from(p.depth_fail)<<25)|(u64::from(p.pass)<<29))<<22)|0x110304
    }
    #[test]fn stencil_comparison_and_operation_oracles(){
        let truth=[[false,false,false],[true,false,false],[false,true,false],[true,true,false],
            [false,false,true],[true,false,true],[false,true,true],[true,true,true]];
        for compare in 1..=8{for mask in [0,15,240,255]{
            let p=StencilPolicy{read:mask,write:255,compare,fail:1,depth_fail:1,pass:1};
            for reference in 0..=255u8{for old in 0..=255u8{
                let a=reference&mask;let b=old&mask;let col=if a<b{0}else if a==b{1}else{2};
                assert_eq!(p.passes(reference,old),truth[compare as usize-1][col]);
            }}
        }}
        for op in 1..=8{for mask in [0,15,240,85,255]{
            let p=StencilPolicy{read:255,write:mask,compare:8,fail:1,depth_fail:1,pass:op};
            for reference in [0,1,127,254,255,165,90]{for old in [0,1,127,254,255,165,90]{
                let v=match op{1=>old,2=>0,3=>reference,4=>(u16::from(old)+1).min(255)as u8,
                    5=>if old==0{0}else{old-1},6=>255-old,7=>((u16::from(old)+1)%256)as u8,
                    8=>((u16::from(old)+255)%256)as u8,_=>unreachable!()};
                assert_eq!(p.apply(op,reference,old),(old&!mask)|(v&mask));
            }}
        }}
    }
    #[test]fn stencil_constructor_validation_immutable_policy_and_legacy_reset(){
        let mut d=indexed_blend_fixture();let mut m=M([0;512]);m.0[16..32].copy_from_slice(&PSO);
        let p=StencilPolicy{read:15,write:240,compare:3,fail:6,depth_fail:8,pass:4};
        let selector=stencil_selector(p);let g=d.pipeline_generation;
        for bad in [selector|(1<<55),selector&!(1<<22),stencil_selector(StencilPolicy{compare:0,..p}),
            stencil_selector(StencilPolicy{compare:9,..p}),stencil_selector(StencilPolicy{fail:0,..p}),
            stencil_selector(StencilPolicy{depth_fail:9,..p}),stencil_selector(StencilPolicy{pass:0,..p})]{
            assert_eq!(d.call(&mut m,148,[48,112,bad,16,128]),INVALID);
            assert_eq!(d.pipeline_stencil,None);assert_eq!(d.pipeline_generation,g);assert!(!d.removed);
            assert_eq!(&m.0[128..136],&[0;8]);
        }
        assert_eq!(d.call(&mut m,148,[48,112,selector,16,128]),FAIL);
        assert_eq!(d.pipeline_stencil,None);
        assert_eq!(d.call(&mut m,110,[120,0,0,0,0]),0);
        assert_eq!(d.call(&mut m,148,[48,112,selector,16,128]),OK);
        assert_eq!(d.pipeline_stencil,Some(p));assert_eq!(d.depth_policy,DepthPolicy{compare:8,write:false});
        assert_eq!(d.call(&mut m,154,[80,6,1,0,0]),INVALID);
        assert_eq!(d.call(&mut m,110,[120,0,0,0,0]),0);
        assert_eq!(d.call(&mut m,148,[48,112,2,16,128]),OK);
        assert_eq!(d.pipeline_stencil,None);assert_eq!(d.stencil_policy(),StencilPolicy::legacy(2));
    }
    #[test]fn stencil_outcomes_masks_scissor_blend_and_late_rollback(){
        for op in 1..=8{for outcome in 0..3{for old in [0u8,165,255]{for mask in [0,15,240,255]{
            let mut d=indexed_blend_fixture();let mut m=M([0;512]);
            let p=StencilPolicy{read:255,write:mask,compare:if outcome==0{1}else{8},
                fail:if outcome==0{op}else{1},depth_fail:if outcome==1{op}else{1},pass:if outcome==2{op}else{1}};
            d.pipeline_stencil=Some(p);d.depth_policy=DepthPolicy{compare:if outcome==1{1}else{8},write:true};
            d.depth_bound=Some(1);d.depth_generation=1;d.depth_state=DEPTH_WRITE;d.depth_initialized=true;d.depth.fill(123);
            d.stencil_enabled=true;d.stencil_initialized=true;d.stencil.fill(old);d.stencil_ref=9;
            d.scissor=Region::checked(0,0,12,32).unwrap();let target=d.target.unwrap();
            assert_eq!(d.record(Work::Clear{target,color:0xffff0000}),OK);
            assert_eq!(d.call(&mut m,154,[80,6,1,0,0]),OK);d.stencil_ref=99;
            assert!(d.execute_work());
            let v=match op{1=>old,2=>0,3=>9,4=>(u16::from(old)+1).min(255)as u8,
                5=>if old==0{0}else{old-1},6=>255-old,7=>((u16::from(old)+1)%256)as u8,
                8=>((u16::from(old)+255)%256)as u8,_=>unreachable!()};
            for y in 0..32{for x in 0..32{let j=y*32+x;let covered=(4..12).contains(&x)&&(4..24).contains(&y);
                assert_eq!(d.stencil[j],if covered{(old&!mask)|(v&mask)}else{old});
                assert_eq!(d.depth[j],if covered&&outcome==2{65535}else{123});
                let color=if covered&&outcome==2{0xffff0080u32}else{0xffff0000};
                assert_eq!(&d.storage[1][j*4..j*4+4],&color.to_le_bytes());
            }}
            let color=d.storage[1].to_vec();let depth=d.depth;let stencil=d.stencil;
            d.storage[0][12]=99;assert!(!d.execute_work());
            assert_eq!(&d.storage[1],&color[..]);assert_eq!(d.depth,depth);assert_eq!(d.stencil,stencil);
            // Every policy still requires a live, initialized stencil-capable DSV.
            d.storage[0][12]=24;d.stencil_initialized=false;assert!(!d.execute_work());
            d.stencil_initialized=true;d.stencil_enabled=false;assert!(!d.execute_work());
            d.stencil_enabled=true;d.depth_bound=None;d.work[1]=Work::Draw{binding:d.binding,pipeline:1,target,
                indices:d.index_view,vertices:None,viewport:Region::FULL,scissor:d.scissor,depth:None,stencil_ref:9,blend:d.blend};
            assert!(!d.execute_work());
        }}}}
    }
    #[test]fn depth_policy_selector_validation_and_pipeline_lifetime(){
        let mut d=indexed_blend_fixture();let mut m=M([0;512]);
        m.0[16..32].copy_from_slice(&PSO);
        let prior=d.depth_policy;let generation=d.pipeline_generation;
        for selector in [0x20001,0x130001,0x210001,0x410001,0x100000001,0x11001,0x10102]{
            assert_eq!(d.call(&mut m,148,[48,112,selector,16,128]),INVALID);
            assert_eq!(d.depth_policy,prior);assert_eq!(d.pipeline_generation,generation);
            assert_eq!(&m.0[128..136],&[0;8]);
        }
        // A live PSO cannot be overwritten, even with a valid new policy.
        assert_eq!(d.call(&mut m,148,[48,112,0x110304,16,128]),FAIL);
        assert_eq!(d.depth_policy,prior);assert_eq!(d.pipeline_generation,generation);
        assert_eq!(d.call(&mut m,110,[120,0,0,0,0]),0);
        for compare in 0..=8u64{for write in [false,true]{
            if compare==0&&write{continue;}
            let selector=0x304|(1<<16)|(compare<<17)|(u64::from(write)<<21);
            assert_eq!(d.call(&mut m,148,[48,112,selector,16,128]),OK);
            assert_eq!(d.depth_policy,DepthPolicy{compare:compare as u8,write});
            assert_eq!(d.blend_mask,3);assert_eq!(d.pipeline_mode,4);
            assert_eq!(d.call(&mut m,110,[120,0,0,0,0]),0);
        }}
        // Recreating a pipeline invalidates recorded work from the prior generation.
        assert_eq!(d.call(&mut m,148,[48,112,1,16,128]),OK);
        assert_eq!(d.depth_policy,DepthPolicy::DEFAULT);
        assert_eq!(d.call(&mut m,154,[80,6,1,0,0]),INVALID);
    }
    #[test]fn depth_comparisons_write_masks_blending_and_transactional_rollback(){
        // Columns: source <, ==, > destination. Independent comparison oracle.
        let truth=[ [true,true,true],[false,false,false],[true,false,false],
            [false,true,false],[true,true,false],[false,false,true],
            [true,false,true],[false,true,true],[true,true,true] ];
        for compare in 0..=8u8{for write in [false,true]{
            if compare==0&&write{continue;}
            for initial in [0u16,10,u16::MAX]{for z in [0u16,10,u16::MAX]{
                let mut d=indexed_blend_fixture();let mut m=M([0;512]);
                d.depth_policy=DepthPolicy{compare,write};d.depth_bound=Some(1);
                d.depth_generation=1;d.depth_state=DEPTH_WRITE;d.depth_initialized=true;d.depth.fill(initial);
                d.storage[0][262..268].copy_from_slice(&[0,0,1,0,2,0]);
                for i in [2,6,10,14]{d.storage[0][i..i+2].copy_from_slice(&z.to_le_bytes());}
                let target=d.target.unwrap();
                assert_eq!(d.record(Work::Clear{target,color:0xffff0000}),OK);
                assert_eq!(d.call(&mut m,154,[80,6,1,0,0]),OK);
                assert!(d.execute_work());
                let mut expected_depth=initial;let mut red=0;
                for _ in 0..2{
                    let col=if z<expected_depth{0}else if z==expected_depth{1}else{2};
                    if truth[compare as usize][col]{red=(255+red+1)/2;if compare!=0&&write{expected_depth=z;}}
                }
                for y in 0..32{for x in 0..32{let j=y*32+x;let inside=x>=4&&y>=4&&x+y<27;
                    let color=0xffff0000u32|if inside{red}else{0};
                    assert_eq!(&d.storage[1][j*4..j*4+4],&color.to_le_bytes(),"compare={compare} write={write} z={z} initial={initial}");
                    assert_eq!(d.depth[j],if inside{expected_depth}else{initial});
                }}
                // Changing policy never escapes staging on late malformed geometry.
                let color=d.storage[1].to_vec();let depth=d.depth;let stencil=d.stencil;
                d.storage[0][262..268].copy_from_slice(&[0,0,1,0,3,0]);d.storage[0][12]=99;
                assert!(!d.execute_work());assert_eq!(&d.storage[1],&color[..]);assert_eq!(d.depth,depth);assert_eq!(d.stencil,stencil);
            }}
        }}
    }
    #[test]fn unbound_depth_bypasses_every_policy_and_preserves_storage(){
        for compare in 0..=8{for write in [false,true]{
            if compare==0&&write{continue;}
            let mut d=indexed_blend_fixture();let mut m=M([0;512]);
            d.depth_policy=DepthPolicy{compare,write};d.depth.fill(321);
            d.depth_initialized=false;
            let depth=d.depth;let stencil=d.stencil;
            let target=d.target.unwrap();
            assert_eq!(d.record(Work::Clear{target,color:0xffff0000}),OK);
            assert_eq!(d.call(&mut m,154,[80,6,1,0,0]),OK);assert!(d.execute_work());
            assert_eq!(&d.storage[1][4*(8*32+8)..4*(8*32+8)+4],&0xffff0080u32.to_le_bytes());
            assert_eq!(d.depth,depth);assert_eq!(d.stencil,stencil);assert!(!d.depth_initialized);
        }}
    }
    #[test]fn depth_disabled_and_write_zero_preserve_depth_with_stencil(){
        for compare in [0,8]{
            let mut d=indexed_blend_fixture();let mut m=M([0;512]);
            d.pipeline_mode=2;d.depth_policy=DepthPolicy{compare,write:false};
            d.depth_generation=1;d.depth_state=DEPTH_WRITE;d.depth_bound=Some(1);
            d.depth_initialized=compare!=0;d.depth.fill(123);
            d.stencil_enabled=true;d.stencil_initialized=true;d.stencil_ref=7;
            d.scissor=Region::checked(0,0,12,32).unwrap();
            assert_eq!(d.call(&mut m,154,[80,6,1,0,0]),OK);assert!(d.execute_work());
            assert!(d.depth.iter().all(|&z|z==123));assert_eq!(d.depth_initialized,compare!=0);
            assert_eq!(d.stencil[8*32+8],7);assert_eq!(d.stencil[0],0);assert_eq!(d.stencil[8*32+16],0);
            d.count=0;d.pipeline_mode=3;d.stencil_ref=9;
            let color=d.storage[1].to_vec();let depth=d.depth;let stencil=d.stencil;
            assert_eq!(d.call(&mut m,154,[80,6,1,0,0]),OK);assert!(d.execute_work());
            assert_eq!(&d.storage[1],&color[..]);assert_eq!(d.depth,depth);assert_eq!(d.stencil,stencil);
            // Disabled depth still checks the bound resource generation.
            d.depth_generation=2;assert!(!d.execute_work());
        }
    }
    fn indexed_blend_fixture()->Objects{
        let mut d=Objects::new(48,56);
        d.refs=[5,0,0,0,1,1,0,1,1,1,1,0,0,0,0];d.open=true;
        d.root_generation=1;d.pipeline_generation=1;d.pipeline_root=1;d.pipeline_mode=4;d.blend_mask=3;
        d.root=Some(RootLayout{count:2,kinds:[1,2,0,0]});
        d.buffers[0]=Buffer{size:512,generation:1,..Buffer::EMPTY};
        d.buffers[1]=Buffer{size:4096,generation:1,texture:true,state:RENDER_TARGET,..Buffer::EMPTY};
        d.storage[0][..16].copy_from_slice(&[4,4,255,255,24,4,255,255,4,24,255,255,24,24,255,255]);
        d.storage[0][256..268].copy_from_slice(&[0,0,1,0,2,0,2,0,1,0,3,0]);
        d.binding=RootState{generation:1,bindings:[Binding::Cbv(d.resolve_va(d.va(0),256).unwrap()),Binding::Constant(0xff),Binding::Empty,Binding::Empty]};
        d.target=d.resource(104);d.pipeline_bound=1;d.topology=4;
        d.index_view=d.resolve_range(d.va(0)+256,12);d.blend=Blend{factor:[1;4]};d
    }
    #[test]fn indexed_blend_shared_edges_overlap_depth_and_late_rollback(){
        let mut m=M([0;512]);let mut d=indexed_blend_fixture();let target=d.target.unwrap();
        // z=65535 must still produce fragments when there is no DSV.
        assert_eq!(d.record(Work::Clear{target,color:0xffff0000}),OK);
        assert_eq!(d.call(&mut m,154,[80,6,1,0,0]),OK);
        assert!(d.execute_work());
        for y in 0..32{for x in 0..32{
            let expected=if (4..24).contains(&x)&&(4..24).contains(&y){0xffff0080u32}else{0xffff0000};
            assert_eq!(&d.storage[1][4*(y*32+x)..4*(y*32+x)+4],&expected.to_le_bytes());
        }}
        // Malformed geometry in primitive two is discovered after primitive
        // one has already written to staging; nothing may reach live backing.
        let saved=d.storage[1].to_vec();d.storage[0][12]=99;
        assert!(!d.execute_work());assert_eq!(&d.storage[1],&saved[..]);
        d.storage[0][12]=24;
        // Two identical primitives blend twice, including equal-depth samples.
        d.count=0;d.storage[0][262..268].copy_from_slice(&[0,0,1,0,2,0]);
        assert_eq!(d.record(Work::Clear{target,color:0xffff0000}),OK);
        assert_eq!(d.call(&mut m,154,[80,6,1,0,0]),OK);assert!(d.execute_work());
        for y in 0..32{for x in 0..32{
            let expected=if x>=4&&y>=4&&x+y<27{0xffff00c0u32}else{0xffff0000};
            assert_eq!(&d.storage[1][4*(y*32+x)..4*(y*32+x)+4],&expected.to_le_bytes());
        }}
        // An invalid second primitive must roll back the first and the clear.
        let saved=d.storage[1].to_vec();let depth=d.depth;let stencil=d.stencil;
        d.storage[0][266]=64;assert!(!d.execute_work());
        assert_eq!(&d.storage[1],&saved[..]);assert_eq!(d.depth,depth);assert_eq!(d.stencil,stencil);
        // With a DSV, strict LESS admits only the first equal-depth primitive.
        d.storage[0][266]=2;for i in [2,6,10,14]{d.storage[0][i..i+2].copy_from_slice(&10u16.to_le_bytes());}
        d.count=0;d.depth_generation=1;d.depth_state=DEPTH_WRITE;d.depth_bound=Some(1);
        d.scissor=Region::checked(0,0,12,32).unwrap();
        assert_eq!(d.record(Work::Clear{target,color:0xffff0000}),OK);
        assert_eq!(d.record(Work::ClearDepth{generation:1,value:u16::MAX}),OK);
        assert_eq!(d.call(&mut m,154,[80,6,1,0,0]),OK);assert!(d.execute_work());
        for y in 0..32{for x in 0..32{
            let inside=x>=4&&x<12&&y>=4&&x+y<27;let j=y*32+x;
            let expected=if inside{0xffff0080u32}else{0xffff0000};
            assert_eq!(&d.storage[1][4*j..4*j+4],&expected.to_le_bytes());
            assert_eq!(d.depth[j],if inside{10}else{u16::MAX});
        }}
    }
    #[test]fn blend_factors_masks_snapshots_and_rollback(){
        let mut d=Objects::new(48,56);let mut m=M([0;512]);
        d.refs=[4,0,0,0,1,1,0,1,1,1,0,0,0,0,0];d.open=true;d.root_generation=1;d.pipeline_generation=1;d.pipeline_root=1;d.pipeline_mode=4;d.blend_mask=3;
        d.root=Some(RootLayout{count:2,kinds:[1,2,0,0]});
        d.buffers[0]=Buffer{size:512,generation:1,..Buffer::EMPTY};
        d.buffers[1]=Buffer{size:4096,generation:1,texture:true,state:RENDER_TARGET,..Buffer::EMPTY};
        d.storage[0][..12].copy_from_slice(&[4,4,0,0,24,4,0,0,4,24,0,0]);
        let v=d.resolve_va(d.va(0),256).unwrap();let target=d.resource(104).unwrap();
        let draw=|rgb,blend|Work::Draw{binding:RootState{generation:1,bindings:[Binding::Cbv(v),Binding::Constant(rgb),Binding::Empty,Binding::Empty]},pipeline:1,target,indices:None,vertices:None,viewport:Region::FULL,scissor:Region::FULL,depth:None,stencil_ref:0,blend};
        assert_eq!(d.record(Work::Clear{target,color:0xffff0000}),OK);
        for i in 0..4{m.0[128+4*i..132+4*i].copy_from_slice(&0x3f000000u32.to_le_bytes());}
        assert_eq!(d.call(&mut m,164,[80,128,0,0,0]),OK);
        assert_eq!(d.record(draw(0xff,d.blend)),OK);
        for (i,b) in [0x3f000000u32,0x3f800000,0,0x3f800000].into_iter().enumerate(){m.0[128+4*i..132+4*i].copy_from_slice(&b.to_le_bytes());}
        assert_eq!(d.call(&mut m,164,[80,128,0,0,0]),OK);
        assert_eq!(d.record(draw(0xff00,d.blend)),OK);
        assert_eq!(d.call(&mut m,164,[80,0,0,0,0]),OK);assert_eq!(d.blend,Blend::ONE);
        assert!(d.execute_work());
        for y in 0..32{for x in 0..32{let i=4*(y*32+x);let expected=if x>=4&&y>=4&&x+y<=27{0xffffff40u32}else{0xffff0000};assert_eq!(&d.storage[1][i..i+4],&expected.to_le_bytes());}}
        let saved=d.storage[1].to_vec();d.storage[0][0]=99;
        assert!(!d.execute_work());assert_eq!(&d.storage[1],&saved[..]);
        d.reset_work();assert_eq!(d.blend,Blend::ONE);
        m.0[128..132].copy_from_slice(&0x7fc00000u32.to_le_bytes());
        assert_eq!(d.call(&mut m,164,[80,128,0,0,0]),INVALID);assert!(d.poisoned);
        assert_eq!(Blend{factor:[1;4]}.apply(0xffffffff,0,15),0x80808080);
        assert_eq!(Blend::ONE.apply(0xffffffff,0x12345678,0),0x12345678);
    }
    #[test]fn stencil_replace_equal_and_rollback(){
        let mut d=Objects::new(48,56);
        d.refs=[5,0,0,0,1,1,0,1,1,1,1,0,0,0,0];d.open=true;d.root_generation=1;d.pipeline_generation=1;d.pipeline_root=1;
        d.root=Some(RootLayout{count:2,kinds:[1,2,0,0]});
        d.buffers[0]=Buffer{size:512,generation:1,..Buffer::EMPTY};
        d.buffers[1]=Buffer{size:4096,generation:1,texture:true,state:RENDER_TARGET,..Buffer::EMPTY};
        d.depth_generation=1;d.depth_state=DEPTH_WRITE;d.stencil_enabled=true;d.pipeline_mode=2;
        d.storage[0][..12].copy_from_slice(&[4,4,20,0,24,4,20,0,4,24,20,0]);
        let v=d.resolve_va(d.va(0),256).unwrap();let target=d.resource(104).unwrap();
        let draw=|rgb,reference|Work::Draw{binding:RootState{generation:1,bindings:[Binding::Cbv(v),Binding::Constant(rgb),Binding::Empty,Binding::Empty]},pipeline:1,target,indices:None,vertices:None,viewport:Region::FULL,scissor:Region::FULL,depth:Some(1),stencil_ref:reference,blend:Blend::ONE};
        assert_eq!(d.record(Work::ClearBoth{generation:1,depth:u16::MAX,stencil:0}),OK);
        assert_eq!(d.record(draw(0xff,7)),OK);assert!(d.execute_work());
        assert_eq!(d.stencil[8*32+8],7);assert_eq!(d.stencil[1*32+1],0);
        d.reset_work();d.pipeline_mode=3;
        d.storage[0][..12].copy_from_slice(&[0,0,0,0,32,0,0,0,0,32,0,0]);
        assert_eq!(d.record(draw(0xff00,7)),OK);assert!(d.execute_work());
        for y in 0..32{for x in 0..32{
            let i=y*32+x;let inside=x>=4&&y>=4&&x+y<=27;
            let expected=if inside{0xff00ff00u32}else{0};
            assert_eq!(&d.storage[1][4*i..4*i+4],&expected.to_le_bytes());
            assert_eq!(d.stencil[i],if inside{7}else{0});
            assert_eq!(d.depth[i],if inside{0}else{u16::MAX});
        }}
        let saved=d.stencil;let color=d.storage[1].to_vec();let depth=d.depth;
        d.reset_work();assert_eq!(d.record(Work::ClearStencil{generation:1,value:99}),OK);
        assert_eq!(d.record(Work::ClearStencil{generation:2,value:0}),OK);
        assert!(!d.execute_work());assert_eq!(d.stencil,saved);assert_eq!(d.depth,depth);assert_eq!(&d.storage[1],&color[..]);
    }
    #[test]fn persistent_depth_and_scissor_rollback(){
        let mut d=Objects::new(48,56);
        d.refs=[5,0,0,0,1,1,0,1,1,1,1,0,0,0,0];d.open=true;d.root_generation=1;d.pipeline_generation=1;d.pipeline_root=1;
        d.root=Some(RootLayout{count:2,kinds:[1,2,0,0]});
        d.buffers[0]=Buffer{size:512,generation:1,..Buffer::EMPTY};
        d.buffers[1]=Buffer{size:4096,generation:1,texture:true,state:RENDER_TARGET,..Buffer::EMPTY};
        d.depth_generation=1;d.depth_state=DEPTH_WRITE;
        d.storage[0][..12].copy_from_slice(&[4,4,10,0,24,4,10,0,4,24,10,0]);
        let v=d.resolve_va(d.va(0),256).unwrap();let target=d.resource(104).unwrap();
        let binding=|rgb|RootState{generation:1,bindings:[Binding::Cbv(v),Binding::Constant(rgb),Binding::Empty,Binding::Empty]};
        let draw=|rgb,scissor|Work::Draw{binding:binding(rgb),pipeline:1,target,indices:None,vertices:None,viewport:Region::FULL,scissor,depth:Some(1),stencil_ref:0,blend:Blend::ONE};
        assert_eq!(d.record(Work::ClearDepth{generation:1,value:u16::MAX}),OK);
        assert_eq!(d.record(draw(0xff,Region::checked(0,0,12,32).unwrap())),OK);
        assert!(d.execute_work());assert_eq!(d.depth[8*32+8],10);assert_eq!(d.depth[8*32+16],u16::MAX);
        d.reset_work();d.storage[0][2]=20;d.storage[0][6]=20;d.storage[0][10]=20;
        assert_eq!(d.record(draw(0xff00,Region::FULL)),OK);assert!(d.execute_work());
        let pixel=|d:&Objects,x:usize,y:usize|u32::from_le_bytes(d.storage[1][4*(y*32+x)..4*(y*32+x)+4].try_into().unwrap());
        assert_eq!(pixel(&d,8,8),0xff0000ff);assert_eq!(pixel(&d,16,8),0xff00ff00);
        let saved=d.depth;let color=d.storage[1].to_vec();
        d.reset_work();assert_eq!(d.record(Work::ClearDepth{generation:1,value:0}),OK);
        assert_eq!(d.record(Work::ClearDepth{generation:2,value:0}),OK);
        assert!(!d.execute_work());assert_eq!(d.depth,saved);assert_eq!(&d.storage[1],&color[..]);
    }
    #[test]fn viewport_scissor_snapshot_and_clipped_pixels(){
        let mut d=Objects::new(48,56);
        let mut m=M([0;512]);
        d.refs=[4,0,0,0,1,1,0,1,1,1,0,0,0,0,0];d.open=true;d.root_generation=1;d.pipeline_generation=1;d.pipeline_root=1;
        d.root=Some(RootLayout{count:2,kinds:[1,2,0,0]});
        d.buffers[0]=Buffer{size:512,generation:1,..Buffer::EMPTY};
        d.buffers[1]=Buffer{size:4096,generation:1,texture:true,state:RENDER_TARGET,..Buffer::EMPTY};
        d.storage[0][..12].copy_from_slice(&[4,4,0,0,24,4,0,0,4,24,0,0]);
        for (i,v) in [0x41000000u32,0x40800000,0x41800000,0x41800000,0,0x3f800000].into_iter().enumerate(){m.0[128+i*4..132+i*4].copy_from_slice(&v.to_le_bytes());}
        for (i,v) in [12u32,8,17,15].into_iter().enumerate(){m.0[160+i*4..164+i*4].copy_from_slice(&v.to_le_bytes());}
        assert_eq!(d.call(&mut m,159,[80,1,128,0,0]),OK);
        assert_eq!(d.call(&mut m,160,[80,1,160,0,0]),OK);
        let v=d.resolve_va(d.va(0),256).unwrap();let target=d.resource(104).unwrap();
        let binding=RootState{generation:1,bindings:[Binding::Cbv(v),Binding::Constant(0x123456),Binding::Empty,Binding::Empty]};
        assert_eq!(d.record(Work::Clear{target,color:0xffff0000}),OK);
        assert_eq!(d.record(Work::Draw{binding,pipeline:1,target,indices:None,vertices:None,viewport:d.viewport,scissor:d.scissor,depth:None,stencil_ref:0,blend:Blend::ONE}),OK);
        d.viewport=Region::FULL;d.scissor=Region::FULL;
        assert!(d.execute_work());
        for y in 0..32{for x in 0..32{let i=4*(y*32+x);let expected=if (12..17).contains(&x)&&(8..15).contains(&y)&&x+y<=25{0xff123456u32}else{0xffff0000};assert_eq!(&d.storage[1][i..i+4],&expected.to_le_bytes());}}
        assert_eq!(Region::integer(0x7fc00000),None);assert_eq!(Region::integer(0x3fc00000),None);
        assert_eq!(d.call(&mut m,159,[80,2,128,0,0]),INVALID);
        d.reset_work();assert_eq!(d.viewport,Region::FULL);assert_eq!(d.scissor,Region::FULL);
    }
    #[test]fn texture_clear_draw_and_state_rollback(){
        let mut d=Objects::new(48,56);
        d.refs=[4,0,0,0,1,1,0,1,1,1,0,0,0,0,0];d.open=true;d.root_generation=1;d.pipeline_generation=1;d.pipeline_root=1;
        d.root=Some(RootLayout{count:2,kinds:[1,2,0,0]});
        d.buffers[0]=Buffer{size:512,generation:1,..Buffer::EMPTY};
        d.buffers[1]=Buffer{size:4096,generation:1,texture:true,..Buffer::EMPTY};
        d.storage[0][256..268].copy_from_slice(&[4,4,0,0,24,4,0,0,4,24,0,0]);
        let v=d.resolve_va(d.va(0),256).unwrap();let vertices=d.resolve_range(d.va(0)+256,12).unwrap();
        let target=d.resource(104).unwrap();
        let binding=RootState{generation:1,bindings:[Binding::Cbv(v),Binding::Constant(0x123456),Binding::Empty,Binding::Empty]};
        assert_eq!(d.record(Work::Barrier{resource:target,before:COMMON,after:RENDER_TARGET}),OK);
        assert_eq!(d.record(Work::Clear{target,color:0xffff0000}),OK);
        assert_eq!(d.record(Work::Draw{binding,pipeline:1,target,indices:None,vertices:Some(vertices),viewport:Region::FULL,scissor:Region::FULL,depth:None,stencil_ref:0,blend:Blend::ONE}),OK);
        assert!(d.execute_work());assert_eq!(d.buffers[1].state,RENDER_TARGET);
        for y in 0..32{for x in 0..32{let i=4*(y*32+x);let expected=if x>=4&&y>=4&&x+y<=27{0xff123456u32}else{0xffff0000};assert_eq!(&d.storage[1][i..i+4],&expected.to_le_bytes());}}
        let saved=d.storage[1].to_vec();assert!(!d.execute_work());assert_eq!(&d.storage[1],&saved[..]);
    }
    #[test]fn indexed_draw_uses_indices_and_rejects_invalid_index(){
        let mut d=Objects::new(48,56);
        d.refs=[4,0,0,0,1,1,0,1,1,1,0,0,0,0,0];d.open=true;d.root_generation=1;d.pipeline_generation=1;d.pipeline_root=1;
        d.root=Some(RootLayout{count:2,kinds:[1,2,0,0]});
        d.buffers[0]=Buffer{size:512,generation:1,..Buffer::EMPTY};
        d.buffers[1]=Buffer{size:4096,generation:1,..Buffer::EMPTY};
        d.storage[0][..16].copy_from_slice(&[4,4,0,0,24,4,0,0,4,24,0,0,24,24,0,0]);
        d.storage[0][256..268].copy_from_slice(&[0,0,1,0,2,0,2,0,1,0,3,0]);
        let v=d.resolve_va(d.va(0),256).unwrap();let target=d.resource(104).unwrap();
        let indices=d.resolve_range(d.va(0)+256,12).unwrap();
        let binding=RootState{generation:1,bindings:[Binding::Cbv(v),Binding::Constant(0x123456),Binding::Empty,Binding::Empty]};
        assert_eq!(d.record(Work::Draw{binding,pipeline:1,target,indices:Some(indices),vertices:None,viewport:Region::FULL,scissor:Region::FULL,depth:None,stencil_ref:0,blend:Blend::ONE}),OK);
        assert!(d.execute_work());
        for y in 0..32{for x in 0..32{let i=4*(y*32+x);let expected=if (4..24).contains(&x)&&(4..24).contains(&y){0x123456u32}else{0};assert_eq!(&d.storage[1][i..i+4],&expected.to_le_bytes());}}
        let saved=d.storage[1].to_vec();d.storage[0][266]=64;
        assert!(!d.execute_work());assert_eq!(&d.storage[1],&saved[..]);
    }
    #[test]fn draw_transaction_rasterizes_and_rolls_back(){
        let mut d=Objects::new(48,56);
        d.refs=[4,0,0,0,1,1,0,1,1,1,0,0,0,0,0];d.open=true;d.root_generation=1;d.pipeline_generation=1;d.pipeline_root=1;
        d.root=Some(RootLayout{count:2,kinds:[1,2,0,0]});
        d.buffers[0]=Buffer{size:512,generation:1,..Buffer::EMPTY};
        d.buffers[1]=Buffer{size:4096,generation:1,..Buffer::EMPTY};
        d.storage[0][..12].copy_from_slice(&[4,4,0,0,24,4,0,0,4,24,0,0]);
        let v=d.resolve_va(d.va(0),256).unwrap();let target=d.resource(104).unwrap();
        let binding=RootState{generation:1,bindings:[Binding::Cbv(v),Binding::Constant(0x123456),Binding::Empty,Binding::Empty]};
        assert_eq!(d.record(Work::Draw{binding,pipeline:1,target,indices:None,vertices:None,viewport:Region::FULL,scissor:Region::FULL,depth:None,stencil_ref:0,blend:Blend::ONE}),OK);
        assert!(d.execute_work());
        for y in 0..32{for x in 0..32{let i=4*(y*32+x);let expected=if x>=4&&y>=4&&x+y<=27{0x123456u32}else{0};assert_eq!(&d.storage[1][i..i+4],&expected.to_le_bytes());}}
        let saved=d.storage[1].to_vec();
        d.storage[0][0]=99;assert!(!d.execute_work());assert_eq!(&d.storage[1],&saved[..]);
        d.storage[0][0]=4;
        assert_eq!(d.record(Work::Barrier{resource:target,before:COMMON,after:COPY_SOURCE}),OK);
        assert!(!d.execute_work());assert_eq!(&d.storage[1],&saved[..]);
    }
    #[test]fn root_binding_snapshot_and_lifetime(){
        let mut d=Objects::new(48,56);let mut m=M([0;512]);
        d.refs=[3,0,0,0,1,1,0,0,1,0,0,0,0,0,0];d.open=true;d.root_generation=1;
        let raw=*b"SVROOT01\x02\x01\x02\0\0\0\0\0";
        d.root=RootLayout::parse(raw);assert!(d.root.is_some());
        let mut bad=raw;bad[10]=3;assert!(RootLayout::parse(bad).is_none());
        d.buffers[0]=Buffer{size:512,generation:1,..Buffer::EMPTY};
        let va=d.va(0);assert_eq!(d.call(&mut m,144,[80,112,0,0,0]),OK);
        assert_eq!(d.call(&mut m,145,[80,0,va,0,0]),OK);
        assert_eq!(d.call(&mut m,146,[80,1,7,0,0]),OK);
        assert_eq!(d.call(&mut m,147,[80,0,0,0,0]),OK);
        assert_eq!(d.call(&mut m,146,[80,1,9,0,0]),OK);
        match d.work[0]{Work::CheckBindings(s)=>assert_eq!(s.bindings[1],Binding::Constant(7)),_=>panic!()}
        assert!(d.execute_work());
        d.buffers[0].generation+=1;assert!(!d.execute_work());
        d.reset_work();assert_eq!(d.binding,RootState::EMPTY);
    }
    #[test]fn descriptor_generation_bounds_and_live_views(){
        let mut d=Objects::new(48,56);
        let mut m=M([0;512]);
        d.refs=[3,0,0,0,0,1,1,0,0,0,0,0,0,0,0];
        d.buffers[0]=Buffer{size:512,generation:1,..Buffer::EMPTY};
        d.descriptors=4;d.heap_generation=1;
        let va=d.call(&mut m,138,[88,0,0,0,0]);
        let h=d.call(&mut m,139,[96,0,0,0,0]);
        assert_eq!(d.descriptor_slot(h+128),None);assert_eq!(d.descriptor_slot(h+1),None);
        assert!(d.resolve_va(va+1,256).is_none());assert!(d.resolve_va(va+256,512).is_none());
        m.0[128..136].copy_from_slice(&(va+256).to_le_bytes());m.0[136..140].copy_from_slice(&256u32.to_le_bytes());
        assert_eq!(d.call(&mut m,140,[48,128,h,0,0]),OK);
        assert_eq!(d.call(&mut m,141,[48,1,h+32,h,0]),OK);
        d.storage[0][256]=99;
        assert_eq!(d.call(&mut m,142,[96,h+32,160,256,0]),OK);assert_eq!(m.0[160],99);
        assert_eq!(d.call(&mut m,110,[88,0,0,0,0]),0);
        assert_eq!(d.call(&mut m,142,[96,h+32,160,256,0]),INVALID);
        d.refs[5]=1;d.buffers[0].generation+=1;d.buffers[0].size=512;
        assert!(d.resolve_va(va,256).is_none());
        assert_eq!(d.call(&mut m,142,[96,h+32,160,256,0]),INVALID);
        d.heap_generation+=1;assert_eq!(d.descriptor_slot(h),None);
        assert_eq!(d.call(&mut m,140,[48,128,h,0,0]),INVALID);assert!(d.removed);
    }
    #[test]fn command_transactions_and_stale_generations(){
        let mut d=Objects::new(48,56);
        d.refs=[1,0,1,1,1,1,0,1,0,0,0,0,0,0,0];d.open=true;d.list_epoch=1;
        d.buffers[0]=Buffer{size:64,generation:1,..Buffer::EMPTY};d.buffers[1]=Buffer{size:64,generation:1,..Buffer::EMPTY};
        d.storage[0][..4].copy_from_slice(b"test");
        let src=d.resource(88).unwrap();let dst=d.resource(104).unwrap();
        let w=Work::Copy{dst,src,dst_offset:4,src_offset:0,len:4};
        assert_eq!(d.record(Work::Barrier{resource:src,before:COMMON,after:COPY_SOURCE}),OK);
        assert_eq!(d.record(Work::Barrier{resource:dst,before:COMMON,after:COPY_DEST}),OK);
        assert_eq!(d.record(w),OK);assert_eq!(&d.storage[1][..8],&[0;8]);
        assert_eq!(d.record(Work::Barrier{resource:dst,before:COMMON,after:COPY_SOURCE}),OK);
        assert!(!d.execute_work());assert_eq!(&d.storage[1][..8],&[0;8]);
        d.count-=1;assert!(d.execute_work());assert_eq!(&d.storage[1][4..8],b"test");
        assert!(d.execute_work()); // decay permits resubmission
        d.storage[1].fill(0);d.buffers[1].generation+=1;
        assert!(!d.execute_work());assert_eq!(&d.storage[1][..8],&[0;8]);
        d.reset_work();assert_eq!(d.count,0);
    }
    #[test]fn buffer_and_descriptor_bounds(){
        let mut m=M([0;512]);m.0[16..32].copy_from_slice(&DEVICE);m.0[32..48].copy_from_slice(&RESOURCE);m.0[96..112].copy_from_slice(&HEAP);
        let mut d=Objects::new(48,56);
        assert_eq!(d.call(&mut m,107,[16,128,48,56,0]),OK);
        m.0[200]=1;m.0[212]=1;m.0[216]=1;
        m.0[240]=1;m.0[256..264].copy_from_slice(&64u64.to_le_bytes());
        m.0[264]=1;m.0[268]=1;m.0[270]=1;m.0[276]=1;m.0[284]=1;
        assert_eq!(d.call(&mut m,129,[48,200,240,32,136]),OK);
        assert_eq!(d.call(&mut m,134,[88,0,320,64,0]),OK);
        assert_eq!(&m.0[320..384],&[0;64]);
        m.0[400..404].copy_from_slice(b"test");
        assert_eq!(d.call(&mut m,133,[88,60,400,4,0]),OK);
        assert_eq!(d.call(&mut m,133,[88,61,400,4,0]),INVALID);
        assert_eq!(d.call(&mut m,134,[88,60,410,4,0]),OK);
        assert_eq!(&m.0[410..414],b"test");
        m.0[164]=9;assert_eq!(d.call(&mut m,130,[48,160,96,144,0]),INVALID);
        m.0[164]=4;assert_eq!(d.call(&mut m,130,[48,160,96,144,0]),OK);
        assert_eq!(d.call(&mut m,135,[96,0,0,0,0]),4);
        assert_eq!(d.call(&mut m,110,[88,0,0,0,0]),0);
        assert_eq!(d.call(&mut m,129,[48,200,240,32,136]),OK);
        assert_eq!(d.call(&mut m,134,[88,60,410,4,0]),OK);assert_eq!(&m.0[410..414],&[0;4]);
        for a in [88,96,48]{d.call(&mut m,110,[a,0,0,0,0]);}assert!(d.empty());
    }
    #[test]fn queue_allocator_list_epoch_and_removal(){
        let mut m=M([0;512]);for (offset,id) in [(16,DEVICE),(32,FENCE),(80,QUEUE),(96,ALLOC),(112,LIST)]{m.0[offset..offset+16].copy_from_slice(&id);}
        let mut d=Objects::new(48,56);
        assert_eq!(d.call(&mut m,107,[16,128,48,56,0]),OK);
        assert_eq!(d.call(&mut m,118,[48,160,80,136,0]),OK);
        assert_eq!(d.call(&mut m,119,[48,0,96,144,0]),OK);
        assert_eq!(d.call(&mut m,120,[48,0,72,112,152]),OK);
        assert_eq!(d.call(&mut m,121,[72,0,0,0,0]),FAIL);
        assert_eq!(d.call(&mut m,123,[80,0,0,0,0]),OK);
        m.0[184..192].copy_from_slice(&80u64.to_le_bytes());
        assert_eq!(d.call(&mut m,125,[64,1,184,0,0]),OK);
        assert_eq!(d.submitted,1);
        assert_eq!(d.call(&mut m,121,[72,0,0,0,0]),OK);
        assert_eq!(d.call(&mut m,124,[80,72,0,0,0]),OK);
        assert_eq!(d.call(&mut m,123,[80,0,0,0,0]),OK);
        assert_eq!(d.call(&mut m,125,[64,1,184,0,0]),OK);
        assert_eq!(d.call(&mut m,121,[72,0,0,0,0]),OK);
        assert_eq!(d.call(&mut m,125,[64,1,184,0,0]),REMOVED);
        assert_eq!(d.submitted,2);
        assert_eq!(d.call(&mut m,117,[48,0,0,0,0]),REMOVED);
        for a in [80,72,64,48]{d.call(&mut m,110,[a,0,0,0,0]);}
        assert!(d.empty());
    }
    #[test]fn lifetime_and_cpu_fence(){
        let mut m=M([0;512]);m.0[16..32].copy_from_slice(&DEVICE);m.0[32..48].copy_from_slice(&FENCE);
        let mut d=Objects::new(64,72);let mut peer=Objects::new(64,72);
        assert_eq!(d.call(&mut m,107,[16,128,64,72,0]),OK);
        assert_eq!(peer.call(&mut m,111,[64,0,0,0,0]),0);
        assert_eq!(d.call(&mut m,112,[64,7,1,32,136]),INVALID);
        assert_eq!(d.call(&mut m,112,[64,7,0,32,136]),OK);
        assert_eq!(d.call(&mut m,112,[64,8,0,32,144]),FAIL);
        assert_eq!(d.call(&mut m,114,[72,0,0,0,0]),7);
        assert_eq!(d.call(&mut m,115,[72,9,0,0,0]),OK);
        assert_eq!(d.call(&mut m,115,[72,3,0,0,0]),OK);
        assert_eq!(d.call(&mut m,116,[72,4,0,0,0]),NOT_IMPL);
        assert_eq!(d.call(&mut m,116,[72,3,0,0,0]),OK);
        assert_eq!(d.call(&mut m,110,[64,0,0,0,0]),1);
        assert_eq!(d.call(&mut m,113,[72,16,144,0,0]),OK);
        assert_eq!(d.call(&mut m,110,[64,0,0,0,0]),1);
        assert_eq!(d.call(&mut m,110,[72,0,0,0,0]),0);
        assert!(d.empty());assert_eq!(d.call(&mut m,114,[72,0,0,0,0]),u64::MAX);
        assert!(peer.empty());
    }
}
