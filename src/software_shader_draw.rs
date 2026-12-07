//! Private programmable triangle path in the bounded software reference device.
use super::{Device,Handle,State,Vertex,Error,Result,SIDE,PIXELS,area,edge};
use crate::shader_stage::{Stage,StageProgram};
impl Device{
    /// One isolated draw transaction. The private ABI uses exact grid-aligned
    /// clip-space vertices (w=1, z in [0,1]) and normalized pixel coordinates.
    /// No clipping, interpolation, depth, blending, or public D3D12 semantics.
    pub fn submit_programmed_triangle(&mut self,fence:u64,target:Handle,
        vertex:&StageProgram,pixel:&StageProgram,positions:[[f32;4];3],
        vertex_uniform:[f32;4],pixel_uniform:[f32;4])->Result<()>{
        if fence<=self.completed{return Err(Error::Fence);}
        let i=self.index(target)?;
        if self.front()==Some(target)||self.resources[i].state!=Some(State::RenderTarget){return Err(Error::State);}
        let mut scratch=self.resources[i].pixels;
        raster_programmed(&mut scratch,vertex,pixel,positions,vertex_uniform,pixel_uniform,false)?;
        self.resources[i].pixels=scratch;self.completed=fence;Ok(())
    }
}
/// Internal shared raster operation; callers own scratch and commit policy.
pub(crate) fn raster_programmed(scratch:&mut[u32;PIXELS],vertex:&StageProgram,pixel:&StageProgram,
    positions:[[f32;4];3],vertex_uniform:[f32;4],pixel_uniform:[f32;4],rgba:bool)->Result<()>{
        // A draw is bounded by 3 vertex invocations and 1024 pixel invocations;
        // only single-block, <=128-instruction stage programs are accepted.
        if vertex.stage()!=Stage::Vertex||pixel.stage()!=Stage::Pixel||
            vertex.inputs()!=2||pixel.inputs()!=2||!vertex.straight_line()||!pixel.straight_line(){return Err(Error::Invalid);}
        if pixel_uniform.iter().any(|v|!v.is_finite()){return Err(Error::Invalid);}
        let mut vertices=[Vertex{x:0,y:0};3];
        for (out,input) in vertices.iter_mut().zip(positions){
            let [x,y,z,w]=vertex.vertex_position(&[input,vertex_uniform]).map_err(|_|Error::Invalid)?;
            if w!=1.0||!(-1.0..=1.0).contains(&x)||!(-1.0..=1.0).contains(&y)||!(0.0..=1.0).contains(&z){return Err(Error::Invalid);}
            let sx=(x+1.0)*16.0;let sy=(1.0-y)*16.0;
            if sx!=f32::from(sx as u8)||sy!=f32::from(sy as u8){return Err(Error::Invalid);}
            *out=Vertex{x:sx as u8,y:sy as u8};
        }
        let a=area(vertices);if a==0{return Err(Error::Invalid);}
        for y in 0..SIDE{for x in 0..SIDE{
            let (px,py)=(2*x as i32+1,2*y as i32+1);
            if [(vertices[0],vertices[1]),(vertices[1],vertices[2]),(vertices[2],vertices[0])].iter().all(|&(a0,b)|{
                let e=edge(a0,b,px,py);if a>0{e>=0}else{e<=0}
            }){
                let [r,g,b,alpha]=pixel.pixel_rgba8(&[[x as f32/32.0,y as f32/32.0,0.0,0.0],pixel_uniform]).map_err(|_|Error::Invalid)?;
                scratch[y*SIDE+x]=u32::from(r)|(u32::from(g)<<8)|(u32::from(b)<<16)|if rgba{u32::from(alpha)<<24}else{0};
            }
        }}
        Ok(())
}
// Original float4 multiply followed by add-to-self fixture. A large uniform
// causes a nonfinite result only in later covered pixels.
pub(crate) const OVERFLOW:&[u8]=&[66,67,192,222,33,12,0,0,15,0,0,0,11,130,32,17,3,0,0,0,4,0,0,0,11,130,97,3,48,70,32,128,85,4,16,4,1,0,0,0,67,6,1,0,194,48,0,0,4,0,0,0,11,130,96,194,32,4,194,132,33,8,128,41,65,0,0,0,0,0,0,0];
pub fn qualification()->Result<[u32;PIXELS]>{
    use super::Command;
    let vertex=StageProgram::compile(crate::shader_stage::FIXTURE,Stage::Vertex).map_err(|_|Error::Invalid)?;
    let pixel=StageProgram::compile(crate::shader_stage::FIXTURE,Stage::Pixel).map_err(|_|Error::Invalid)?;
    let fail=StageProgram::compile(OVERFLOW,Stage::Pixel).map_err(|_|Error::Invalid)?;
    let mut d=Device::new(17)?;let target=d.allocate(State::RenderTarget)?;
    let p=[[-0.875,0.875,0.0,1.0],[0.375,0.875,0.0,1.0],[-0.875,-0.375,0.0,1.0]];
    let shift=[0.125,-0.125,0.0,0.0];let uniform=[0.25,0.125,0.5,1.0];
    d.submit(1,&[Command::Clear{target,color:0x201008}])?;
    let before=d.resources[d.index(target)?].pixels;
    if d.submit_programmed_triangle(2,target,&vertex,&fail,p,shift,[f32::MAX,0.0,0.0,0.0])!=Err(Error::Invalid)||
        d.completed()!=1||d.resources[d.index(target)?].pixels!=before{return Err(Error::Invalid);}
    if d.submit_programmed_triangle(2,target,&pixel,&vertex,p,shift,uniform)!=Err(Error::Invalid)||
        d.submit_programmed_triangle(2,target,&vertex,&pixel,p,[0.0;4],uniform).is_err(){return Err(Error::Invalid);}
    // Clear and draw using the translated positions to verify every pixel.
    d.submit(3,&[Command::Clear{target,color:0x201008}])?;
    d.submit_programmed_triangle(4,target,&vertex,&pixel,p,shift,uniform)?;
    d.submit(5,&[Command::Barrier{resource:target,from:State::RenderTarget,to:State::Present}])?;
    let image=*d.present(target)?;
    for y in 0..SIDE{for x in 0..SIDE{
        let expected=if x>=4&&y>=4&&x+y<=27{
            let r=((x+8)*255+16)/32;let g=((y+4)*255+16)/32;
            r.min(255)as u32|((g.min(255)as u32)<<8)|(128<<16)
        }else{0x201008};
        if image[y*SIDE+x]!=expected{return Err(Error::Invalid);}
    }}
    if d.completed()!=5||d.submit_programmed_triangle(6,target,&vertex,&pixel,p,shift,uniform)!=Err(Error::State){return Err(Error::Invalid);}
    d.release(target)?;Ok(image)
}
#[cfg(test)]
mod tests{
    #[test]fn compiled_programs_render_and_failed_draw_is_atomic(){assert!(super::qualification().is_ok());}
}
