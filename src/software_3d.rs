//! Bounded screen-space depth rasterizer and private four-instruction pixel program.
//! No arbitrary shader execution, DXIL, projection, clipping or hardware acceleration.
use super::{PIXELS,SIDE};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Vertex{pub x:u8,pub y:u8,pub z:u16}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Program([u32;4]);
impl Program{
    pub fn new(words:[u32;4])->Option<Self>{
        // Load RGB, add X-dependent RGB, add Y-dependent RGB, end.
        if words[0]>>24!=1||words[1]>>24!=2||words[2]>>24!=3||words[3]!=0{return None;}
        Some(Self(words))
    }
    fn shade(self,x:usize,y:usize)->u32{
        let mut rgb=0;
        for i in 0..3{
            let shift=i*8;
            let lane=|n:usize|((self.0[n]>>shift)&255)as usize;
            let c=(lane(0)+lane(1)*x+lane(2)*y).min(255)as u32;
            rgb|=c<<shift;
        }
        rgb
    }
}
fn edge(a:Vertex,b:Vertex,x:i64,y:i64)->i64{
    (i64::from(b.x)-i64::from(a.x))*(y-2*i64::from(a.y))-(i64::from(b.y)-i64::from(a.y))*(x-2*i64::from(a.x))
}
pub fn valid(v:[Vertex;3])->bool{
    v.iter().all(|v|usize::from(v.x)<=SIDE&&usize::from(v.y)<=SIDE)
        &&edge(v[0],v[1],2*i64::from(v[2].x),2*i64::from(v[2].y))!=0
}
pub fn raster(color:&mut[u32;PIXELS],depth:&mut[u16;PIXELS],v:[Vertex;3],p:Program){
    let area=edge(v[0],v[1],2*i64::from(v[2].x),2*i64::from(v[2].y));
    let sign=area.signum();let denom=area.abs();
    for y in 0..SIDE{for x in 0..SIDE{
        let (px,py)=(2*x as i64+1,2*y as i64+1);
        let w=[edge(v[1],v[2],px,py)*sign,edge(v[2],v[0],px,py)*sign,edge(v[0],v[1],px,py)*sign];
        if w.iter().any(|&n|n<0){continue;}
        let z=(w.iter().zip(v).map(|(&w,v)|w*i64::from(v.z)).sum::<i64>()/denom)as u16;
        let i=y*SIDE+x;
        if z<depth[i]{depth[i]=z;color[i]=p.shade(x,y);}
    }}
}
pub fn expected(x:usize,y:usize)->u32{
    let far=x>=4&&y>=4&&x+y<=27;
    let near=x>=12&&y>=4&&x+y<=31;
    if near&&(!far||x<20){(32+4*x)as u32|(((16+4*y)as u32)<<8)|(128<<16)}
    else if far{0xff}else{0x201008}
}
pub fn commands(target:super::Handle)->[super::Command;5]{
    use super::Command;
    let v=|x,y,z|Vertex{x,y,z};
    let solid=|rgb:u32|Program::new([0x01000000|rgb,0x02000000,0x03000000,0]).unwrap();
    [
        Command::Clear{target,color:0x201008},
        Command::ClearDepth{target,value:u16::MAX},
        Command::DepthTriangle{target,vertices:[v(4,4,30000),v(24,4,30000),v(4,24,30000)],program:solid(0xff)},
        Command::DepthTriangle{target,vertices:[v(12,4,10000),v(28,4,50000),v(12,20,10000)],program:Program::new([0x01801020,0x02000004,0x03000400,0]).unwrap()},
        Command::DepthTriangle{target,vertices:[v(12,4,60000),v(12,20,60000),v(28,4,60000)],program:solid(0xff00)},
    ]
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn shader_and_triangle_validation(){
        assert!(Program::new([0x01801020,0x02000004,0x03000400,0]).is_some());
        for words in [[0,0x02000000,0x03000000,0],[0x01000000,0x02000000,0x03000000,1],[0x01000000,0x03000000,0x02000000,0]]{
            assert!(Program::new(words).is_none());
        }
        let v=Vertex{x:1,y:1,z:0};assert!(!valid([v,v,v]));
        assert!(!valid([v,Vertex{x:33,y:1,z:0},Vertex{x:1,y:2,z:0}]));
    }
}
