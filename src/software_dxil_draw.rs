//! Restricted standard DXIL CPU draw path; not a public D3D12 pipeline.
use super::{Device,Handle,State,Vertex,Error,Result,SIDE,PIXELS,area,edge,Command};
use crate::{shader_container::Container,shader_signature::StageSignatures,shader_metadata,shader_module_values::{self,IoProgram}};

pub struct Pipeline{vertex:IoProgram,pixel:IoProgram}
impl Pipeline{
    pub fn compile(vs:&[u8],ps:&[u8])->Result<Self>{
        let vc=Container::parse(vs).map_err(|_|Error::Invalid)?;
        let pc=Container::parse(ps).map_err(|_|Error::Invalid)?;
        let v=StageSignatures::inspect(&vc).map_err(|_|Error::Invalid)?;
        let p=StageSignatures::inspect(&pc).map_err(|_|Error::Invalid)?;
        StageSignatures::link_simple(&v,&p).map_err(|_|Error::Invalid)?;
        let [input]=p.input.elements()else{return Err(Error::Invalid);};
        if input.system!=1||!input.name.eq_ignore_ascii_case("SV_Position"){return Err(Error::Invalid);}
        let compile=|c:&Container<'_>,s:&StageSignatures<'_>|{
            let program=c.program().map_err(|_|Error::Invalid)?;
            let m=shader_metadata::inspect(program.payload,program.stage).map_err(|_|Error::Invalid)?;
            shader_module_values::compile_stage_io(program.payload,&m,program.major,program.minor,s).map_err(|_|Error::Invalid)
        };
        Ok(Self{vertex:compile(&vc,&v)?,pixel:compile(&pc,&p)?})
    }
}
impl Device{
    /// Atomic reference draw: no clipping or varying interpolation. Only
    /// grid-aligned clip vertices with w=1 are admitted; depth is interpolated.
    pub fn submit_dxil_triangle(&mut self,fence:u64,target:Handle,pipeline:&Pipeline,positions:[[f32;4];3])->Result<()>{
        if fence<=self.completed{return Err(Error::Fence);}
        let i=self.index(target)?;
        if self.front()==Some(target)||self.resources[i].state!=Some(State::RenderTarget){return Err(Error::State);}
        let mut scratch=self.resources[i].pixels;
        raster(&mut scratch,None,pipeline,positions)?;
        self.resources[i].pixels=scratch;self.completed=fence;Ok(())
    }
    /// Opt-in strict LESS depth test with writes to the existing D16
    /// reference buffer. Both color and depth are transactional.
    pub fn submit_dxil_depth_triangle(&mut self,fence:u64,target:Handle,pipeline:&Pipeline,positions:[[f32;4];3])->Result<()>{
        if fence<=self.completed{return Err(Error::Fence);}
        let i=self.index(target)?;
        if self.front()==Some(target)||self.resources[i].state!=Some(State::RenderTarget){return Err(Error::State);}
        let mut color=self.resources[i].pixels;
        let mut depth=self.resources[i].depth;
        raster(&mut color,Some(&mut depth),pipeline,positions)?;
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
fn raster(scratch:&mut[u32;PIXELS],mut depth:Option<&mut[u16;PIXELS]>,pipeline:&Pipeline,positions:[[f32;4];3])->Result<()>{
    let mut vertices=[Vertex{x:0,y:0};3];
    let mut depths=[0.0f32;3];
    for (i,input) in positions.into_iter().enumerate(){
        let [x,y,z,w]=pipeline.vertex.run(input).map_err(|_|Error::Invalid)?;
        if w!=1.0||!(-1.0..=1.0).contains(&x)||!(-1.0..=1.0).contains(&y)||!(0.0..=1.0).contains(&z){return Err(Error::Invalid);}
        depths[i]=z;
        let sx=(x+1.0)*16.0;let sy=(1.0-y)*16.0;
        if sx!=f32::from(sx as u8)||sy!=f32::from(sy as u8){return Err(Error::Invalid);}
        vertices[i]=Vertex{x:sx as u8,y:sy as u8};
    }
    let mut a=area(vertices);
    if a==0{return Err(Error::Invalid);}
    if a<0{vertices.swap(1,2);depths.swap(1,2);a=-a;}
    for y in 0..SIDE{for x in 0..SIDE{
        if let Some(weights)=sample(vertices,x,y){
            // SV_Position.z is affine in screen space for this w=1 subset.
            let z=(weights[0] as f32*depths[0]+weights[1] as f32*depths[1]+weights[2] as f32*depths[2])/a as f32;
            let index=y*SIDE+x;
            let encoded=(z.clamp(0.0,1.0)*65535.0+0.5)as u16;
            if depth.as_ref().is_some_and(|d|encoded>=d[index]){continue;}
            let rgba=pipeline.pixel.run([x as f32+0.5,y as f32+0.5,z,1.0]).map_err(|_|Error::Invalid)?
                .map(|v|(v.clamp(0.0,1.0)*255.0+0.5)as u8);
            scratch[index]=u32::from_le_bytes([rgba[0],rgba[1],rgba[2],0]);
            if let Some(d)=depth.as_deref_mut(){d[index]=encoded;}
        }
    }}
    Ok(())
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
    qualify_depth(&p,&fail)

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
