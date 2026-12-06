//! Original bounded software reference backend, not a D3D12 device or GPU driver.
#[path="software_3d.rs"]
pub mod depth;
pub const SIDE:usize=32;
pub const PIXELS:usize=SIDE*SIDE;
const SLOTS:usize=4;
const MAX_COMMANDS:usize=16;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Invalid,Capacity,Handle,State,Fence}
type Result<T>=core::result::Result<T,Error>;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum State{CopyDest,CopySource,RenderTarget,Present}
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
}
pub struct Device{owner:u32,resources:[Resource;SLOTS],completed:u64}
impl Device{
    pub fn new(owner:u32)->Result<Self>{
        if owner==0{return Err(Error::Invalid);}
        Ok(Self{owner,resources:[Resource::EMPTY;SLOTS],completed:0})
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
        let i=self.index(h)?;self.resources[i].pixels.fill(0);self.resources[i].depth.fill(u16::MAX);self.resources[i].state=None;Ok(())
    }
    pub fn completed(&self)->u64{self.completed}
    pub fn clear(&mut self){for r in &mut self.resources{r.pixels.fill(0);r.depth.fill(u16::MAX);r.state=None;}}
    pub fn empty(&self)->bool{self.resources.iter().all(|r|r.state.is_none())}
    pub fn present(&self,h:Handle)->Result<&[u32;PIXELS]>{
        let i=self.index(h)?;
        if self.resources[i].state!=Some(State::Present){return Err(Error::State);}
        Ok(&self.resources[i].pixels)
    }
    pub fn submit(&mut self,fence:u64,commands:&[Command])->Result<()>{
        if fence<=self.completed{return Err(Error::Fence);}
        if commands.is_empty()||commands.len()>MAX_COMMANDS{return Err(Error::Capacity);}
        let mut states=core::array::from_fn::<Option<State>,SLOTS,_>(|i|self.resources[i].state);
        // Complete preflight before any resource or fence changes.
        for &cmd in commands{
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
#[cfg(test)]
mod tests{
    use super::*;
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
