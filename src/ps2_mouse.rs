//! Bounded PS/2 relative mouse packet decoder and pointer state.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Packet{pub dx:i16,pub dy:i16,pub buttons:u8}
#[derive(Default)]
pub struct Decoder{bytes:[u8;3],count:usize}
impl Decoder{
    pub fn reset(&mut self){self.count=0;}
    pub fn feed(&mut self,b:u8)->Option<Packet>{
        if self.count==0&&b&8==0{return None;}
        self.bytes[self.count]=b;self.count+=1;
        if self.count!=3{return None;}
        self.count=0;
        let [flags,x,y]=self.bytes;
        if flags&0xc0!=0{return None;}
        let dx=i16::from(x)-if flags&0x10!=0{256}else{0};
        let dy=i16::from(y)-if flags&0x20!=0{256}else{0};
        Some(Packet{dx,dy:-dy,buttons:flags&7})
    }
}
pub struct Pointer{x:u32,y:u32,width:u32,height:u32,buttons:u8}
impl Pointer{
    pub fn new(width:u32,height:u32,x:u32,y:u32)->Option<Self>{
        if width==0||height==0||x>=width||y>=height{return None;}
        Some(Self{x,y,width,height,buttons:0})
    }
    pub fn update(&mut self,p:Packet)->Option<(u32,u32)>{
        self.x=self.x.saturating_add_signed(i32::from(p.dx)).min(self.width-1);
        self.y=self.y.saturating_add_signed(i32::from(p.dy)).min(self.height-1);
        let pressed=p.buttons&1!=0&&self.buttons&1==0;
        self.buttons=p.buttons;
        pressed.then_some((self.x,self.y))
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn packet_sync_sign_overflow_and_button_edges(){
        let mut d=Decoder::default();
        assert_eq!(d.feed(0),None);
        assert_eq!(d.feed(0x29),None);assert_eq!(d.feed(8),None);
        let p=d.feed(250).unwrap();assert_eq!(p,Packet{dx:8,dy:6,buttons:1});
        let mut pointer=Pointer::new(1920,1080,100,100).unwrap();
        assert_eq!(pointer.update(p),Some((108,106)));
        assert_eq!(pointer.update(p),None);
        for b in [0xc8,0,0]{assert_eq!(d.feed(b),None);}
        for b in [0x08,0]{assert_eq!(d.feed(b),None);}
        assert_eq!(pointer.update(d.feed(0).unwrap()),None);
        for b in [0x19,255]{assert_eq!(d.feed(b),None);}
        assert_eq!(pointer.update(d.feed(0).unwrap()),Some((115,112)));
        assert_eq!(pointer.update(Packet{dx:0,dy:0,buttons:0}),None);
        assert_eq!(pointer.update(Packet{dx:-32768,dy:32767,buttons:1}),Some((0,1079)));
    }
}
