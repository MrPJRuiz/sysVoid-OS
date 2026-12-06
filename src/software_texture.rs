//! Restricted orthographic projection and affine nearest-neighbor texture sampling.
use super::{PIXELS,SIDE};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Vertex{pub x:i16,pub y:i16,pub z:i16,pub u:u8,pub v:u8}
pub fn valid(v:[Vertex;3])->bool{
    if v.iter().any(|p|!(-16..=16).contains(&p.x)||!(-16..=16).contains(&p.y)||p.u>=32||p.v>=32){return false;}
    edge(v[0],v[1],2*i64::from(v[2].x),2*i64::from(v[2].y))!=0
}
fn edge(a:Vertex,b:Vertex,x:i64,y:i64)->i64{
    (i64::from(b.x)-i64::from(a.x))*(y-2*i64::from(a.y))-(i64::from(b.y)-i64::from(a.y))*(x-2*i64::from(a.x))
}
pub fn raster(color:&mut[u32;PIXELS],depth:&mut[u16;PIXELS],tex:&[u32;PIXELS],v:[Vertex;3]){
    let area=edge(v[0],v[1],2*i64::from(v[2].x),2*i64::from(v[2].y));
    let sign=area.signum();let denom=area.abs();
    for y in 0..SIDE{for x in 0..SIDE{
        let(px,py)=(2*x as i64-31,2*y as i64-31);
        let w=[edge(v[1],v[2],px,py)*sign,edge(v[2],v[0],px,py)*sign,edge(v[0],v[1],px,py)*sign];
        if w.iter().any(|&n|n<0){continue;}
        let interpolate=|values:[i64;3]|w.iter().zip(values).map(|(&w,v)|w*v).sum::<i64>()/denom;
        let z=interpolate(v.map(|p|i64::from(p.z)+32768))as u16;
        let u=interpolate(v.map(|p|i64::from(p.u)))as usize;
        let t=interpolate(v.map(|p|i64::from(p.v)))as usize;
        let i=y*SIDE+x;
        if z<depth[i]{depth[i]=z;color[i]=tex[t*SIDE+u];}
    }}
}
pub fn vertices()->[Vertex;3]{
    [Vertex{x:-12,y:-12,z:0,u:0,v:0},Vertex{x:4,y:-12,z:0,u:16,v:0},Vertex{x:-12,y:4,z:0,u:0,v:16}]
}
pub fn expected(x:usize,y:usize)->u32{
    if x>=4&&y>=4&&x+y<=23{(x-4)as u32|(((y-4)as u32)<<8)|0x800000}else{0x201008}
}
