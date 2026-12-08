//! Restricted standard DXIL CPU draw path; not a public D3D12 pipeline.
use super::{Device,Handle,State,Vertex,Error,Result,SIDE,PIXELS,area,edge,Command};
use crate::{shader_container::Container,shader_signature::StageSignatures,shader_metadata,shader_module_values::{self,IoProgram,TextureView}};

#[derive(Clone,Copy)]
pub struct Pipeline{vertex:IoProgram,pixel:IoProgram,kind:u8,addressed:Option<shader_module_values::TextureSampler>,mipped:bool,min_lod:f32,max_lod:f32}
impl Pipeline{
    pub fn compile(vs:&[u8],ps:&[u8])->Result<Self>{Self::compile_kind(vs,ps,0)}
    pub fn compile_cbv(vs:&[u8],ps:&[u8])->Result<Self>{Self::compile_kind(vs,ps,1)}
    pub fn compile_texture(vs:&[u8],ps:&[u8])->Result<Self>{Self::compile_kind(vs,ps,2)}
    pub fn compile_sampled(vs:&[u8],ps:&[u8],filter:shader_module_values::TextureFilter)->Result<Self>{
        Self::compile_kind(vs,ps,match filter{shader_module_values::TextureFilter::Point=>3,shader_module_values::TextureFilter::Linear=>4})
    }
    pub fn compile_addressed_sampled(vs:&[u8],ps:&[u8],sampler:shader_module_values::TextureSampler)->Result<Self>{
        let mut p=Self::compile_sampled(vs,ps,sampler.filter)?;p.addressed=Some(sampler);Ok(p)
    }
    pub fn compile_dynamic_sampled(vs:&[u8],ps:&[u8])->Result<Self>{Self::compile_kind(vs,ps,6)}
    pub fn needs_mips(&self)->bool{self.mipped}
    pub fn needs_dynamic_sampler(&self)->bool{matches!(self.kind,5|6)}
    // Resolve a captured sampler for this draw only. The owned PSO stays
    // dynamic, and callers may never override a static sampler.
    pub fn resolve_sampler(&self,filter:Option<(shader_module_values::TextureSampler,f32,f32)>)->Result<Self>{
        match (self.needs_dynamic_sampler(),filter){
            (true,Some((f,min_lod,max_lod))) if min_lod.is_finite()&&max_lod.is_finite()&&min_lod>=0.0&&min_lod<=max_lod=>Ok(Self{kind:match f.filter{shader_module_values::TextureFilter::Point=>3,shader_module_values::TextureFilter::Linear=>4},addressed:Some(f),min_lod,max_lod,..*self}),
            (false,None)=>Ok(*self),_=>Err(Error::Invalid),
        }
    }
    pub fn needs_cbv(&self)->bool{self.kind==1}
    pub fn needs_texture(&self)->bool{matches!(self.kind,2..=6)}
    pub fn sampler_filter(&self)->Option<shader_module_values::TextureFilter>{match self.kind{3=>Some(shader_module_values::TextureFilter::Point),4=>Some(shader_module_values::TextureFilter::Linear),_=>None}}
    fn compile_kind(vs:&[u8],ps:&[u8],kind:u8)->Result<Self>{
        let vc=Container::parse(vs).map_err(|_|Error::Invalid)?;
        let pc=Container::parse(ps).map_err(|_|Error::Invalid)?;
        let v=StageSignatures::inspect(&vc).map_err(|_|Error::Invalid)?;
        let p=StageSignatures::inspect(&pc).map_err(|_|Error::Invalid)?;
        StageSignatures::link_simple(&v,&p).map_err(|_|Error::Invalid)?;
        let [input]=p.input.elements()else{return Err(Error::Invalid);};
        if input.system!=1||!input.name.eq_ignore_ascii_case("SV_Position"){return Err(Error::Invalid);}
        let compile=|c:&Container<'_>,s:&StageSignatures<'_>,resource:u8|{
            let program=c.program().map_err(|_|Error::Invalid)?;
            let m=shader_metadata::inspect(program.payload,program.stage).map_err(|_|Error::Invalid)?;
            match resource{1=>shader_module_values::compile_stage_cbv(program.payload,&m,program.major,program.minor,s),2=>shader_module_values::compile_stage_texture(program.payload,&m,program.major,program.minor,s),3..=5=>shader_module_values::compile_stage_sampled(program.payload,&m,program.major,program.minor,s),6=>shader_module_values::compile_stage_mipped(program.payload,&m,program.major,program.minor,s),_=>shader_module_values::compile_stage_io(program.payload,&m,program.major,program.minor,s)}.map_err(|_|Error::Invalid)
        };
        Ok(Self{vertex:compile(&vc,&v,0)?,pixel:compile(&pc,&p,kind)?,kind,addressed:None,mipped:kind==6,min_lod:0.0,max_lod:0.0})
    }
}
/// Deliberately bounded CPU reference state, not public D3D12 ABI state.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Compare{Never,Less,Equal,LessEqual,Greater,NotEqual,GreaterEqual,Always}
impl Compare{
    fn accepts(self,incoming:u16,stored:u16)->bool{
        match self{
            Self::Never=>false,Self::Less=>incoming<stored,Self::Equal=>incoming==stored,
            Self::LessEqual=>incoming<=stored,Self::Greater=>incoming>stored,
            Self::NotEqual=>incoming!=stored,Self::GreaterEqual=>incoming>=stored,Self::Always=>true,
        }
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct DepthState{pub compare:Compare,pub write:bool}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Viewport{pub x:u8,pub y:u8,pub width:u8,pub height:u8,pub min_depth:f32,pub max_depth:f32}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Scissor{pub left:u8,pub top:u8,pub right:u8,pub bottom:u8}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Cull{None,Front,Back}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum FrontFace{Clockwise,CounterClockwise}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct RasterState{pub cull:Cull,pub front:FrontFace}
impl RasterState{
    fn rejects(self,area:i32)->bool{
        // Positive oriented area is clockwise in the y-down framebuffer.
        let front=match self.front{FrontFace::Clockwise=>area>0,FrontFace::CounterClockwise=>area<0};
        match self.cull{Cull::None=>false,Cull::Front=>front,Cull::Back=>!front}
    }
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct DrawState{pub viewport:Viewport,pub scissor:Scissor,pub depth:Option<DepthState>,pub raster:RasterState}
impl DrawState{
    pub const DEFAULT:Self=Self{
        viewport:Viewport{x:0,y:0,width:SIDE as u8,height:SIDE as u8,min_depth:0.0,max_depth:1.0},
        scissor:Scissor{left:0,top:0,right:SIDE as u8,bottom:SIDE as u8},depth:None,
        raster:RasterState{cull:Cull::None,front:FrontFace::Clockwise},
    };
    fn valid(self)->bool{
        let v=self.viewport;let s=self.scissor;
        v.width!=0&&v.height!=0&&usize::from(v.x)+usize::from(v.width)<=SIDE&&usize::from(v.y)+usize::from(v.height)<=SIDE
            &&v.min_depth.is_finite()&&v.max_depth.is_finite()&&v.min_depth>=0.0&&v.max_depth<=1.0&&v.min_depth<=v.max_depth
            &&s.left<=s.right&&s.top<=s.bottom&&usize::from(s.right)<=SIDE&&usize::from(s.bottom)<=SIDE
    }
}
impl Device{
    /// Legacy depth-disabled convenience entry point.
    pub fn submit_dxil_triangle(&mut self,fence:u64,target:Handle,pipeline:&Pipeline,positions:[[f32;4];3])->Result<()>{
        self.submit_dxil_with_state(fence,target,pipeline,positions,DrawState::DEFAULT)
    }
    /// Legacy LESS/write-enabled convenience entry point.
    pub fn submit_dxil_depth_triangle(&mut self,fence:u64,target:Handle,pipeline:&Pipeline,positions:[[f32;4];3])->Result<()>{
        self.submit_dxil_with_state(fence,target,pipeline,positions,DrawState{depth:Some(DepthState{compare:Compare::Less,write:true}),..DrawState::DEFAULT})
    }
    /// Atomic draw using validated viewport, half-open scissor and optional D16 state.
    pub fn submit_dxil_with_state(&mut self,fence:u64,target:Handle,pipeline:&Pipeline,positions:[[f32;4];3],state:DrawState)->Result<()>{
        if fence<=self.completed{return Err(Error::Fence);}
        let i=self.index(target)?;
        if self.front()==Some(target)||self.resources[i].state!=Some(State::RenderTarget){return Err(Error::State);}
        if !state.valid(){return Err(Error::Invalid);}
        let mut color=self.resources[i].pixels;
        let mut depth=self.resources[i].depth;
        raster(&mut color,&mut depth,pipeline,positions,state,false,None,None,None)?;
        self.resources[i].pixels=color;
        self.resources[i].depth=depth;
        self.completed=fence;Ok(())
    }
}
// Screen-space positive winding uses the top-left ownership rule: shared
// edges belong to exactly one adjacent triangle. Coordinates are doubled
// so pixel centers and edges remain exact integers.
fn top_left(a:Vertex,b:Vertex)->bool{
    b.y<a.y||b.y==a.y&&b.x>a.x
}
fn sample(vertices:[Vertex;3],x:usize,y:usize)->Option<[i32;3]>{
    let (px,py)=(2*x as i32+1,2*y as i32+1);
    let edges=[(vertices[1],vertices[2]),(vertices[2],vertices[0]),(vertices[0],vertices[1])];
    let mut weights=[0;3];
    for (i,(a,b)) in edges.into_iter().enumerate(){
        let e=edge(a,b,px,py);
        if e<0||e==0&&!top_left(a,b){return None;}
        weights[i]=e;
    }
    Some(weights)
}
fn raster(scratch:&mut[u32;PIXELS],depth:&mut[u16;PIXELS],pipeline:&Pipeline,positions:[[f32;4];3],state:DrawState,rgba_target:bool,cbv:Option<[f32;4]>,texture:Option<TextureView<'_>>,mips:Option<shader_module_values::TextureMipChain<'_>>)->Result<()>{
    if pipeline.needs_dynamic_sampler()||pipeline.needs_mips()!=mips.is_some()||texture.is_some()&&mips.is_some()||pipeline.needs_texture()!=(texture.is_some()||mips.is_some())||pipeline.needs_cbv()!=cbv.is_some()||cbv.is_some_and(|v|v.iter().any(|x|!x.is_finite())){return Err(Error::Invalid);}
    let v=state.viewport;let sc=state.scissor;
    let mut vertices=[Vertex{x:0,y:0};3];
    let mut depths=[0.0f32;3];
    for (i,input) in positions.into_iter().enumerate(){
        let [x,y,z,w]=pipeline.vertex.run(input).map_err(|_|Error::Invalid)?;
        if w!=1.0||!(-1.0..=1.0).contains(&x)||!(-1.0..=1.0).contains(&y)||!(0.0..=1.0).contains(&z){return Err(Error::Invalid);}
        depths[i]=z;
        let sx=f32::from(v.x)+(x+1.0)*0.5*f32::from(v.width);
        let sy=f32::from(v.y)+(1.0-y)*0.5*f32::from(v.height);
        if sx!=f32::from(sx as u8)||sy!=f32::from(sy as u8){return Err(Error::Invalid);}
        vertices[i]=Vertex{x:sx as u8,y:sy as u8};
    }
    let mut a=area(vertices);
    if a==0{return Err(Error::Invalid);}
    if state.raster.rejects(a){return Ok(());}
    if a<0{vertices.swap(1,2);depths.swap(1,2);a=-a;}
    for y in usize::from(sc.top)..usize::from(sc.bottom){for x in usize::from(sc.left)..usize::from(sc.right){
        if let Some(weights)=sample(vertices,x,y){
            // SV_Position.z is affine in screen space for this w=1 subset.
            let z=(weights[0] as f32*depths[0]+weights[1] as f32*depths[1]+weights[2] as f32*depths[2])/a as f32;
            let z=v.min_depth+(v.max_depth-v.min_depth)*z.clamp(0.0,1.0);
            let index=y*SIDE+x;
            let encoded=(z.clamp(0.0,1.0)*65535.0+0.5)as u16;
            if state.depth.is_some_and(|d|!d.compare.accepts(encoded,depth[index])){continue;}
            let input=[x as f32+0.5,y as f32+0.5,z,1.0];
            let rgba=if let Some(t)=mips{let sampler=pipeline.addressed.ok_or(Error::Invalid)?;pipeline.pixel.run_with_mip_sampler_range(input,t,sampler,pipeline.min_lod,pipeline.max_lod)}else if let Some(t)=texture{if let Some(sampler)=pipeline.addressed{pipeline.pixel.run_with_addressed_sampler(input,t,sampler)}else if let Some(filter)=pipeline.sampler_filter(){pipeline.pixel.run_with_sampler(input,t,filter)}else{pipeline.pixel.run_with_texture(input,t)}}else{pipeline.pixel.run_with_cbv(input,cbv)}.map_err(|_|Error::Invalid)?
                .map(|v|(v.clamp(0.0,1.0)*255.0+0.5)as u8);
            scratch[index]=u32::from_le_bytes([rgba[0],rgba[1],rgba[2],if rgba_target{rgba[3]}else{0}]);
            if state.depth.is_some_and(|d|d.write){depth[index]=encoded;}
        }
    }}
    Ok(())
}
/// Atomic RGBA8 bridge for an already validated, supervisor-owned texture.
pub(crate) fn raster_rgba(pixels:&mut[u32;PIXELS],pipeline:&Pipeline,positions:[[f32;4];3])->Result<()>{
    raster_rgba_with_state(pixels,pipeline,positions,DrawState::DEFAULT)
}
/// Transactional RGBA bridge with captured viewport and scissor; depth is
/// intentionally unavailable until a real DSV is bound to this path.
pub(crate) fn raster_rgba_with_state(pixels:&mut[u32;PIXELS],pipeline:&Pipeline,positions:[[f32;4];3],state:DrawState)->Result<()>{
    raster_rgba_with_cbv(pixels,pipeline,positions,state,None)
}
pub(crate) fn raster_rgba_with_cbv(pixels:&mut[u32;PIXELS],pipeline:&Pipeline,positions:[[f32;4];3],state:DrawState,cbv:Option<[f32;4]>)->Result<()>{
    raster_rgba_resources(pixels,pipeline,positions,state,cbv,None)
}
pub(crate) fn raster_rgba_resources(pixels:&mut[u32;PIXELS],pipeline:&Pipeline,positions:[[f32;4];3],state:DrawState,cbv:Option<[f32;4]>,texture:Option<TextureView<'_>>)->Result<()>{
    if !state.valid()||state.depth.is_some(){return Err(Error::Invalid);}
    let mut color=*pixels;
    let mut unused_depth=[u16::MAX;PIXELS];
    raster(&mut color,&mut unused_depth,pipeline,positions,state,true,cbv,texture,None)?;
    *pixels=color;Ok(())
}
pub(crate) fn raster_rgba_mipped(pixels:&mut[u32;PIXELS],pipeline:&Pipeline,positions:[[f32;4];3],state:DrawState,chain:shader_module_values::TextureMipChain<'_>)->Result<()>{
    if !state.valid()||state.depth.is_some(){return Err(Error::Invalid);}
    let mut color=*pixels;let mut unused_depth=[u16::MAX;PIXELS];
    raster(&mut color,&mut unused_depth,pipeline,positions,state,true,None,None,Some(chain))?;
    *pixels=color;Ok(())
}
fn coverage_qualification()->bool{
    let a=Vertex{x:0,y:0};let b=Vertex{x:16,y:0};
    let c=Vertex{x:0,y:16};let d=Vertex{x:16,y:16};
    for y in 0..SIDE{for x in 0..SIDE{
        let left=sample([a,b,c],x,y).is_some();
        let right=sample([b,d,c],x,y).is_some();
        if left&&right|| (left||right)!=(x<16&&y<16)||left!=(x+y<15){return false;}
    }}
    true
}
/// Original identity VS / xy-swizzle PS fixture oracle. Checks every pixel
/// and verifies invalid geometry cannot update the target or fence.
pub fn qualification(vs:&[u8],ps:&[u8],overflow:&[u8])->Result<()>{
    if !coverage_qualification(){return Err(Error::Invalid);}
    let p=Pipeline::compile(vs,ps)?;
    let fail=Pipeline::compile(vs,overflow)?;
    if fail.pixel.run([0.5,0.5,0.25,1.0]).is_err()||fail.pixel.run([1.5,0.5,0.25,1.0]).is_ok(){return Err(Error::Invalid);}
    if Pipeline::compile(ps,vs).is_ok(){return Err(Error::Invalid);}
    let mut d=Device::new(23)?;let target=d.allocate(State::RenderTarget)?;
    let positions=[[-1.0,1.0,0.25,1.0],[0.0,1.0,0.25,1.0],[-1.0,0.0,0.25,1.0]];
    let clear=0x201008;
    d.submit(1,&[Command::Clear{target,color:clear}])?;
    let before=d.resources[d.index(target)?].pixels;
    let mut invalid=positions;invalid[1][3]=2.0;
    if d.submit_dxil_triangle(2,target,&p,invalid)!=Err(Error::Invalid)||d.completed()!=1||d.resources[d.index(target)?].pixels!=before{return Err(Error::Invalid);}
    if d.submit_dxil_triangle(2,target,&fail,positions)!=Err(Error::Invalid)||d.completed()!=1||d.resources[d.index(target)?].pixels!=before{return Err(Error::Invalid);}
    d.submit_dxil_triangle(2,target,&p,positions)?;
    if d.submit_dxil_triangle(2,target,&p,positions)!=Err(Error::Fence){return Err(Error::Invalid);}
    d.submit(3,&[Command::Barrier{resource:target,from:State::RenderTarget,to:State::Present}])?;
    let image=d.present(target)?;
    for y in 0..SIDE{for x in 0..SIDE{
        let expected=if x+y<15{
            u32::from_le_bytes([if y==0{128}else{255},if x==0{128}else{255},64,0])
        }else{clear};
        if image[y*SIDE+x]!=expected{return Err(Error::Invalid);}
    }}
    if d.completed()!=3||d.submit_dxil_triangle(4,target,&p,positions)!=Err(Error::State){return Err(Error::Invalid);}
    d.release(target)?;
    let next=d.allocate(State::RenderTarget)?;
    if next==target||d.submit_dxil_triangle(4,target,&p,positions)!=Err(Error::Handle){return Err(Error::Invalid);}
    d.submit(4,&[Command::Clear{target:next,color:clear}])?;
    let varying=[[-1.0,1.0,0.0,1.0],[0.0,1.0,1.0,1.0],[-1.0,0.0,0.0,1.0]];
    d.submit_dxil_triangle(5,next,&p,varying)?;
    let forward=d.resources[d.index(next)?].pixels;
    for y in 0..SIDE{for x in 0..SIDE{
        let expected=if x+y<15{
            // z=(x+0.5)/16; independent integer round-to-nearest oracle.
            let blue=((2*x+1)*255+16)/32;
            u32::from_le_bytes([if y==0{128}else{255},if x==0{128}else{255},blue as u8,0])
        }else{clear};
        if forward[y*SIDE+x]!=expected{return Err(Error::Invalid);}
    }}
    d.submit(6,&[Command::Clear{target:next,color:clear}])?;
    d.submit_dxil_triangle(7,next,&p,[varying[0],varying[2],varying[1]])?;
    if d.resources[d.index(next)?].pixels!=forward||d.completed()!=7{return Err(Error::Invalid);}
    d.release(next)?;
    qualify_depth(&p,&fail)?;
    qualify_state(&p,&fail)?;
    qualify_culling(&p,&fail)?;
    qualify_objects(vs,ps,overflow)

}

// Independent RGB and D16 oracles: near fragments replace far fragments,
// farther and equal-depth fragments do not write, and late shader failure
// rolls back both buffers and the completion fence.
fn qualify_depth(p:&Pipeline,fail:&Pipeline)->Result<()>{
    let mut d=Device::new(24)?;
    let t=d.allocate(State::RenderTarget)?;
    let i=d.index(t)?;
    let clear=0x201008;
    let triangle=|z:f32|[[-1.0,1.0,z,1.0],[0.0,1.0,z,1.0],[-1.0,0.0,z,1.0]];
    d.submit(1,&[Command::Clear{target:t,color:clear},Command::ClearDepth{target:t,value:u16::MAX}])?;
    d.submit_dxil_depth_triangle(2,t,p,triangle(0.75))?;
    let far_color=d.resources[i].pixels;
    let far_depth=d.resources[i].depth;
    for y in 0..SIDE{for x in 0..SIDE{
        let k=y*SIDE+x;
        let expected=if x+y<15{
            u32::from_le_bytes([if y==0{128}else{255},if x==0{128}else{255},191,0])
        }else{clear};
        if far_color[k]!=expected||far_depth[k]!=if x+y<15{49151}else{u16::MAX}{return Err(Error::Invalid);}
    }}
    if d.submit_dxil_depth_triangle(3,t,fail,triangle(0.25))!=Err(Error::Invalid)
        ||d.completed()!=2||d.resources[i].pixels!=far_color||d.resources[i].depth!=far_depth{
        return Err(Error::Invalid);
    }
    d.submit_dxil_depth_triangle(3,t,p,triangle(0.25))?;
    let near_color=d.resources[i].pixels;
    let near_depth=d.resources[i].depth;
    for y in 0..SIDE{for x in 0..SIDE{
        let k=y*SIDE+x;
        let expected=if x+y<15{
            u32::from_le_bytes([if y==0{128}else{255},if x==0{128}else{255},64,0])
        }else{clear};
        if near_color[k]!=expected||near_depth[k]!=if x+y<15{16384}else{u16::MAX}{return Err(Error::Invalid);}
    }}
    // Every covered fragment fails LESS, so even the overflow shader
    // must not execute. This also exercises the equal-depth rule.
    d.submit_dxil_depth_triangle(4,t,fail,triangle(0.75))?;
    d.submit_dxil_depth_triangle(5,t,fail,triangle(0.25))?;
    if d.completed()!=5||d.resources[i].pixels!=near_color||d.resources[i].depth!=near_depth{return Err(Error::Invalid);}
    d.submit(6,&[Command::Barrier{resource:t,from:State::RenderTarget,to:State::Present}])?;
    if d.submit_dxil_depth_triangle(7,t,p,triangle(0.0))!=Err(Error::State)||d.completed()!=6{return Err(Error::Invalid);}
    d.release(t)?;
    let recycled=d.allocate(State::RenderTarget)?;
    if recycled==t||d.resources[d.index(recycled)?].depth.iter().any(|&z|z!=u16::MAX){return Err(Error::Invalid);}
    d.release(recycled)?;Ok(())
}

fn qualify_state(p:&Pipeline,fail:&Pipeline)->Result<()>{
    let mut d=Device::new(25)?;let t=d.allocate(State::RenderTarget)?;let i=d.index(t)?;
    let clear=0x201008;
    let triangle=[[-1.0,1.0,0.5,1.0],[1.0,1.0,0.5,1.0],[-1.0,-1.0,0.5,1.0]];
    let viewport=Viewport{x:4,y:6,width:16,height:16,min_depth:0.25,max_depth:0.75};
    let scissor=Scissor{left:8,top:8,right:16,bottom:14};
    let base=DrawState{viewport,scissor,depth:Some(DepthState{compare:Compare::Always,write:false}),..DrawState::DEFAULT};
    d.submit(1,&[Command::Clear{target:t,color:clear},Command::ClearDepth{target:t,value:32768}])?;
    let initial=d.resources[i].pixels;
    let invalid=[DrawState{viewport:Viewport{width:0,..viewport},..base},
        DrawState{viewport:Viewport{x:31,..viewport},..base},
        DrawState{viewport:Viewport{min_depth:f32::NAN,..viewport},..base},
        DrawState{viewport:Viewport{min_depth:0.9,..viewport},..base},
        DrawState{scissor:Scissor{left:20,..scissor},..base}];
    for state in invalid{
        if d.submit_dxil_with_state(2,t,p,triangle,state)!=Err(Error::Invalid)||d.completed()!=1||d.resources[i].pixels!=initial{return Err(Error::Invalid);}
    }
    // Table-driven comparison truth set for incoming less/equal/greater.
    for (compare,expected) in [(Compare::Never,[false,false,false]),(Compare::Less,[true,false,false]),
        (Compare::Equal,[false,true,false]),(Compare::LessEqual,[true,true,false]),(Compare::Greater,[false,false,true]),
        (Compare::NotEqual,[true,false,true]),(Compare::GreaterEqual,[false,true,true]),(Compare::Always,[true,true,true])]{
        if [1,2,3].map(|z|compare.accepts(z,2))!=expected{return Err(Error::Invalid);}
    }
    d.submit_dxil_with_state(2,t,p,triangle,base)?;
    let color=d.resources[i].pixels;
    for y in 0..SIDE{for x in 0..SIDE{
        let expected=if (8..16).contains(&x)&&(8..14).contains(&y)&&x+y<25{0x80ffff}else{clear};
        if color[y*SIDE+x]!=expected||d.resources[i].depth[y*SIDE+x]!=32768{return Err(Error::Invalid);}
    }}
    let never=DrawState{depth:Some(DepthState{compare:Compare::Never,write:true}),..base};
    d.submit_dxil_with_state(3,t,fail,triangle,never)?;
    if d.resources[i].pixels!=color||d.resources[i].depth.iter().any(|&z|z!=32768){return Err(Error::Invalid);}
    let empty=DrawState{scissor:Scissor{right:8,..scissor},..base};
    d.submit_dxil_with_state(4,t,fail,triangle,empty)?;
    if d.resources[i].pixels!=color||d.completed()!=4{return Err(Error::Invalid);}
    let write=DrawState{depth:Some(DepthState{compare:Compare::Always,write:true}),..base};
    let shifted=DrawState{viewport:Viewport{min_depth:0.0,max_depth:0.5,..viewport},..write};
    d.submit_dxil_with_state(5,t,p,triangle,shifted)?;
    for y in 0..SIDE{for x in 0..SIDE{
        let covered=(8..16).contains(&x)&&(8..14).contains(&y)&&x+y<25;
        if d.resources[i].depth[y*SIDE+x]!=if covered{16384}else{32768}{return Err(Error::Invalid);}
        if d.resources[i].pixels[y*SIDE+x]!=if covered{0x40ffff}else{clear}{return Err(Error::Invalid);}
    }}
    d.release(t)?;Ok(())
}

fn qualify_culling(p:&Pipeline,fail:&Pipeline)->Result<()>{
    let mut d=Device::new(26)?;let t=d.allocate(State::RenderTarget)?;let i=d.index(t)?;
    let tri=[[-1.0,1.0,0.25,1.0],[0.0,1.0,0.25,1.0],[-1.0,0.0,0.25,1.0]];
    let clear=0x201008;
    let mut fence=0u64;
    for front in [FrontFace::Clockwise,FrontFace::CounterClockwise]{
        for cull in [Cull::None,Cull::Front,Cull::Back]{
            for reversed in [false,true]{
                fence+=1;d.submit(fence,&[Command::Clear{target:t,color:clear},Command::ClearDepth{target:t,value:u16::MAX}])?;
                let vertices=if reversed{[tri[0],tri[2],tri[1]]}else{tri};
                let is_front=(front==FrontFace::Clockwise)!=reversed;
                let hidden=match cull{Cull::None=>false,Cull::Front=>is_front,Cull::Back=>!is_front};
                let state=DrawState{raster:RasterState{front,cull},depth:Some(DepthState{compare:Compare::Less,write:true}),..DrawState::DEFAULT};
                fence+=1;d.submit_dxil_with_state(fence,t,if hidden{fail}else{p},vertices,state)?;
                for y in 0..SIDE{for x in 0..SIDE{
                    let covered=!hidden&&x+y<15;let k=y*SIDE+x;
                    let rgb=if covered{u32::from_le_bytes([if y==0{128}else{255},if x==0{128}else{255},64,0])}else{clear};
                    if d.resources[i].pixels[k]!=rgb||d.resources[i].depth[k]!=if covered{16384}else{u16::MAX}{return Err(Error::Invalid);}
                }}
                if d.completed()!=fence{return Err(Error::Invalid);}
            }
        }
    }
    d.release(t)?;Ok(())
}

// Separate typed handle namespace; owner IDs follow the existing Device contract.
const PIPELINE_SLOTS:usize=4;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct PipelineHandle(u64);
#[derive(Clone,Copy)]
struct PipelineSlot{generation:u32,program:Option<Pipeline>,state:DrawState}
pub(super) struct PipelineSlots{slots:[PipelineSlot;PIPELINE_SLOTS]}
impl PipelineSlots{
    pub(super) fn new()->Self{Self{slots:[PipelineSlot{generation:0,program:None,state:DrawState::DEFAULT};PIPELINE_SLOTS]}}
    pub(super) fn clear(&mut self){for s in &mut self.slots{s.program=None;s.state=DrawState::DEFAULT;}}
    pub(super) fn empty(&self)->bool{self.slots.iter().all(|s|s.program.is_none())}
    fn token(&self,owner:u32,i:usize)->PipelineHandle{
        PipelineHandle((u64::from(owner)<<32)|(u64::from(self.slots[i].generation)<<8)|(i as u64+1))
    }
    fn index(&self,owner:u32,h:PipelineHandle)->Result<usize>{
        let i=((h.0&255)as usize).checked_sub(1).ok_or(Error::Handle)?;
        if i>=PIPELINE_SLOTS||self.slots[i].program.is_none()||self.token(owner,i)!=h{return Err(Error::Handle);}
        Ok(i)
    }
}
impl Device{
    /// Owns compiled immutable shader programs and static reference draw state.
    /// No public COM interface or user pointer access is exposed.
    pub fn create_dxil_pipeline(&mut self,vs:&[u8],ps:&[u8],state:DrawState)->Result<PipelineHandle>{
        if !state.valid(){return Err(Error::Invalid);}
        let i=self.dxil_pipelines.slots.iter().position(|s|s.program.is_none()&&s.generation<0xffffff).ok_or(Error::Capacity)?;
        let program=Pipeline::compile(vs,ps)?;
        let s=&mut self.dxil_pipelines.slots[i];
        s.generation+=1;s.program=Some(program);s.state=state;
        Ok(self.dxil_pipelines.token(self.owner,i))
    }
    pub fn release_dxil_pipeline(&mut self,h:PipelineHandle)->Result<()>{
        let i=self.dxil_pipelines.index(self.owner,h)?;
        self.dxil_pipelines.slots[i].program=None;
        self.dxil_pipelines.slots[i].state=DrawState::DEFAULT;
        Ok(())
    }
    pub fn draw_dxil_pipeline(&mut self,fence:u64,target:Handle,h:PipelineHandle,positions:[[f32;4];3])->Result<()>{
        let i=self.dxil_pipelines.index(self.owner,h)?;
        let slot=self.dxil_pipelines.slots[i];
        let p=slot.program.ok_or(Error::Handle)?;
        self.submit_dxil_with_state(fence,target,&p,positions,slot.state)
    }
}
fn qualify_objects(vs:&[u8],ps:&[u8],overflow:&[u8])->Result<()>{
    let mut d=Device::new(27)?;let mut other=Device::new(28)?;
    let t=d.allocate(State::RenderTarget)?;let remote=other.allocate(State::RenderTarget)?;
    let state=DrawState::DEFAULT;
    let positions=[[-1.0,1.0,0.25,1.0],[0.0,1.0,0.25,1.0],[-1.0,0.0,0.25,1.0]];
    if d.create_dxil_pipeline(ps,vs,state)!=Err(Error::Invalid)||!d.dxil_pipelines.empty(){return Err(Error::Invalid);}
    let h=d.create_dxil_pipeline(vs,ps,state)?;
    let bad=d.create_dxil_pipeline(vs,overflow,state)?;
    let a=d.create_dxil_pipeline(vs,ps,state)?;
    let b=d.create_dxil_pipeline(vs,ps,state)?;
    if d.create_dxil_pipeline(vs,ps,state)!=Err(Error::Capacity){return Err(Error::Invalid);}
    let remote_p=other.create_dxil_pipeline(vs,ps,state)?;
    let i=d.index(t)?;let before=d.resources[i].pixels;
    if d.draw_dxil_pipeline(1,t,remote_p,positions)!=Err(Error::Handle)||
        other.draw_dxil_pipeline(1,remote,h,positions)!=Err(Error::Handle)||
        d.draw_dxil_pipeline(1,t,bad,positions)!=Err(Error::Invalid)||
        d.completed()!=0||d.resources[i].pixels!=before{return Err(Error::Invalid);}
    d.draw_dxil_pipeline(1,t,h,positions)?;
    d.release_dxil_pipeline(h)?;
    let fresh=d.create_dxil_pipeline(vs,ps,state)?;
    if fresh==h||d.draw_dxil_pipeline(2,t,h,positions)!=Err(Error::Handle)||
        d.release_dxil_pipeline(h)!=Err(Error::Handle)||d.completed()!=1{return Err(Error::Invalid);}
    for h in [fresh,bad,a,b]{d.release_dxil_pipeline(h)?;}
    d.release(t)?;
    if !d.empty(){return Err(Error::Invalid);}
    let previous=other.create_dxil_pipeline(vs,ps,state)?;
    other.clear();
    if !other.empty()||other.release_dxil_pipeline(previous)!=Err(Error::Handle){return Err(Error::Invalid);}
    let next=other.create_dxil_pipeline(vs,ps,state)?;
    if next==previous||next==remote_p{return Err(Error::Invalid);}
    other.release_dxil_pipeline(next)?;Ok(())
}
