//! Bounded memory-only GDI subset. No physical display or device access.
use crate::file_calls::UserMemory;
type Result<T>=core::result::Result<T,u32>;
const TAG:u64=0x5347_0000_0000_0000;
const SIZE:usize=64;
const PIXELS:usize=SIZE*SIZE;
const N:usize=2;
const SRCCOPY:u32=0x00cc0020;
#[derive(Clone,Copy)]
struct Bitmap {width:usize,height:usize,pixels:[u32;PIXELS],selected:Option<usize>}
#[derive(Clone,Copy)]
struct Dc {bitmap:Option<usize>,stock:u32}
#[derive(Clone,Copy)]
struct Slot<T:Copy>{generation:u16,object:Option<T>}
impl<T:Copy> Slot<T>{const EMPTY:Self=Self{generation:0,object:None};}
struct Surface{hwnd:u64,width:usize,height:usize,pixels:[u32;PIXELS],leased:bool}
pub struct Graphics{owner:u32,dcs:[Slot<Dc>;N],bitmaps:[Slot<Bitmap>;N],surface:Option<Surface>,lease_generation:u16}
impl Graphics{
    pub fn new(owner:u32)->Self{Self{owner,dcs:[Slot::EMPTY;N],bitmaps:[Slot::EMPTY;N],surface:None,lease_generation:0}}
    fn token(&self,kind:u64,index:usize,generation:u16)->u64{
        TAG|(u64::from(self.owner)<<16)|(u64::from(generation)<<4)|(kind<<2)|(index as u64+1)
    }
    fn find<T:Copy>(&self,slots:&[Slot<T>;N],handle:u64,kind:u64)->Result<usize>{
        let i=((handle&3)as usize).checked_sub(1).ok_or(6u32)?;
        if i>=N||slots[i].object.is_none()||handle!=self.token(kind,i,slots[i].generation){return Err(6);}
        Ok(i)
    }
    fn dc(&self,h:u64)->Result<usize>{
        if self.surface.as_ref().is_some_and(|s|s.leased) && h==self.token(3,0,self.lease_generation){return Ok(N);}
        self.find(&self.dcs,h,0)
    }
    #[cfg(feature = "win32-present-self-test")]
    pub fn get_dc(&mut self,hwnd:u64,width:usize,height:usize)->Result<u64>{
        if !(1..=SIZE).contains(&width)||!(1..=SIZE).contains(&height){return Err(87);}
        if self.surface.as_ref().is_some_and(|s|s.hwnd!=hwnd||s.leased){return Err(170);}
        if self.lease_generation==4095{return Err(8);}
        if self.surface.is_none(){self.surface=Some(Surface{hwnd,width,height,pixels:[0;PIXELS],leased:false});}
        self.lease_generation+=1;
        self.surface.as_mut().unwrap().leased=true;
        Ok(self.token(3,0,self.lease_generation))
    }
    #[cfg(feature = "win32-present-self-test")]
    pub fn release_dc(&mut self,hwnd:u64,handle:u64)->Result<u64>{
        if self.dc(handle)?!=N{return Err(6);}
        let surface=self.surface.as_mut().unwrap();
        if surface.hwnd!=hwnd{return Err(1400);}
        surface.leased=false;Ok(1)
    }
    #[cfg(feature = "win32-present-self-test")]
    pub fn detach(&mut self,hwnd:u64){if self.surface.as_ref().is_some_and(|s|s.hwnd==hwnd){self.surface=None;}}
    #[cfg(feature = "win32-present-self-test")]
    pub fn present(&self)->Option<(u64,usize,usize,&[u32])>{
        let s=self.surface.as_ref().filter(|s|!s.leased)?;
        Some((s.hwnd,s.width,s.height,&s.pixels))
    }
    fn bitmap(&self,h:u64)->Result<usize>{self.find(&self.bitmaps,h,1)}
    fn stock(&self,i:usize)->u64{self.token(2,i,self.dcs[i].generation)}
    fn next<T:Copy>(slots:&[Slot<T>;N])->Result<usize>{
        slots.iter().position(|s|s.object.is_none()&&s.generation<4095).ok_or(8)
    }
    fn create_dc(&mut self,source:u64)->Result<u64>{
        if source!=0{self.dc(source)?;}
        let i=Self::next(&self.dcs)?;
        self.dcs[i].generation+=1;self.dcs[i].object=Some(Dc{bitmap:None,stock:0});
        Ok(self.token(0,i,self.dcs[i].generation))
    }
    fn create_bitmap(&mut self,dc:u64,width:u64,height:u64)->Result<u64>{
        self.dc(dc)?;
        let(w,h)=(width as u32 as usize,height as u32 as usize);
        if !(1..=SIZE).contains(&w)||!(1..=SIZE).contains(&h){return Err(87);}
        let i=Self::next(&self.bitmaps)?;
        self.bitmaps[i].generation+=1;
        self.bitmaps[i].object=Some(Bitmap{width:w,height:h,pixels:[0;PIXELS],selected:None});
        Ok(self.token(1,i,self.bitmaps[i].generation))
    }
    fn select(&mut self,handle:u64,object:u64)->Result<u64>{
        let d=self.dc(handle)?;
        if d==N{return Err(50);}
        let current=self.dcs[d].object.unwrap().bitmap;
        let next=if object==self.stock(d){None}else{Some(self.bitmap(object)?)};
        if let Some(i)=next{
            if self.bitmaps[i].object.as_ref().unwrap().selected.is_some_and(|s|s!=d){return Err(170);}
        }
        let previous=current.map_or_else(||self.stock(d),|i|self.token(1,i,self.bitmaps[i].generation));
        if let Some(i)=current{self.bitmaps[i].object.as_mut().unwrap().selected=None;}
        if let Some(i)=next{self.bitmaps[i].object.as_mut().unwrap().selected=Some(d);}
        self.dcs[d].object.as_mut().unwrap().bitmap=next;
        Ok(previous)
    }
    fn pixel(&self,d:usize,x:usize,y:usize)->Result<u32>{
        if d==N{
            let s=self.surface.as_ref().unwrap();
            if x>=s.width||y>=s.height{return Err(87);}
            return Ok(s.pixels[y*SIZE+x]);
        }
        let dc=self.dcs[d].object.as_ref().unwrap();
        if let Some(i)=dc.bitmap{
            let b=self.bitmaps[i].object.as_ref().unwrap();
            if x>=b.width||y>=b.height{return Err(87);}
            Ok(b.pixels[y*SIZE+x])
        }else if x==0&&y==0{Ok(dc.stock)}else{Err(87)}
    }
    fn set_pixel(&mut self,d:usize,x:usize,y:usize,color:u32)->Result<u64>{
        if color>0xffffff{return Err(87);}
        if d==N{
            let s=self.surface.as_mut().unwrap();
            if x>=s.width||y>=s.height{return Err(87);}
            s.pixels[y*SIZE+x]=color;return Ok(u64::from(color));
        }
        let dc=self.dcs[d].object.as_mut().unwrap();
        if let Some(i)=dc.bitmap{
            let b=self.bitmaps[i].object.as_mut().unwrap();
            if x>=b.width||y>=b.height{return Err(87);}
            b.pixels[y*SIZE+x]=color;
        }else if x==0&&y==0{dc.stock=color;}else{return Err(87);}
        Ok(u64::from(color))
    }
    fn dimensions(&self,d:usize)->(usize,usize){
        if d==N{let s=self.surface.as_ref().unwrap();return(s.width,s.height);}
        self.dcs[d].object.unwrap().bitmap.map_or((1,1),|i|{
            let b=self.bitmaps[i].object.as_ref().unwrap();(b.width,b.height)
        })
    }
    fn blit(&mut self,mem:&impl UserMemory,args:[u64;5])->Result<u64>{
        let [dest,x,y,w,tail]=args;
        let mut raw=[0;40];if !mem.copy_in(tail,&mut raw){return Err(998);}
        let q=|i:usize|u64::from_le_bytes(raw[i*8..i*8+8].try_into().unwrap());
        let d=self.dc(dest)?;let s=self.dc(q(1))?;
        let (x,y,w,h,sx,sy)=(x as u32 as usize,y as u32 as usize,w as u32 as usize,q(0)as u32 as usize,q(2)as u32 as usize,q(3)as u32 as usize);
        if q(4)as u32!=SRCCOPY||w==0||h==0{return Err(87);}
        for (dc,x,y) in [(d,x,y),(s,sx,sy)]{
            let (dw,dh)=self.dimensions(dc);
            if x.checked_add(w).is_none_or(|n|n>dw)||y.checked_add(h).is_none_or(|n|n>dh){return Err(87);}
        }
        // Snapshot before writing, including overlapping self-blits.
        let mut pixels=[0;PIXELS];
        for row in 0..h{for col in 0..w{pixels[row*SIZE+col]=self.pixel(s,sx+col,sy+row)?;}}
        for row in 0..h{for col in 0..w{self.set_pixel(d,x+col,y+row,pixels[row*SIZE+col])?;}}
        Ok(1)
    }
    pub fn clear(&mut self){
        self.surface=None;
        for slot in &mut self.dcs{slot.object=None;}
        for slot in &mut self.bitmaps{slot.object=None;}
    }
    pub fn empty(&self)->bool{self.dcs.iter().all(|s|s.object.is_none())&&self.bitmaps.iter().all(|s|s.object.is_none())&&self.surface.is_none()}
    pub fn call(&mut self,mem:&impl UserMemory,op:u64,args:[u64;5])->Result<u64>{
        let [a,b,c,d,_]=args;
        match op{
            69=>self.create_dc(a),
            70=>self.create_bitmap(a,b,c),
            71=>self.select(a,b),
            72=>{let dc=self.dc(a)?;self.set_pixel(dc,b as u32 as usize,c as u32 as usize,d as u32)}
            73=>Ok(u64::from(self.pixel(self.dc(a)?,b as u32 as usize,c as u32 as usize)?)),
            74=>self.blit(mem,args),
            75=>{let i=self.bitmap(a)?;if self.bitmaps[i].object.as_ref().unwrap().selected.is_some(){return Err(170);}self.bitmaps[i].object=None;Ok(1)}
            76=>{let i=self.dc(a)?;if i==N{return Err(50);}if let Some(b)=self.dcs[i].object.unwrap().bitmap{self.bitmaps[b].object.as_mut().unwrap().selected=None;}self.dcs[i].object=None;Ok(1)}
            _=>Err(87),
        }
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    struct Mem([u8;128]);
    impl UserMemory for Mem{
        fn validate(&self,a:u64,n:usize,_:bool)->bool{a>=16&&a.checked_add(n as u64).is_some_and(|e|e<=128)}
        fn copy_in(&self,a:u64,out:&mut[u8])->bool{if !self.validate(a,out.len(),false){return false;}out.copy_from_slice(&self.0[a as usize..a as usize+out.len()]);true}
        fn copy_out(&mut self,a:u64,bytes:&[u8])->bool{if !self.validate(a,bytes.len(),true){return false;}self.0[a as usize..a as usize+bytes.len()].copy_from_slice(bytes);true}
    }
    #[test]
    fn selection_lifetime_and_overlap(){
        let mut g=Graphics::new(1);let mut peer=Graphics::new(2);let mut m=Mem([0;128]);
        let d=g.create_dc(0).unwrap();let s=g.create_dc(0).unwrap();
        let b=g.create_bitmap(d,4,4).unwrap();
        let stock=g.select(d,b).unwrap();
        assert_eq!(g.select(s,b),Err(170));
        assert_eq!(g.call(&m,75,[b,0,0,0,0]),Err(170));
        assert_eq!(peer.call(&m,73,[d,0,0,0,0]),Err(6));
        g.set_pixel(0,0,0,1).unwrap();g.set_pixel(0,1,0,2).unwrap();
        for (i,q) in [1,d,0,0,u64::from(SRCCOPY)].into_iter().enumerate(){m.copy_out(16+8*i as u64,&q.to_le_bytes());}
        assert_eq!(g.call(&m,74,[d,1,0,2,16]),Ok(1));
        assert_eq!(g.pixel(0,1,0),Ok(1));assert_eq!(g.pixel(0,2,0),Ok(2));
        assert_eq!(g.call(&m,74,[d,3,0,2,16]),Err(87));
        assert_eq!(g.pixel(0,3,0),Ok(0));
        assert_eq!(g.select(d,stock),Ok(b));
        assert_eq!(g.call(&m,75,[b,0,0,0,0]),Ok(1));
        assert_ne!(g.create_bitmap(d,4,4).unwrap(),b);
        assert_eq!(g.call(&m,75,[b,0,0,0,0]),Err(6));
        g.clear();assert!(g.empty());
    }
}
