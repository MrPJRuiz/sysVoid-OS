//! Initial bounded User32 window model. No desktop compositor or callbacks.
use crate::file_calls::UserMemory;
type Result<T>=core::result::Result<T,u32>;
const MAX:usize=4;
const TITLE:usize=96;
const TAG:u64=0x5357_0000_0000_0000;
#[derive(Clone,Copy)]
struct Window {title:[u16;TITLE],len:usize,x:u32,y:u32,width:u32,height:u32,visible:bool}
#[derive(Clone,Copy)]
struct Slot {generation:u16,window:Option<Window>}
const QUEUE:usize=16;
const WM_QUIT:u32=0x12;
#[derive(Clone,Copy)]
struct Message{hwnd:u64,id:u32,wparam:u64,lparam:u64}
impl Message{
    const EMPTY:Self=Self{hwnd:0,id:0,wparam:0,lparam:0};
    fn encode(self)->[u8;48]{
        let mut raw=[0;48];
        raw[..8].copy_from_slice(&self.hwnd.to_le_bytes());
        raw[8..12].copy_from_slice(&self.id.to_le_bytes());
        raw[16..24].copy_from_slice(&self.wparam.to_le_bytes());
        raw[24..32].copy_from_slice(&self.lparam.to_le_bytes());
        // Timestamp and cursor coordinates remain zero in this experiment.
        raw
    }
}
pub struct Windows {owner:u32,slots:[Slot;MAX],queue:[Message;QUEUE],count:usize,quit:Option<u32>}
fn wide(mem:&impl UserMemory,ptr:u64,out:&mut [u16])->Result<usize>{
    if ptr==0{return Err(998);}
    for (i,u) in out.iter_mut().enumerate(){
        let mut raw=[0;2];
        if !mem.copy_in(ptr.checked_add((i*2)as u64).ok_or(998u32)?,&mut raw){return Err(998);}
        *u=u16::from_le_bytes(raw);
        if *u==0{
            if core::char::decode_utf16(out[..i].iter().copied()).any(|r|r.is_err()){return Err(87);}
            return Ok(i);
        }
    }
    Err(87)
}
impl Windows {
    pub fn new(owner:u32)->Self{Self{owner,slots:[Slot{generation:0,window:None};MAX],queue:[Message::EMPTY;QUEUE],count:0,quit:None}}
    fn token(&self,index:usize)->u64{TAG|(u64::from(self.owner)<<16)|(u64::from(self.slots[index].generation)<<3)|(index as u64+1)}
    fn index(&self,handle:u64)->Result<usize>{
        let i=((handle&7)as usize).checked_sub(1).ok_or(1400u32)?;
        if i>=MAX || self.slots[i].window.is_none() || self.token(i)!=handle{return Err(1400);}
        Ok(i)
    }
    fn create(&mut self,title:&[u16],width:u32,height:u32,visible:bool)->Result<u64>{
        if title.len()>=TITLE || title.contains(&0) || core::char::decode_utf16(title.iter().copied()).any(|r|r.is_err())
            || !(1..=1920).contains(&width) || !(1..=1080).contains(&height){return Err(87);}
        let i=self.slots.iter().position(|s|s.window.is_none() && s.generation<8191).ok_or(8u32)?;
        let mut text=[0;TITLE];text[..title.len()].copy_from_slice(title);
        self.slots[i].generation+=1;
        self.slots[i].window=Some(Window{title:text,len:title.len(),x:0,y:0,width,height,visible});
        Ok(self.token(i))
    }
    fn window(&self,handle:u64)->Result<&Window>{Ok(self.slots[self.index(handle)?].window.as_ref().unwrap())}
    fn window_mut(&mut self,handle:u64)->Result<&mut Window>{
        let i=self.index(handle)?;Ok(self.slots[i].window.as_mut().unwrap())
    }
    fn remove_message(&mut self,index:usize){
        self.queue.copy_within(index+1..self.count,index);
        self.count-=1;
        self.queue[self.count]=Message::EMPTY;
    }
    fn destroy(&mut self,handle:u64)->Result<u64>{
        let i=self.index(handle)?;
        self.slots[i].window=None;
        let mut index=0;
        while index<self.count{
            if self.queue[index].hwnd==handle{self.remove_message(index);}else{index+=1;}
        }
        Ok(1)
    }
    fn post(&mut self,hwnd:u64,id:u32,wparam:u64,lparam:u64)->Result<u64>{
        self.index(hwnd)?;
        // No system, input, pointer-bearing or foreign-process messages.
        if !(0x8000..=0xbfff).contains(&id){return Err(50);}
        if self.count==QUEUE{return Err(1816);}
        self.queue[self.count]=Message{hwnd,id,wparam,lparam};
        self.count+=1;
        Ok(1)
    }
    fn peek(&mut self,mem:&mut impl UserMemory,args:[u64;5])->Result<u64>{
        let [out,hwnd,first,last,tail]=args;
        let mut flags=[0;8];
        if !mem.copy_in(tail,&mut flags){return Err(998);}
        let remove=u64::from_le_bytes(flags) as u32;
        if !matches!(remove,0|1){return Err(87);}
        if hwnd!=0 && hwnd!=u64::MAX{self.index(hwnd)?;}
        let (first,last)=(first as u32,last as u32);
        if first>last || last>0xffff{return Err(87);}
        let index=self.queue[..self.count].iter().position(|m|
            hwnd!=u64::MAX && (hwnd==0||m.hwnd==hwnd)
            && ((first==0&&last==0)||(first..=last).contains(&m.id)));
        let (message,is_quit)=if let Some(i)=index{(self.queue[i],false)}
            else if let Some(code)=self.quit.filter(|_|hwnd==0||hwnd==u64::MAX){
                (Message{hwnd:0,id:WM_QUIT,wparam:u64::from(code),lparam:0},true)
            }else{return Ok(0);};
        // A failed guest write leaves the queue and quit state unchanged.
        if out==0||!mem.copy_out(out,&message.encode()){return Err(998);}
        if remove==1{
            if is_quit{self.quit=None;}else{self.remove_message(index.unwrap());}
        }
        Ok(1)
    }
    pub fn clear(&mut self){
        for slot in &mut self.slots{slot.window=None;}
        self.queue.fill(Message::EMPTY);self.count=0;self.quit=None;
    }
    pub fn empty(&self)->bool{self.slots.iter().all(|s|s.window.is_none())&&self.count==0&&self.quit.is_none()}
    #[cfg(feature = "win32-present-self-test")]
    pub fn view(&self,handle:u64)->Result<(usize,usize,usize,usize,bool)>{
        let w=self.window(handle)?;
        Ok((w.x as usize,w.y as usize,w.width as usize,w.height as usize,w.visible))
    }
    pub fn call(&mut self,mem:&mut impl UserMemory,op:u64,args:[u64;5])->Result<u64>{
        let [a,b,c,d,tail]=args;
        match op{
            61=>{
                // CreateWindowExW: predefined STATIC class, no parent/menu,
                // instance/creation parameter, custom class or guest callback.
                if a as u32!=0 || !matches!(d as u32,0x80000000|0x90000000){return Err(87);}
                let mut class=[0;16];let n=wide(mem,b,&mut class)?;
                if n!=6 || !class[..n].iter().zip(b"STATIC").all(|(&u,&v)|u<=127&&(u as u8).eq_ignore_ascii_case(&v)){return Err(1407);}
                let mut raw=[0;64];if !mem.copy_in(tail,&mut raw){return Err(998);}
                let q=|i:usize|u64::from_le_bytes(raw[i*8..i*8+8].try_into().unwrap());
                if q(4)!=0||q(5)!=0||q(6)!=0||q(7)!=0 || q(0)as u32>1919 || q(1)as u32>1079{return Err(87);}
                let mut title=[0;TITLE];let n=if c==0{0}else{wide(mem,c,&mut title)?};
                let handle=self.create(&title[..n],q(2)as u32,q(3)as u32,d as u32==0x90000000)?;
                let w=self.window_mut(handle)?;w.x=q(0)as u32;w.y=q(1)as u32;Ok(handle)
            }
            62=>self.destroy(a),
            63=>Ok(u64::from(self.index(a).is_ok())),
            64=>{
                self.index(a)?;
                let mut title=[0;TITLE];let n=wide(mem,b,&mut title)?;
                let w=self.window_mut(a)?;w.title=title;w.len=n;Ok(1)
            }
            65=>{
                let w=self.window(a)?;
                let cap=c as u32 as i32;
                if cap<=0{return Err(87);}
                let mut n=w.len.min(cap as usize-1);
                // Do not split a surrogate pair when truncating.
                if n!=0 && n<w.len && (0xd800..=0xdbff).contains(&w.title[n-1]){n-=1;}
                let mut raw=[0;TITLE*2];
                for (i,&u) in w.title[..n].iter().enumerate(){raw[i*2..i*2+2].copy_from_slice(&u.to_le_bytes());}
                if b==0||!mem.copy_out(b,&raw[..(n+1)*2]){return Err(998);}
                Ok(n as u64)
            }
            66=>{
                let w=self.window(a)?;let mut rect=[0;16];
                rect[8..12].copy_from_slice(&w.width.to_le_bytes());rect[12..16].copy_from_slice(&w.height.to_le_bytes());
                if b==0||!mem.copy_out(b,&rect){return Err(998);}
                Ok(1)
            }
            67=>{
                if !matches!(b as u32,0|5){return Err(87);}
                let w=self.window_mut(a)?;let old=w.visible;w.visible=b as u32==5;Ok(u64::from(old))
            }
            68=>Ok(u64::from(self.window(a)?.visible)),
            77=>self.post(a,b as u32,c,d),
            78=>self.peek(mem,args),
            79=>{self.quit=Some(a as u32);Ok(0)},
            _=>Err(87),
        }
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    struct Memory([u8;256]);
    impl UserMemory for Memory{
        fn validate(&self,a:u64,n:usize,_:bool)->bool{a>=16&&a.checked_add(n as u64).is_some_and(|e|e<=256)}
        fn copy_in(&self,a:u64,out:&mut [u8])->bool{if !self.validate(a,out.len(),false){return false;}out.copy_from_slice(&self.0[a as usize..a as usize+out.len()]);true}
        fn copy_out(&mut self,a:u64,bytes:&[u8])->bool{if !self.validate(a,bytes.len(),true){return false;}self.0[a as usize..a as usize+bytes.len()].copy_from_slice(bytes);true}
    }
    #[test]
    fn queue_filtering_capacity_and_failed_copy_are_transactional(){
        let mut a=Windows::new(1);let mut b=Windows::new(2);let mut m=Memory([0;256]);
        let h=a.create(&[],20,20,false).unwrap();
        let h2=a.create(&[],20,20,false).unwrap();
        let foreign=b.create(&[],20,20,false).unwrap();
        assert_eq!(a.post(foreign,0x8001,1,2),Err(1400));
        assert_eq!(a.post(h,0x100,1,2),Err(50));
        a.post(h,0x8001,1,2).unwrap();
        a.post(h2,0x8002,3,4).unwrap();
        m.copy_out(16,&1u64.to_le_bytes());
        assert_eq!(a.peek(&mut m,[250,0,0,0,16]),Err(998));
        assert_eq!(a.count,2);
        assert_eq!(a.peek(&mut m,[32,0,0x8002,0x8002,16]),Ok(1));
        assert_eq!(&m.0[32..40],&h2.to_le_bytes());
        assert_eq!(&m.0[40..44],&0x8002u32.to_le_bytes());
        assert_eq!(&m.0[48..56],&3u64.to_le_bytes());
        assert_eq!(a.count,1);
        m.copy_out(16,&0u64.to_le_bytes());
        assert_eq!(a.peek(&mut m,[32,h,0,0,16]),Ok(1));
        assert_eq!(a.count,1);
        for _ in 1..QUEUE{a.post(h,0x8001,1,2).unwrap();}
        assert_eq!(a.post(h,0x8001,1,2),Err(1816));
        a.call(&mut m,79,[42,0,0,0,0]).unwrap();
        a.destroy(h).unwrap();
        assert_eq!(a.count,0);
        m.copy_out(16,&1u64.to_le_bytes());
        assert_eq!(a.peek(&mut m,[32,0,0x8002,0x8002,16]),Ok(1));
        assert_eq!(&m.0[40..44],&WM_QUIT.to_le_bytes());
        assert_eq!(&m.0[48..56],&42u64.to_le_bytes());
        assert_eq!(a.peek(&mut m,[32,0,0,0,16]),Ok(0));
        a.clear();assert!(a.empty());
    }
    #[test]
    fn owner_generation_and_bounded_window_lifecycle(){
        let mut a=Windows::new(0x4c01);let mut b=Windows::new(0x4c02);let mut m=Memory([0;256]);
        let h=a.create(&[65,66],320,200,false).unwrap();
        let other=b.create(&[67],640,480,true).unwrap();
        assert_ne!(h,other);assert_eq!(a.call(&mut m,63,[other,0,0,0,0]),Ok(0));
        assert_eq!(a.call(&mut m,62,[other,0,0,0,0]),Err(1400));
        assert_eq!(a.call(&mut m,67,[h,5,0,0,0]),Ok(0));
        assert_eq!(a.call(&mut m,68,[h,0,0,0,0]),Ok(1));
        assert_eq!(a.call(&mut m,66,[h,250,0,0,0]),Err(998));
        assert_eq!(a.call(&mut m,66,[h,32,0,0,0]),Ok(1));
        assert_eq!(&m.0[40..44],&320u32.to_le_bytes());
        assert_eq!(a.call(&mut m,65,[h,64,2,0,0]),Ok(1));
        assert_eq!(&m.0[64..68],&[65,0,0,0]);
        assert_eq!(a.call(&mut m,64,[h,1,0,0,0]),Err(998));
        assert_eq!(a.window(h).unwrap().len,2);
        assert_eq!(a.call(&mut m,62,[h,0,0,0,0]),Ok(1));
        let fresh=a.create(&[],1,1,false).unwrap();assert_ne!(fresh,h);
        assert_eq!(a.call(&mut m,63,[h,0,0,0,0]),Ok(0));
        for _ in 1..MAX{a.create(&[],1,1,false).unwrap();}
        assert_eq!(a.create(&[],1,1,false),Err(8));
        a.clear();assert!(a.empty());assert!(!b.empty());
    }
}
