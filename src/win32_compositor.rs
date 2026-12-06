//! Trusted two-client compositor experiment. No guest pointers or shared surfaces.
pub const X:usize=192;
pub const Y:usize=192;
pub const SIZE:usize=40;
pub const BACKGROUND:u32=0x302820;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Layer{pub owner:u64,pub hwnd:u64,pub x:usize,pub y:usize,pub w:usize,pub h:usize}
impl Layer{
    fn valid(self)->bool{
        self.owner!=0&&self.hwnd!=0&&self.x>=X&&self.y>=Y&&self.w>0&&self.h>0
            && self.w<=64&&self.h<=64
            && self.x.checked_add(self.w).is_some_and(|e|e<=X+SIZE)
            && self.y.checked_add(self.h).is_some_and(|e|e<=Y+SIZE)
    }
    fn hit(self,x:usize,y:usize)->bool{x>=self.x&&y>=self.y&&x-self.x<self.w&&y-self.y<self.h}
}
pub struct Scene{layers:[Layer;2],order:[usize;2],focus:Option<usize>}
impl Scene{
    pub fn new(layers:[Layer;2])->Option<Self>{
        if !layers.iter().all(|l|l.valid())||layers[0].owner==layers[1].owner||layers[0].hwnd==layers[1].hwnd{return None;}
        Some(Self{layers,order:[0,1],focus:None})
    }
    pub fn focus(&self)->Option<Layer>{self.focus.map(|i|self.layers[i])}
    pub fn click(&mut self,x:usize,y:usize,deliver:impl FnOnce(Layer)->bool)->Option<Layer>{
        let i=self.order.iter().rev().copied().find(|&i|self.layers[i].hit(x,y))?;
        let layer=self.layers[i];
        // Do not raise/focus a window when its recipient rejects delivery.
        if !deliver(layer){return None;}
        self.order=[1-i,i];self.focus=Some(i);Some(layer)
    }
    pub fn sample(&self,x:usize,y:usize,surfaces:[&[u32];2])->Option<u32>{
        if !(X..X+SIZE).contains(&x)||!(Y..Y+SIZE).contains(&y)||surfaces.iter().any(|p|p.len()!=4096){return None;}
        for &i in self.order.iter().rev(){
            let l=self.layers[i];
            if l.hit(x,y){
                let value=surfaces[i][(y-l.y)*64+x-l.x];
                return (value<=0xffffff).then_some(value);
            }
        }
        Some(BACKGROUND)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn cross_owner_overlap_focus_and_rejected_delivery(){
        let a=Layer{owner:1,hwnd:11,x:200,y:200,w:16,h:16};
        let b=Layer{owner:2,hwnd:22,x:208,y:208,w:16,h:16};
        let mut s=Scene::new([a,b]).unwrap();
        let red=[0xff;4096];let blue=[0xff0000;4096];let p=[&red[..],&blue[..]];
        assert_eq!(s.sample(210,210,p),Some(0xff0000));
        assert_eq!(s.click(210,210,|l|l==b),Some(b));
        assert_eq!(s.focus(),Some(b));
        assert_eq!(s.click(201,201,|_|false),None);
        assert_eq!(s.focus(),Some(b));
        assert_eq!(s.sample(210,210,p),Some(0xff0000));
        assert_eq!(s.click(201,201,|l|l==a),Some(a));
        assert_eq!(s.focus(),Some(a));
        assert_eq!(s.sample(210,210,p),Some(0xff));
        assert_eq!(s.sample(223,223,p),Some(0xff0000));
        assert_eq!(s.sample(192,192,p),Some(BACKGROUND));
        assert_eq!(s.sample(210,210,[&red[..1],&blue]),None);
        assert!(Scene::new([a,a]).is_none());
        assert!(Scene::new([a,Layer{x:usize::MAX,..b}]).is_none());
    }
}
