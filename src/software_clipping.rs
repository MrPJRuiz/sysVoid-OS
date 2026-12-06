//! Bounded camera-space polygon clipping and perspective texture rasterization.
use super::{PIXELS,SIDE,texture::Vertex};
const F:i64=65536;
const CAP:usize=12;
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
struct V{x:i64,y:i64,z:i64,u:i64,v:i64}
impl From<Vertex> for V{
    fn from(v:Vertex)->Self{Self{x:i64::from(v.x)*F,y:i64::from(v.y)*F,z:i64::from(v.z)*F,u:i64::from(v.u)*F,v:i64::from(v.v)*F}}
}
fn distance(v:V,plane:usize)->i64{
    match plane{0=>v.z-16*F,1=>64*F-v.z,2=>v.z+v.x,3=>v.z-v.x,4=>v.z+v.y,_=>v.z-v.y}
}
fn intersect(a:V,b:V,da:i64,db:i64,plane:usize)->V{
    // Symmetric interpolation of all attributes; snap the constrained
    // coordinate to the exact clipping plane after fixed-point rounding.
    let blend=|x:i64,y:i64|(y*da-x*db)/(da-db);
    let mut p=V{x:blend(a.x,b.x),y:blend(a.y,b.y),z:blend(a.z,b.z),u:blend(a.u,b.u),v:blend(a.v,b.v)};
    match plane{0=>p.z=16*F,1=>p.z=64*F,2=>p.x=-p.z,3=>p.x=p.z,4=>p.y=-p.z,_=>p.y=p.z}
    p
}
fn push(out:&mut[V;CAP],n:&mut usize,p:V)->Option<()>{
    if *n>0&&out[*n-1]==p{return Some(());}
    if *n==CAP{return None;}
    out[*n]=p;*n+=1;Some(())
}
fn clip(v:[Vertex;3])->Option<([V;CAP],usize)>{
    if v.iter().any(|p|!(-128..=128).contains(&p.x)||!(-128..=128).contains(&p.y)||!(-128..=128).contains(&p.z)||p.u>=32||p.v>=32){return None;}
    let mut poly=[V::default();CAP];for i in 0..3{poly[i]=v[i].into();}let mut n=3;
    for plane in 0..6{
        if n==0{break;}
        let mut next=[V::default();CAP];let mut count=0;
        let mut a=poly[n-1];let mut da=distance(a,plane);
        for &b in &poly[..n]{
            let db=distance(b,plane);
            if (da<0&&db>0)||(da>0&&db<0){push(&mut next,&mut count,intersect(a,b,da,db,plane))?;}
            if db>=0{push(&mut next,&mut count,b)?;}
            a=b;da=db;
        }
        if count>1&&next[0]==next[count-1]{count-=1;}
        poly=next;n=count;
    }
    // Rounding at a later plane must not push a coordinate outside an
    // earlier plane. Clamp only residual fixed-point error.
    for p in &mut poly[..n]{
        p.z=p.z.clamp(16*F,64*F);p.x=p.x.clamp(-p.z,p.z);p.y=p.y.clamp(-p.z,p.z);
        p.u=p.u.clamp(0,31*F);p.v=p.v.clamp(0,31*F);
    }
    Some((poly,n))
}
pub fn valid(v:[Vertex;3])->bool{clip(v).is_some()}
#[derive(Clone,Copy)]
struct P{x:i64,y:i64,z:i128,u:i128,v:i128}
fn project(p:V)->P{P{x:p.x*4096/p.z,y:p.y*4096/p.z,z:p.z as i128,u:p.u as i128,v:p.v as i128}}
fn edge(a:P,b:P,x:i64,y:i64)->i64{(b.x-a.x)*(y-a.y)-(b.y-a.y)*(x-a.x)}
fn draw(color:&mut[u32;PIXELS],depth:&mut[u16;PIXELS],tex:&[u32;PIXELS],p:[P;3]){
    let area=edge(p[0],p[1],p[2].x,p[2].y);
    if area==0{return;}let sign=area.signum();let area=area.abs()as i128;
    let prod=p[0].z*p[1].z*p[2].z;
    let factors=[p[1].z*p[2].z,p[0].z*p[2].z,p[0].z*p[1].z];
    for y in 0..SIDE{for x in 0..SIDE{
        let(px,py)=(x as i64*256+128-4096,y as i64*256+128-4096);
        let w=[edge(p[1],p[2],px,py)*sign,edge(p[2],p[0],px,py)*sign,edge(p[0],p[1],px,py)*sign];
        if w.iter().any(|&v|v<0){continue;}
        let q=core::array::from_fn::<i128,3,_>(|i|w[i]as i128*factors[i]);
        let d=q.iter().sum::<i128>();if d==0{continue;}
        let u=(q[0]*p[0].u+q[1]*p[1].u+q[2]*p[2].u)/(d*F as i128);
        let v=(q[0]*p[0].v+q[1]*p[1].v+q[2]*p[2].v)/(d*F as i128);
        let z=(area*prod*256/(d*F as i128))as u16;
        let i=y*SIDE+x;
        if z<depth[i]{depth[i]=z;color[i]=tex[v as usize*SIDE+u as usize];}
    }}
}
pub fn raster(color:&mut[u32;PIXELS],depth:&mut[u16;PIXELS],tex:&[u32;PIXELS],v:[Vertex;3]){
    let Some((p,n))=clip(v)else{return;};
    for i in 1..n.saturating_sub(1){draw(color,depth,tex,[project(p[0]),project(p[i]),project(p[i+1])]);}
}
pub fn vertices()->[Vertex;3]{
    [Vertex{x:-24,y:-12,z:16,u:0,v:0},Vertex{x:8,y:-12,z:16,u:16,v:0},Vertex{x:-24,y:20,z:16,u:0,v:16}]
}
pub fn expected(x:usize,y:usize)->u32{
    if y>=4&&x+y<=27{((x+8)/2)as u32|((((y-4)/2)as u32)<<8)|0x800000}else{0x201008}
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn all_six_planes_and_empty_geometry(){
        let inside=Vertex{x:0,y:0,z:32,u:8,v:8};
        let b=Vertex{x:8,y:8,..inside};
        for (x,y,z) in [(0,-8,0),(0,-8,100),(-80,-8,32),(80,-8,32),(0,-80,32),(0,80,32)]{
            let a=Vertex{x,y,z,u:16,v:0};
            let(p,n)=clip([a,inside,b]).unwrap();assert!(n>=3);
            assert!(p[..n].iter().all(|&v|(0..6).all(|plane|distance(v,plane)>=0)));
        }
        let out=Vertex{x:100,y:0,z:32,..inside};
        assert_eq!(clip([out,Vertex{y:8,..out},Vertex{x:110,..out}]).unwrap().1,0);
        assert!(!valid([Vertex{x:129,..inside},inside,b]));
        assert!(!valid([Vertex{u:32,..inside},inside,b]));
    }
    #[test]fn clipped_image_and_reversed_winding(){
        let tex=core::array::from_fn(|i|(i%32)as u32|(((i/32)as u32)<<8)|0x800000);
        let v=vertices();
        for order in [v,[v[2],v[1],v[0]]]{
            let mut c=[0x201008;PIXELS];let mut d=[u16::MAX;PIXELS];
            raster(&mut c,&mut d,&tex,order);
            for y in 0..SIDE{for x in 0..SIDE{assert_eq!(c[y*SIDE+x],expected(x,y),"{x},{y}");}}
            let old=c;let old_depth=d;
            let far=v.map(|p|Vertex{x:p.x*2,y:p.y*2,z:p.z*2,..p});
            raster(&mut c,&mut d,&[0xff;PIXELS],far);
            assert_eq!(c,old);assert_eq!(d,old_depth);
        }
    }
}
