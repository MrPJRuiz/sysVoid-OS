//! Original bounded software reference backend, not a D3D12 device or GPU driver.
#[path="software_3d.rs"]
pub mod depth;
#[path="software_texture.rs"]
pub mod texture;
#[path="software_perspective.rs"]
pub mod perspective;
#[path="software_clipping.rs"]
pub mod clipping;
pub const SIDE:usize=32;
pub const PIXELS:usize=SIDE*SIDE;
const SLOTS:usize=4;
const MAX_COMMANDS:usize=16;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Invalid,Capacity,Handle,State,Fence}
type Result<T>=core::result::Result<T,Error>;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum State{CopyDest,CopySource,RenderTarget,Present,ShaderRead}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Handle(u64);
impl Handle{pub const fn from_raw(value:u64)->Self{Self(value)}pub const fn raw(self)->u64{self.0}}
#[derive(Clone,Copy)]
struct Resource{generation:u32,state:Option<State>,pixels:[u32;PIXELS],depth:[u16;PIXELS]}
impl Resource{const EMPTY:Self=Self{generation:0,state:None,pixels:[0;PIXELS],depth:[u16::MAX;PIXELS]};}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Vertex{pub x:u8,pub y:u8}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Shader{pub base:[u8;3],pub x:[u8;3],pub y:[u8;3]}
impl Shader{
    fn shade(self,x:usize,y:usize)->u32{
        let c=core::array::from_fn::<u8,3,_>(|i|(usize::from(self.base[i])+usize::from(self.x[i])*x+usize::from(self.y[i])*y).min(255)as u8);
        u32::from(c[0])|(u32::from(c[1])<<8)|(u32::from(c[2])<<16)
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Command{
    Barrier{resource:Handle,from:State,to:State},
    Clear{target:Handle,color:u32},
    Copy{source:Handle,target:Handle},
    Triangle{target:Handle,vertices:[Vertex;3],shader:Shader},
    ClearDepth{target:Handle,value:u16},
    DepthTriangle{target:Handle,vertices:[depth::Vertex;3],program:depth::Program},
    TexturedTriangle{target:Handle,texture:Handle,vertices:[texture::Vertex;3]},
    PerspectiveTriangle{target:Handle,texture:Handle,vertices:[texture::Vertex;3]},
    ClippedTriangle{target:Handle,texture:Handle,vertices:[texture::Vertex;3]},
}
#[derive(Clone,Copy)]
struct Chain{images:[Handle;2],back:usize,front:Option<usize>}
pub struct Device{owner:u32,resources:[Resource;SLOTS],completed:u64,chain:Option<Chain>}
impl Device{
    pub fn new(owner:u32)->Result<Self>{
        if owner==0{return Err(Error::Invalid);}
        Ok(Self{owner,resources:[Resource::EMPTY;SLOTS],completed:0,chain:None})
    }
    fn token(&self,i:usize)->Handle{
        Handle((u64::from(self.owner)<<32)|(u64::from(self.resources[i].generation)<<8)|(i as u64+1))
    }
    fn index(&self,h:Handle)->Result<usize>{
        let i=((h.0&255)as usize).checked_sub(1).ok_or(Error::Handle)?;
        if i>=SLOTS||self.resources[i].state.is_none()||self.token(i)!=h{return Err(Error::Handle);}
        Ok(i)
    }
    pub fn allocate(&mut self,initial:State)->Result<Handle>{
        let i=self.resources.iter().position(|r|r.state.is_none()&&r.generation<0xffffff).ok_or(Error::Capacity)?;
        let r=&mut self.resources[i];r.generation+=1;r.state=Some(initial);r.pixels.fill(0);r.depth.fill(u16::MAX);
        Ok(self.token(i))
    }
    pub fn release(&mut self,h:Handle)->Result<()>{
        if self.chain.is_some_and(|c|c.images.contains(&h)){return Err(Error::State);}
        let i=self.index(h)?;self.resources[i].pixels.fill(0);self.resources[i].depth.fill(u16::MAX);self.resources[i].state=None;Ok(())
    }
    pub fn upload(&mut self,h:Handle,pixels:&[u32;PIXELS])->Result<()>{
        let i=self.index(h)?;
        if self.resources[i].state!=Some(State::CopyDest){return Err(Error::State);}
        if pixels.iter().any(|&p|p>0xffffff){return Err(Error::Invalid);}
        self.resources[i].pixels=*pixels;Ok(())
    }
    pub fn create_chain(&mut self)->Result<()>{
        if self.chain.is_some(){return Err(Error::State);}
        if self.resources.iter().filter(|r|r.state.is_none()&&r.generation<0xffffff).count()<2{return Err(Error::Capacity);}
        let a=self.allocate(State::RenderTarget)?;let b=self.allocate(State::RenderTarget)?;
        self.chain=Some(Chain{images:[a,b],back:0,front:None});Ok(())
    }
    pub fn back(&self)->Option<Handle>{self.chain.map(|c|c.images[c.back])}
    pub fn front(&self)->Option<Handle>{self.chain.and_then(|c|c.front.map(|i|c.images[i]))}
    pub fn flip(&mut self,fence:u64)->Result<()>{
        let mut c=self.chain.ok_or(Error::State)?;
        if fence==0||fence!=self.completed{return Err(Error::Fence);}
        let h=c.images[c.back];self.present(h)?;
        let next=1-c.back;
        let i=self.index(c.images[next])?;
        if self.resources[i].state!=Some(if c.front.is_some(){State::Present}else{State::RenderTarget}){return Err(Error::State);}
        self.resources[i].state=Some(State::RenderTarget);self.resources[i].pixels.fill(0);self.resources[i].depth.fill(u16::MAX);
        c.front=Some(c.back);c.back=next;self.chain=Some(c);Ok(())
    }
    pub fn destroy_chain(&mut self)->Result<()>{
        let c=self.chain.take().ok_or(Error::State)?;
        self.release(c.images[0])?;self.release(c.images[1])?;Ok(())
    }
    pub fn completed(&self)->u64{self.completed}
    pub fn clear(&mut self){self.chain=None;for r in &mut self.resources{r.pixels.fill(0);r.depth.fill(u16::MAX);r.state=None;}}
    pub fn empty(&self)->bool{self.resources.iter().all(|r|r.state.is_none())}
    pub fn present(&self,h:Handle)->Result<&[u32;PIXELS]>{
        let i=self.index(h)?;
        if self.resources[i].state!=Some(State::Present){return Err(Error::State);}
        Ok(&self.resources[i].pixels)
    }
    /// Private shader-driven draw on the existing software resource device.
    /// Screen-space sample coordinates are the pixel register, not DXIL
    /// varyings. Only w=1 and in-bounds integer viewport vertices are accepted.
    /// RGB storage ignores alpha; no depth, blending or clipping in this path.
    #[cfg(feature="win32-d3d12-object-self-test")]
    pub fn draw_shader_triangle(&mut self,fence:u64,target:Handle,
        vertices:[[f32;4];3],vertex:&crate::shader_stage::StageProgram,
        vertex_uniform:[f32;4],pixel:&crate::shader_stage::StageProgram,
        pixel_uniform:[f32;4])->Result<()>{
        use crate::shader_stage::Stage;
        if fence<=self.completed{return Err(Error::Fence);}
        let index=self.index(target)?;
        if self.front()==Some(target)||self.resources[index].state!=Some(State::RenderTarget){return Err(Error::State);}
        if vertex.stage()!=Stage::Vertex||pixel.stage()!=Stage::Pixel||
            !vertex.raster_eligible()||!pixel.raster_eligible(){return Err(Error::Invalid);}
        let mut v=[Vertex{x:0,y:0};3];
        for (i,position) in vertices.iter().enumerate(){
            let registers=[*position,vertex_uniform];
            let [x,y,z,w]=vertex.vertex_position(&registers[..vertex.inputs()]).map_err(|_|Error::Invalid)?;
            if w!=1.0||!(0.0..=1.0).contains(&z)||!(-1.0..=1.0).contains(&x)||!(-1.0..=1.0).contains(&y){return Err(Error::Invalid);}
            let sx=(x+1.0)*(SIDE as f32*0.5);let sy=(1.0-y)*(SIDE as f32*0.5);
            let ix=sx as u8;let iy=sy as u8;
            if f32::from(ix)!=sx||f32::from(iy)!=sy{return Err(Error::Invalid);}
            v[i]=Vertex{x:ix,y:iy};
        }
        let a=area(v);if a==0{return Err(Error::Invalid);}
        // All fragments are rendered into a private snapshot. A failure at
        // any covered pixel leaves resource bytes, state and fence unchanged.
        let mut scratch=self.resources[index].pixels;
        for y in 0..SIDE{for x in 0..SIDE{
            let (px,py)=(2*x as i32+1,2*y as i32+1);
            if [(v[0],v[1]),(v[1],v[2]),(v[2],v[0])].iter().all(|&(p,q)|{
                let e=edge(p,q,px,py);if a>0{e>=0}else{e<=0}
            }){
                let registers=[[x as f32/SIDE as f32,y as f32/SIDE as f32,0.0,1.0],pixel_uniform];
                let [r,g,b,_]=pixel.pixel_rgba8(&registers[..pixel.inputs()]).map_err(|_|Error::Invalid)?;
                scratch[y*SIDE+x]=u32::from(r)|(u32::from(g)<<8)|(u32::from(b)<<16);
            }
        }}
        self.resources[index].pixels=scratch;self.completed=fence;Ok(())
    }
    pub fn submit(&mut self,fence:u64,commands:&[Command])->Result<()>{
        if fence<=self.completed{return Err(Error::Fence);}
        if commands.is_empty()||commands.len()>MAX_COMMANDS{return Err(Error::Capacity);}
        let mut states=core::array::from_fn::<Option<State>,SLOTS,_>(|i|self.resources[i].state);
        // Complete preflight before any resource or fence changes.
        for &cmd in commands{
            let target=match cmd{Command::Barrier{resource,..}=>resource,Command::Clear{target,..}|Command::Copy{target,..}|Command::Triangle{target,..}|Command::ClearDepth{target,..}|Command::DepthTriangle{target,..}|Command::TexturedTriangle{target,..}|Command::PerspectiveTriangle{target,..}|Command::ClippedTriangle{target,..}=>target};
            if self.front()==Some(target){return Err(Error::State);}
            match cmd{
                Command::Barrier{resource,from,to}=>{
                    let i=self.index(resource)?;
                    if states[i]!=Some(from)||from==to{return Err(Error::State);}
                    states[i]=Some(to);
                }
                Command::Clear{target,color}=>{
                    if states[self.index(target)?]!=Some(State::RenderTarget){return Err(Error::State);}
                    if color>0xffffff{return Err(Error::Invalid);}
                }
                Command::Copy{source,target}=>{
                    let s=self.index(source)?;let t=self.index(target)?;
                    if s==t||states[s]!=Some(State::CopySource)||states[t]!=Some(State::CopyDest){return Err(Error::State);}
                }
                Command::ClippedTriangle{target,texture,vertices}=>{
                    let t=self.index(target)?;let s=self.index(texture)?;
                    if t==s||states[t]!=Some(State::RenderTarget)||states[s]!=Some(State::ShaderRead){return Err(Error::State);}
                    if !clipping::valid(vertices){return Err(Error::Invalid);}
                }
                Command::PerspectiveTriangle{target,texture,vertices}=>{
                    let t=self.index(target)?;let s=self.index(texture)?;
                    if t==s||states[t]!=Some(State::RenderTarget)||states[s]!=Some(State::ShaderRead){return Err(Error::State);}
                    if !perspective::valid(vertices){return Err(Error::Invalid);}
                }
                Command::TexturedTriangle{target,texture,vertices}=>{
                    let t=self.index(target)?;let s=self.index(texture)?;
                    if t==s||states[t]!=Some(State::RenderTarget)||states[s]!=Some(State::ShaderRead){return Err(Error::State);}
                    if !texture::valid(vertices){return Err(Error::Invalid);}
                }
                Command::ClearDepth{target,..}=>{if states[self.index(target)?]!=Some(State::RenderTarget){return Err(Error::State);}}
                Command::DepthTriangle{target,vertices,..}=>{
                    if states[self.index(target)?]!=Some(State::RenderTarget){return Err(Error::State);}
                    if !depth::valid(vertices){return Err(Error::Invalid);}
                }
                Command::Triangle{target,vertices,shader:_}=>{
                    if states[self.index(target)?]!=Some(State::RenderTarget){return Err(Error::State);}
                    if vertices.iter().any(|v|usize::from(v.x)>SIDE||usize::from(v.y)>SIDE)||area(vertices)==0{return Err(Error::Invalid);}
                }
            }
        }
        for &cmd in commands{
            match cmd{
                Command::Barrier{resource,to,..}=>{let i=self.index(resource).unwrap();self.resources[i].state=Some(to);}
                Command::Clear{target,color}=>{let i=self.index(target).unwrap();self.resources[i].pixels.fill(color);}
                Command::Copy{source,target}=>{
                    let s=self.index(source).unwrap();let t=self.index(target).unwrap();
                    let pixels=self.resources[s].pixels;self.resources[t].pixels=pixels;
                }
                Command::ClippedTriangle{target,texture,vertices}=>{
                    let s=self.index(texture).unwrap();let t=self.index(target).unwrap();let tex=self.resources[s].pixels;
                    let r=&mut self.resources[t];clipping::raster(&mut r.pixels,&mut r.depth,&tex,vertices);
                }
                Command::PerspectiveTriangle{target,texture,vertices}=>{
                    let s=self.index(texture).unwrap();let t=self.index(target).unwrap();let tex=self.resources[s].pixels;
                    let r=&mut self.resources[t];perspective::raster(&mut r.pixels,&mut r.depth,&tex,vertices);
                }
                Command::TexturedTriangle{target,texture,vertices}=>{
                    let s=self.index(texture).unwrap();let t=self.index(target).unwrap();let tex=self.resources[s].pixels;
                    let r=&mut self.resources[t];texture::raster(&mut r.pixels,&mut r.depth,&tex,vertices);
                }
                Command::ClearDepth{target,value}=>{let i=self.index(target).unwrap();self.resources[i].depth.fill(value);}
                Command::DepthTriangle{target,vertices,program}=>{let i=self.index(target).unwrap();let r=&mut self.resources[i];depth::raster(&mut r.pixels,&mut r.depth,vertices,program);}
                Command::Triangle{target,vertices,shader}=>{
                    let i=self.index(target).unwrap();raster(&mut self.resources[i].pixels,vertices,shader);
                }
            }
        }
        self.completed=fence;Ok(())
    }
}
fn edge(a:Vertex,b:Vertex,x:i32,y:i32)->i32{
    (i32::from(b.x)-i32::from(a.x))*(y-2*i32::from(a.y))-(i32::from(b.y)-i32::from(a.y))*(x-2*i32::from(a.x))
}
fn area(v:[Vertex;3])->i32{edge(v[0],v[1],2*i32::from(v[2].x),2*i32::from(v[2].y))}
fn raster(pixels:&mut[u32;PIXELS],v:[Vertex;3],shader:Shader){
    let positive=area(v)>0;
    for y in 0..SIDE{for x in 0..SIDE{
        let(px,py)=(2*x as i32+1,2*y as i32+1);
        if [(v[0],v[1]),(v[1],v[2]),(v[2],v[0])].iter().all(|&(a,b)|{
            let e=edge(a,b,px,py);if positive{e>=0}else{e<=0}
        }){pixels[y*SIDE+x]=shader.shade(x,y);}
    }}
}
/// Exercise resource ownership, transactions, state barriers, rendering,
/// copy, fence sequencing, stale handles, and zero-initialized reuse.
pub fn qualification()->Result<[u32;PIXELS]>{
    use Command::*;use State::*;
    let mut a=Device::new(1)?;let mut b=Device::new(2)?;
    let t=a.allocate(RenderTarget)?;let dst=a.allocate(CopyDest)?;let other=b.allocate(RenderTarget)?;
    let vertices=[Vertex{x:4,y:4},Vertex{x:24,y:4},Vertex{x:4,y:24}];
    let shader=Shader{base:[32,16,128],x:[4,0,0],y:[0,4,0]};
    if a.submit(1,&[Clear{target:t,color:0x201008},Clear{target:other,color:0}])!=Err(Error::Handle)
        ||a.completed()!=0||a.resources[a.index(t)?].pixels.iter().any(|&p|p!=0){return Err(Error::Invalid);}
    a.submit(1,&[Clear{target:t,color:0x201008},Triangle{target:t,vertices,shader},
        Barrier{resource:t,from:RenderTarget,to:CopySource},Copy{source:t,target:dst},
        Barrier{resource:dst,from:CopyDest,to:Present}])?;
    if a.completed()!=1||a.submit(1,&[Barrier{resource:dst,from:Present,to:CopyDest}])!=Err(Error::Fence)
        ||a.submit(2,&[Clear{target:dst,color:0}])!=Err(Error::State){return Err(Error::Invalid);}
    let pixels=*a.present(dst)?;
    for y in 0..SIDE{for x in 0..SIDE{
        let expected=if x>=4&&y>=4&&x+y<=27{(32+4*x)as u32|(((16+4*y)as u32)<<8)|(128<<16)}else{0x201008};
        if pixels[y*SIDE+x]!=expected{return Err(Error::Invalid);}
    }}
    a.release(t)?;a.release(dst)?;b.release(other)?;
    let fresh=a.allocate(Present)?;
    if fresh==t||a.present(t)!=Err(Error::Handle)||a.present(fresh)?.iter().any(|&p|p!=0){return Err(Error::Invalid);}
    a.release(fresh)?;
    Ok(pixels)
}
pub fn qualification_depth()->Result<[u32;PIXELS]>{
    let mut d=Device::new(3)?;
    let h=d.allocate(State::RenderTarget)?;
    let cmds=depth::commands(h);
    let mut bad=cmds;
    let v=depth::Vertex{x:4,y:4,z:0};
    bad[4]=Command::DepthTriangle{target:h,vertices:[v;3],program:depth::Program::new([0x01000000,0x02000000,0x03000000,0]).unwrap()};
    if d.submit(1,&bad)!=Err(Error::Invalid)||d.completed()!=0||d.resources[0].pixels.iter().any(|&p|p!=0)||d.resources[0].depth.iter().any(|&z|z!=u16::MAX){return Err(Error::Invalid);}
    d.submit(1,&cmds)?;
    d.submit(2,&[Command::Barrier{resource:h,from:State::RenderTarget,to:State::Present}])?;
    let pixels=*d.present(h)?;
    for y in 0..SIDE{for x in 0..SIDE{if pixels[y*SIDE+x]!=depth::expected(x,y){return Err(Error::Invalid);}}}
    d.release(h)?;
    let fresh=d.allocate(State::RenderTarget)?;
    if fresh==h||d.resources[0].depth.iter().any(|&z|z!=u16::MAX){return Err(Error::Invalid);}
    Ok(pixels)
}
pub fn qualification_pipeline()->Result<[u32;PIXELS]>{
    use Command::*;use State::*;
    let mut d=Device::new(7)?;
    let tex=d.allocate(CopyDest)?;
    let pixels=core::array::from_fn(|i|(i%32)as u32|(((i/32)as u32)<<8)|0x800000);
    d.upload(tex,&pixels)?;
    d.create_chain()?;
    let first=d.back().ok_or(Error::State)?;
    if d.front().is_some()||d.flip(0)!=Err(Error::Fence)||d.release(first)!=Err(Error::State){return Err(Error::Invalid);}
    d.submit(1,&[Barrier{resource:tex,from:CopyDest,to:ShaderRead},Clear{target:first,color:0x201008},
        TexturedTriangle{target:first,texture:tex,vertices:texture::vertices()},Barrier{resource:first,from:RenderTarget,to:Present}])?;
    d.flip(1)?;
    if d.front()!=Some(first)||d.submit(2,&[Barrier{resource:first,from:Present,to:RenderTarget}])!=Err(Error::State){return Err(Error::Invalid);}
    let image=*d.present(first)?;
    for y in 0..SIDE{for x in 0..SIDE{if image[y*SIDE+x]!=texture::expected(x,y){return Err(Error::Invalid);}}}
    let second=d.back().ok_or(Error::State)?;
    if first==second||d.flip(1)!=Err(Error::State){return Err(Error::Invalid);}
    d.submit(2,&[Clear{target:second,color:0xff00},Barrier{resource:second,from:RenderTarget,to:Present}])?;
    if d.present(first)?!=&image{return Err(Error::Invalid);}
    d.flip(2)?;
    if d.front()!=Some(second)||d.back()!=Some(first)||d.present(first)!=Err(Error::State)||d.present(second)?.iter().any(|&p|p!=0xff00){return Err(Error::Invalid);}
    d.destroy_chain()?;d.release(tex)?;
    if !d.empty(){return Err(Error::Invalid);}
    Ok(image)
}
pub fn qualification_perspective()->Result<[u32;PIXELS]>{
    use Command::*;use State::*;
    let mut d=Device::new(8)?;let t=d.allocate(CopyDest)?;
    let tex=core::array::from_fn(|i|(i%32)as u32|(((i/32)as u32)<<8)|0x800000);
    d.upload(t,&tex)?;d.create_chain()?;let h=d.back().ok_or(Error::State)?;
    let mut invalid=perspective::vertices();invalid[0].z=0;
    let prefix=Barrier{resource:t,from:CopyDest,to:ShaderRead};
    let clear=Clear{target:h,color:0x201008};
    if d.submit(1,&[prefix,clear,PerspectiveTriangle{target:h,texture:t,vertices:invalid}])!=Err(Error::Invalid)
        ||d.completed()!=0||d.resources[d.index(h)?].pixels.iter().any(|&p|p!=0){return Err(Error::Invalid);}
    d.submit(1,&[prefix,clear,PerspectiveTriangle{target:h,texture:t,vertices:perspective::vertices()},Barrier{resource:h,from:RenderTarget,to:Present}])?;
    d.flip(1)?;let image=*d.present(h)?;
    for y in 0..SIDE{for x in 0..SIDE{if image[y*SIDE+x]!=perspective::expected(x,y){return Err(Error::Invalid);}}}
    d.destroy_chain()?;d.release(t)?;if !d.empty(){return Err(Error::Invalid);}Ok(image)
}
pub fn qualification_clipping()->Result<[u32;PIXELS]>{
    use Command::*;use State::*;
    let mut d=Device::new(8)?;let t=d.allocate(CopyDest)?;
    let tex=core::array::from_fn(|i|(i%32)as u32|(((i/32)as u32)<<8)|0x800000);
    d.upload(t,&tex)?;d.create_chain()?;let h=d.back().ok_or(Error::State)?;
    let mut invalid=clipping::vertices();invalid[0].x=129;
    let prefix=Barrier{resource:t,from:CopyDest,to:ShaderRead};
    let clear=Clear{target:h,color:0x201008};
    if d.submit(1,&[prefix,clear,ClippedTriangle{target:h,texture:t,vertices:invalid}])!=Err(Error::Invalid)
        ||d.completed()!=0||d.resources[d.index(h)?].pixels.iter().any(|&p|p!=0){return Err(Error::Invalid);}
    d.submit(1,&[prefix,clear,ClippedTriangle{target:h,texture:t,vertices:clipping::vertices()},Barrier{resource:h,from:RenderTarget,to:Present}])?;
    d.flip(1)?;let image=*d.present(h)?;
    for y in 0..SIDE{for x in 0..SIDE{if image[y*SIDE+x]!=clipping::expected(x,y){return Err(Error::Invalid);}}}
    d.destroy_chain()?;d.release(t)?;if !d.empty(){return Err(Error::Invalid);}Ok(image)
}
/// Native qualification: shader-transformed geometry and shader-produced
/// colors, with late fragment failure rollback and full independent readback.
#[cfg(feature="win32-d3d12-object-self-test")]
pub fn qualification_shader_draw()->Result<[u32;PIXELS]>{
    use crate::shader_stage::{Stage,StageProgram,FIXTURE};
    // Original bitcode: return (a+a)*b. Overflows only at later fragments.
    const OVERFLOW:&[u8]=&[66,67,192,222,33,12,0,0,15,0,0,0,11,130,32,17,3,0,0,0,4,0,0,0,11,130,97,3,48,70,32,128,85,4,16,4,1,0,0,0,67,6,1,0,194,48,0,0,4,0,0,0,11,130,96,194,32,8,192,132,33,16,132,41,65,0,0,0,0,0,0,0];
    let vertex=StageProgram::compile(FIXTURE,Stage::Vertex).map_err(|_|Error::Invalid)?;
    let pixel=StageProgram::compile(FIXTURE,Stage::Pixel).map_err(|_|Error::Invalid)?;
    let overflow=StageProgram::compile(OVERFLOW,Stage::Pixel).map_err(|_|Error::Invalid)?;
    let mut d=Device::new(9)?;let h=d.allocate(State::RenderTarget)?;
    let vertices=[[-1.0,1.0,0.5,1.0],[0.25,1.0,0.5,1.0],[-1.0,-0.25,0.5,1.0]];
    let offset=[0.25,-0.25,0.0,0.0];let background=0x201008;
    d.submit(1,&[Command::Clear{target:h,color:background}])?;
    let bad_uniform=[f32::MAX,0.0,0.0,0.5];
    if overflow.pixel_rgba8(&[[4.0/32.0,4.0/32.0,0.0,1.0],bad_uniform]).is_err()||
        overflow.pixel_rgba8(&[[20.0/32.0,4.0/32.0,0.0,1.0],bad_uniform]).is_ok(){return Err(Error::Invalid);}
    if d.draw_shader_triangle(2,h,vertices,&vertex,offset,&overflow,bad_uniform)!=Err(Error::Invalid)||
        d.completed()!=1||d.resources[d.index(h)?].pixels!=[background;PIXELS]||
        d.resources[d.index(h)?].state!=Some(State::RenderTarget){return Err(Error::Invalid);}
    d.draw_shader_triangle(2,h,vertices,&vertex,offset,&pixel,[0.0,0.0,0.5,0.0])?;
    if d.completed()!=2||d.draw_shader_triangle(2,h,vertices,&vertex,offset,&pixel,[0.0;4])!=Err(Error::Fence){return Err(Error::Invalid);}
    d.submit(3,&[Command::Barrier{resource:h,from:State::RenderTarget,to:State::Present}])?;
    let image=*d.present(h)?;
    for y in 0..SIDE{for x in 0..SIDE{
        let expected=if x>=4&&y>=4&&x+y<=27{
            ((255*x+16)/32)as u32|(((255*y+16)/32)as u32)<<8|0x800000
        }else{background};
        if image[y*SIDE+x]!=expected{return Err(Error::Invalid);}
    }}
    d.release(h)?;if !d.empty(){return Err(Error::Invalid);}Ok(image)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn clipping_pipeline(){assert!(qualification_clipping().is_ok());}
    #[test]fn perspective_pipeline(){assert!(qualification_perspective().is_ok());}
    #[test]fn texture_swap_pipeline(){assert!(qualification_pipeline().is_ok());}
    #[test]fn depth_pipeline(){assert!(qualification_depth().is_ok());}
    #[test]fn full_reference_pipeline(){assert!(qualification().is_ok());}
    #[test]fn bounds_and_transactional_validation(){
        let mut d=Device::new(7).unwrap();
        let h=d.allocate(State::RenderTarget).unwrap();
        let shader=Shader{base:[0;3],x:[255;3],y:[255;3]};
        let v=Vertex{x:0,y:0};
        let bad=Command::Triangle{target:h,vertices:[v,v,v],shader};
        assert_eq!(d.submit(1,&[Command::Clear{target:h,color:0xff},bad]),Err(Error::Invalid));
        assert_eq!(d.resources[0].pixels,[0;PIXELS]);assert_eq!(d.completed(),0);
        for _ in 1..SLOTS{d.allocate(State::CopyDest).unwrap();}
        assert_eq!(d.allocate(State::Present),Err(Error::Capacity));
        assert_eq!(d.submit(1,&[Command::Clear{target:h,color:0};MAX_COMMANDS+1]),Err(Error::Capacity));
    }
}
