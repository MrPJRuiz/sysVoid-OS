//! Supervisor-only pipeline lifetime and recorded programmable draw transactions.
use super::{Objects,Resource,RENDER_TARGET,MAX_GENERATION};
use crate::shader_stage::{Stage,StageProgram};
const LIMIT:usize=4;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Error{State,Pipeline,Target,Capacity,Shader}
#[derive(Clone,Copy)]
enum Work{Empty,Clear(u32),Draw{pipeline:u64,positions:[[f32;4];3],vertex_uniform:[f32;4],pixel_uniform:[f32;4]}}
struct Pipeline{vertex:StageProgram,pixel:StageProgram}
#[derive(Clone,Copy,PartialEq,Eq)]
enum Phase{Idle,Recording,Closed,Submitted}
/// Exclusive supervisor borrow prevents concurrent guest mutation. The
/// pipeline generation is scoped to this session; no token is guest-visible.
struct Session<'a>{
    objects:&'a mut Objects,pipeline:Option<Pipeline>,generation:u64,
    target:Option<Resource>,work:[Work;LIMIT],count:usize,phase:Phase,sequence:u64
}
impl<'a> Session<'a>{
    fn new(objects:&'a mut Objects)->Result<Self,Error>{
        if objects.removed||objects.open||objects.count!=0{return Err(Error::State);}
        Ok(Self{objects,pipeline:None,generation:0,target:None,work:[Work::Empty;LIMIT],count:0,phase:Phase::Idle,sequence:0})
    }
    fn create_pipeline(&mut self,vertex:&[u8],pixel:&[u8])->Result<u64,Error>{
        if self.pipeline.is_some(){return Err(Error::Pipeline);}
        let generation=self.generation.checked_add(1).filter(|&g|g<=MAX_GENERATION).ok_or(Error::Capacity)?;
        let vertex=StageProgram::compile(vertex,Stage::Vertex).map_err(|_|Error::Shader)?;
        let pixel=StageProgram::compile(pixel,Stage::Pixel).map_err(|_|Error::Shader)?;
        if vertex.inputs()!=2||pixel.inputs()!=2||!vertex.straight_line()||!pixel.straight_line(){return Err(Error::Pipeline);}
        self.pipeline=Some(Pipeline{vertex,pixel});self.generation=generation;Ok(generation)
    }
    fn release_pipeline(&mut self,generation:u64)->Result<(),Error>{
        if self.pipeline.is_none()||generation!=self.generation{return Err(Error::Pipeline);}
        self.pipeline=None;Ok(())
    }
    fn valid_target(&self,target:Resource)->bool{
        if !self.objects.current(target){return false;}
        let b=self.objects.buffers[target.slot];
        b.texture&&b.rt_allowed&&b.width==32&&b.height==32&&b.format==28&&b.size==4096&&
            b.heap==1&&b.state==RENDER_TARGET&&b.mapped==0&&b.maps==0&&self.objects.storage.get(target.slot).len()>=4096
    }
    fn begin(&mut self,target:Resource)->Result<(),Error>{
        if self.phase==Phase::Recording||self.phase==Phase::Closed{return Err(Error::State);}
        if !self.valid_target(target){return Err(Error::Target);}
        self.target=Some(target);self.work=[Work::Empty;LIMIT];self.count=0;self.phase=Phase::Recording;self.sequence=0;Ok(())
    }
    fn record(&mut self,work:Work)->Result<(),Error>{
        if self.phase!=Phase::Recording{return Err(Error::State);}
        if self.count==LIMIT{return Err(Error::Capacity);}
        if let Work::Draw{pipeline,..}=work{
            if self.pipeline.is_none()||pipeline!=self.generation{return Err(Error::Pipeline);}
        }
        self.work[self.count]=work;self.count+=1;Ok(())
    }
    fn close(&mut self)->Result<(),Error>{
        if self.phase!=Phase::Recording||self.count==0{return Err(Error::State);}
        self.phase=Phase::Closed;Ok(())
    }
    fn discard(&mut self){
        self.phase=Phase::Idle;self.target=None;self.work=[Work::Empty;LIMIT];self.count=0;self.sequence=0;
    }
    fn execute(&mut self)->Result<u64,Error>{
        if self.phase!=Phase::Closed{return Err(Error::State);}
        let target=self.target.ok_or(Error::Target)?;
        if !self.valid_target(target){return Err(Error::Target);}
        for work in &self.work[..self.count]{
            match work{
                Work::Draw{pipeline,..} if *pipeline!=self.generation||self.pipeline.is_none()=>return Err(Error::Pipeline),
                Work::Empty=>return Err(Error::State),_=>{}
            }
        }
        let next=self.objects.submitted.checked_add(1).ok_or(Error::Capacity)?;
        let mut scratch=[0u32;1024];
        for (p,raw) in scratch.iter_mut().zip(self.objects.storage[target.slot][..4096].chunks_exact(4)){
            *p=u32::from_le_bytes(raw.try_into().unwrap());
        }
        for &work in &self.work[..self.count]{
            match work{
                Work::Clear(color)=>scratch.fill(color),
                Work::Draw{positions,vertex_uniform,pixel_uniform,..}=>{
                    let p=self.pipeline.as_ref().ok_or(Error::Pipeline)?;
                    crate::software_gpu::shader_draw::raster_programmed(&mut scratch,&p.vertex,&p.pixel,positions,vertex_uniform,pixel_uniform,true).map_err(|_|Error::Shader)?;
                },
                Work::Empty=>return Err(Error::State)
            }
        }
        for (raw,p) in self.objects.storage.get_mut(target.slot)[..4096].chunks_exact_mut(4).zip(scratch){raw.copy_from_slice(&p.to_le_bytes());}
        self.objects.submitted=next;self.sequence=next;self.phase=Phase::Submitted;Ok(next)
    }
    fn capture(&self,sequence:u64,out:&mut[u32;1024])->Result<(),Error>{
        if self.phase!=Phase::Submitted||sequence==0||sequence!=self.sequence||sequence!=self.objects.submitted{return Err(Error::State);}
        let target=self.target.ok_or(Error::Target)?;
        if !self.valid_target(target){return Err(Error::Target);}
        for (p,raw) in out.iter_mut().zip(self.objects.storage[target.slot][..4096].chunks_exact(4)){*p=u32::from_le_bytes(raw.try_into().unwrap());}
        Ok(())
    }
}
pub(super) fn qualification(out_frame:&mut[u32;1024])->bool{
    use super::Buffer;
    use crate::shader_stage::FIXTURE;
    let mut d=Objects::new(48,56);d.refs[0]=2;d.refs[5]=1;
    d.buffers[0]=Buffer{size:4096,generation:1,texture:true,state:RENDER_TARGET,..Buffer::EMPTY};
    let Some(span)=d.storage.plan(0,4096)else{return false;};d.storage.install(0,span);
    let target=Resource{slot:0,generation:1};
    let Ok(mut s)=Session::new(&mut d)else{return false;};
    let Ok(old)=s.create_pipeline(FIXTURE,FIXTURE)else{return false;};
    let p=[[-0.875,0.875,0.0,1.0],[0.375,0.875,0.0,1.0],[-0.875,-0.375,0.0,1.0]];
    let shift=[0.125,-0.125,0.0,0.0];let uniform=[0.25,0.125,0.5,0.25];
    let draw=|pipeline,pixel_uniform|Work::Draw{pipeline,positions:p,vertex_uniform:shift,pixel_uniform};
    let background=0x40201008;
    if s.begin(target).is_err()||s.record(Work::Clear(background)).is_err()||s.record(draw(old,uniform)).is_err()||s.close().is_err()||s.release_pipeline(old).is_err(){return false;}
    let Ok(fail)=s.create_pipeline(FIXTURE,crate::software_gpu::shader_draw::OVERFLOW)else{return false;};
    if s.execute()!=Err(Error::Pipeline)||s.objects.submitted!=0||s.objects.storage[0][..4096].iter().any(|&v|v!=0){return false;}
    s.discard();
    if s.begin(target).is_err()||s.record(Work::Clear(background)).is_err()||s.record(draw(fail,[f32::MAX,0.0,0.0,0.0])).is_err()||s.close().is_err(){return false;}
    if s.execute()!=Err(Error::Shader)||s.objects.submitted!=0||s.objects.storage[0][..4096].iter().any(|&v|v!=0){return false;}
    s.discard();if s.release_pipeline(fail).is_err(){return false;}
    let Ok(g)=s.create_pipeline(FIXTURE,FIXTURE)else{return false;};
    if g<=fail||s.begin(target).is_err()||s.record(Work::Clear(background)).is_err()||s.record(draw(g,uniform)).is_err()||s.close().is_err(){return false;}
    if s.execute()!=Ok(1)||s.execute()!=Err(Error::State){return false;}
    let mut out=[0u32;1024];
    if s.capture(2,&mut out)!=Err(Error::State)||out.iter().any(|&p|p!=0)||s.capture(1,&mut out).is_err(){return false;}
    for y in 0..32{for x in 0..32{
        let expected=if x>=4&&y>=4&&x+y<=27{
            let r=((x+8)*255+16)/32;let g=((y+4)*255+16)/32;
            r.min(255)as u32|((g.min(255)as u32)<<8)|(128<<16)|(64<<24)
        }else{background};
        if out[y*32+x]!=expected{return false;}
    }}
    if s.begin(target).is_err()||s.record(Work::Clear(0)).is_err()||s.close().is_err(){return false;}
    s.objects.buffers[0].generation+=1;
    if s.execute()!=Err(Error::Target)||s.objects.submitted!=1{return false;}
    *out_frame=out;true
}
#[cfg(test)]
#[test]fn recorded_programmable_pipeline_transactions(){let mut frame=[0;1024];assert!(qualification(&mut frame));assert_eq!(frame[0],0x40201008);}
