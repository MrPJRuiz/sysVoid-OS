//! Fixed 90-degree camera, bounded positive depth and perspective-correct UVs.
//! Coordinates are snapped to a 1/256 pixel grid before rasterization.
use super::{PIXELS,SIDE,texture::Vertex};
const SCALE:i64=256;
const HALF:i64=16*SCALE;
#[derive(Clone,Copy)]
struct Projected{x:i64,y:i64,z:i64,u:i64,v:i64}
fn project(v:Vertex)->Option<Projected>{
    let z=i64::from(v.z);let x=i64::from(v.x);let y=i64::from(v.y);
    if !(16..=64).contains(&z)||x.abs()>z||y.abs()>z||v.u>=32||v.v>=32{return None;}
    Some(Projected{x:x*HALF/z,y:y*HALF/z,z,u:i64::from(v.u),v:i64::from(v.v)})
}
fn edge(a:Projected,b:Projected,x:i64,y:i64)->i64{
    (b.x-a.x)*(y-a.y)-(b.y-a.y)*(x-a.x)
}
fn triangle(v:[Vertex;3])->Option<([Projected;3],i64)>{
    let p=[project(v[0])?,project(v[1])?,project(v[2])?];
    let a=edge(p[0],p[1],p[2].x,p[2].y);
    (a!=0).then_some((p,a))
}
pub fn valid(v:[Vertex;3])->bool{triangle(v).is_some()}
pub fn raster(color:&mut[u32;PIXELS],depth:&mut[u16;PIXELS],tex:&[u32;PIXELS],v:[Vertex;3]){
    let Some((p,area))=triangle(v)else{return;};
    let sign=area.signum();let area=area.abs();
    // Exact rational weights: multiply by the other two depths rather than
    // approximating reciprocals. Input bounds keep every product within i64.
    let prod=p[0].z*p[1].z*p[2].z;
    let factors=[p[1].z*p[2].z,p[0].z*p[2].z,p[0].z*p[1].z];
    for y in 0..SIDE{for x in 0..SIDE{
        let px=x as i64*SCALE+SCALE/2-HALF;let py=y as i64*SCALE+SCALE/2-HALF;
        let w=[edge(p[1],p[2],px,py)*sign,edge(p[2],p[0],px,py)*sign,edge(p[0],p[1],px,py)*sign];
        if w.iter().any(|&n|n<0){continue;}
        let q=[w[0]*factors[0],w[1]*factors[1],w[2]*factors[2]];
        let denom=q.iter().sum::<i64>();if denom<=0{continue;}
        let u=(q[0]*p[0].u+q[1]*p[1].u+q[2]*p[2].u)/denom;
        let v=(q[0]*p[0].v+q[1]*p[1].v+q[2]*p[2].v)/denom;
        // Camera-space depth in 1/256 units, rounded down. Smaller is nearer.
        let z=(area*prod*256/denom)as u16;
        let i=y*SIDE+x;
        if z<depth[i]{depth[i]=z;color[i]=tex[v as usize*SIDE+u as usize];}
    }}
}
pub fn vertices()->[Vertex;3]{
    [Vertex{x:-12,y:-12,z:16,u:0,v:0},Vertex{x:8,y:-24,z:32,u:16,v:0},Vertex{x:-12,y:4,z:16,u:0,v:16}]
}
pub fn expected(x:usize,y:usize)->u32{
    if x>=4&&y>=4&&x+y<=23{
        let dx=2*(x-4)+1;let dy=2*(y-4)+1;let d=64-dx;
        (16*dx/d)as u32|(((32*dy/d)as u32)<<8)|0x800000
    }else{0x201008}
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn projection_bounds_and_reversed_winding(){
        let v=vertices();assert!(valid(v));
        for z in [i16::MIN,0,15,65,i16::MAX]{
            let mut bad=v;bad[0].z=z;assert!(!valid(bad));
        }
        let mut bad=v;bad[0].x=17;assert!(!valid(bad));
        bad=v;bad[0].u=32;assert!(!valid(bad));
        assert!(!valid([v[0];3]));
        let tex=core::array::from_fn(|i|(i%32)as u32|(((i/32)as u32)<<8)|0x800000);
        let mut c=[0x201008;PIXELS];let mut d=[u16::MAX;PIXELS];
        raster(&mut c,&mut d,&tex,[v[2],v[1],v[0]]);
        for y in 0..SIDE{for x in 0..SIDE{assert_eq!(c[y*SIDE+x],expected(x,y));}}
        let saved=c;let z=d;
        let mut farther=v;for p in &mut farther{p.x*=2;p.y*=2;p.z*=2;}
        raster(&mut c,&mut d,&[0xff;PIXELS],farther);
        assert_eq!(c,saved);assert_eq!(d,z);
    }
}
