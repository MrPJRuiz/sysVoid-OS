//! Initial bounded User32 window model. No desktop compositor or callbacks.
use crate::file_calls::UserMemory;
type Result<T>=core::result::Result<T,u32>;
const MAX:usize=4;
const TITLE:usize=96;
const TAG:u64=0x5357_0000_0000_0000;
#[derive(Clone,Copy)]
struct Window {title:[u16;TITLE],len:usize,x:u32,y:u32,width:u32,height:u32,visible:bool,proc:u64,order:u64}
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
#[derive(Clone,Copy)]
struct Class {name:[u16;32],len:usize,proc:u64}
pub struct Windows {owner:u32,slots:[Slot;MAX],queue:[Message;QUEUE],count:usize,quit:Option<u32>,class:Option<Class>,code:Option<(u64,u64)>,focus:Option<u64>,order:u64}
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
    pub fn new(owner:u32)->Self{Self{owner,slots:[Slot{generation:0,window:None};MAX],queue:[Message::EMPTY;QUEUE],count:0,quit:None,class:None,code:None,focus:None,order:0}}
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
        self.order=self.order.checked_add(1).ok_or(8u32)?;
        self.slots[i].generation+=1;
        self.slots[i].window=Some(Window{title:text,len:title.len(),x:0,y:0,width,height,visible,proc:0,order:self.order});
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
        if self.focus==Some(handle){self.focus=None;}
        let mut index=0;
        while index<self.count{
            if self.queue[index].hwnd==handle{self.remove_message(index);}else{index+=1;}
        }
        Ok(1)
    }
    fn push(&mut self,hwnd:u64,id:u32,wparam:u64,lparam:u64)->Result<u64>{
        self.index(hwnd)?;
        if self.count==QUEUE{return Err(1816);}
        self.queue[self.count]=Message{hwnd,id,wparam,lparam};
        self.count+=1;
        Ok(1)
    }
    // Only trusted loader code configures the immutable executable extent.
    pub fn enable_callbacks(&mut self,start:u64,end:u64)->Result<()>{
        if start==0||end<=start||self.code.is_some(){return Err(87);}
        self.code=Some((start,end));Ok(())
    }
    fn executable(&self,p:u64)->bool{self.code.is_some_and(|(a,b)|a<=p&&p<b)}
    fn register(&mut self,mem:&impl UserMemory,ptr:u64)->Result<u64>{
        let mut raw=[0;72];
        if ptr==0||!mem.copy_in(ptr,&mut raw){return Err(998);}
        let q=|i:usize|u64::from_le_bytes(raw[i..i+8].try_into().unwrap());
        // WNDCLASSW: only class name and application procedure are supported.
        if q(0)as u32!=0||q(16)!=0||(24..64).step_by(8).any(|i|q(i)!=0){return Err(87);}
        let proc=q(8);
        if !self.executable(proc){return Err(998);}
        let mut name=[0;32];let len=wide(mem,q(64),&mut name)?;
        if len==0||name[..len].iter().any(|&u|u>127||!((u as u8).is_ascii_alphanumeric()||u==95)){return Err(87);}
        if self.class.is_some()||Self::same_class(&name[..len],&[83,84,65,84,73,67]){return Err(1410);}
        self.class=Some(Class{name,len,proc});Ok(0xc000)
    }
    fn same_class(a:&[u16],b:&[u16])->bool{
        a.len()==b.len()&&a.iter().zip(b).all(|(&x,&y)|x<=127&&y<=127&&(x as u8).eq_ignore_ascii_case(&(y as u8)))
    }
    fn allowed_message(id:u32)->bool{(0x8000..=0xbfff).contains(&id)||matches!(id,0x100|0x201)}
    fn dispatch(&self,mem:&mut impl UserMemory,ptr:u64,out:u64)->Result<u64>{
        let mut msg=[0;48];if ptr==0||!mem.copy_in(ptr,&mut msg){return Err(998);}
        let hwnd=u64::from_le_bytes(msg[..8].try_into().unwrap());
        let id=u32::from_le_bytes(msg[8..12].try_into().unwrap());
        if hwnd==0&&id==WM_QUIT{return Ok(0);}
        let window=self.window(hwnd)?;
        if !Self::allowed_message(id){return Err(50);}
        if window.proc==0{return Ok(0);}
        if !self.executable(window.proc){return Err(998);}
        let mut args=[0;32];args[..8].copy_from_slice(&msg[..8]);
        args[8..12].copy_from_slice(&msg[8..12]);args[16..].copy_from_slice(&msg[16..32]);
        let end=out.checked_add(32).ok_or(998u32)?;
        if out==0 || (out<ptr.checked_add(48).ok_or(998u32)?&&ptr<end)||!mem.copy_out(out,&args){return Err(998);}
        // The caller's USER-mode thunk invokes this pointer; never the kernel.
        Ok(window.proc)
    }
    pub fn focused_callback_window(&self)->Option<u64>{
        if let Some(h)=self.focus.filter(|&h|self.window(h).is_ok_and(|w|w.visible&&w.proc!=0)){return Some(h);}
        let mut visible=self.slots.iter().enumerate().filter(|(_,s)|s.window.is_some_and(|w|w.visible&&w.proc!=0));
        let (i,_)=visible.next()?;
        if visible.next().is_some(){return None;}
        Some(self.token(i))
    }
    /// Select the topmost visible callback window under a trusted click.
    /// Queue insertion must succeed before changing focus or stacking order.
    pub fn route_click(&mut self,x:u32,y:u32)->Result<Option<u64>>{
        let hit=self.slots.iter().enumerate().filter_map(|(i,s)|{
            let w=s.window.as_ref()?;
            (w.visible&&x>=w.x&&y>=w.y&&x-w.x<w.width&&y-w.y<w.height).then_some((i,w.order,w.proc))
        }).max_by_key(|&(_,order,_)|order);
        let Some((i,_,proc))=hit else{return Ok(None);};
        // A visible non-callback window still occludes windows behind it.
        if proc==0{return Ok(None);}
        let handle=self.token(i);
        let order=self.order.checked_add(1).ok_or(8u32)?;
        self.left_down(handle,x,y)?;
        self.order=order;
        self.window_mut(handle)?.order=order;
        self.focus=Some(handle);
        Ok(Some(handle))
    }
    // These entry points are kernel-only, not guest system calls. Hardware
    // integration will later feed them decoded input from trusted drivers.
    pub fn key_down(&mut self,hwnd:u64,key:u32)->Result<u64>{
        let w=self.window(hwnd)?;
        if !w.visible||w.proc==0||!(0x30..=0x5a).contains(&key){return Err(87);}
        self.push(hwnd,0x100,u64::from(key),1)
    }
    pub fn left_down(&mut self,hwnd:u64,x:u32,y:u32)->Result<u64>{
        let w=self.window(hwnd)?;
        if !w.visible||w.proc==0||x<w.x||y<w.y||x-w.x>=w.width||y-w.y>=w.height{return Err(87);}
        let packed=u64::from(x-w.x)| (u64::from(y-w.y)<<16);
        self.push(hwnd,0x201,1,packed)
    }
    fn post(&mut self,hwnd:u64,id:u32,wparam:u64,lparam:u64)->Result<u64>{
        self.index(hwnd)?;
        // No system, input, pointer-bearing or foreign-process messages.
        if !(0x8000..=0xbfff).contains(&id){return Err(50);}
        self.push(hwnd,id,wparam,lparam)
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
        self.queue.fill(Message::EMPTY);self.count=0;self.quit=None;self.class=None;self.code=None;self.focus=None;self.order=0;
    }
    pub fn empty(&self)->bool{self.slots.iter().all(|s|s.window.is_none())&&self.count==0&&self.quit.is_none()&&self.class.is_none()}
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
                let mut class=[0;32];let n=wide(mem,b,&mut class)?;
                let proc=if Self::same_class(&class[..n],&[83,84,65,84,73,67]){0}
                    else{self.class.filter(|c|Self::same_class(&class[..n],&c.name[..c.len])).ok_or(1407u32)?.proc};
                let mut raw=[0;64];if !mem.copy_in(tail,&mut raw){return Err(998);}
                let q=|i:usize|u64::from_le_bytes(raw[i*8..i*8+8].try_into().unwrap());
                if q(4)!=0||q(5)!=0||q(6)!=0||q(7)!=0 || q(0)as u32>1919 || q(1)as u32>1079{return Err(87);}
                let mut title=[0;TITLE];let n=if c==0{0}else{wide(mem,c,&mut title)?};
                let handle=self.create(&title[..n],q(2)as u32,q(3)as u32,d as u32==0x90000000)?;
                let w=self.window_mut(handle)?;w.x=q(0)as u32;w.y=q(1)as u32;w.proc=proc;Ok(handle)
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
                let w=self.window_mut(a)?;let old=w.visible;w.visible=b as u32==5;
                if b as u32==0&&self.focus==Some(a){self.focus=None;}
                Ok(u64::from(old))
            }
            68=>Ok(u64::from(self.window(a)?.visible)),
            77=>self.post(a,b as u32,c,d),
            78=>self.peek(mem,args),
            79=>{self.quit=Some(a as u32);Ok(0)},
            82=>self.register(mem,a),
            83=>self.dispatch(mem,a,b),
            84=>{self.window(a)?;if !Self::allowed_message(b as u32){return Err(50);}Ok(0)},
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
    fn topmost_click_focus_and_failed_queue_do_not_reorder(){
        let mut w=Windows::new(1);let mut m=Memory([0;256]);
        let a=w.create(&[],64,64,true).unwrap();
        let b=w.create(&[],64,64,true).unwrap();
        w.window_mut(a).unwrap().proc=0x1000;
        {let win=w.window_mut(b).unwrap();win.proc=0x1000;win.x=32;win.y=32;}
        assert_eq!(w.route_click(40,40),Ok(Some(b)));
        assert_eq!(w.focused_callback_window(),Some(b));
        assert_eq!(w.route_click(1,1),Ok(Some(a)));
        assert_eq!(w.route_click(40,40),Ok(Some(a)));
        for _ in w.count..QUEUE{w.post(a,0x8001,0,0).unwrap();}
        assert_eq!(w.route_click(80,80),Err(1816));
        assert_eq!(w.focused_callback_window(),Some(a));
        assert_eq!(w.route_click(200,200),Ok(None));
        w.call(&mut m,67,[a,0,0,0,0]).unwrap();
        assert_eq!(w.focused_callback_window(),Some(b));
        w.destroy(b).unwrap();
        assert_eq!(w.focused_callback_window(),None);
    }
    #[test]
    fn callbacks_and_trusted_input_are_bounded_to_live_window(){
        let mut a=Windows::new(1);let mut m=Memory([0;256]);
        a.enable_callbacks(0x1000,0x2000).unwrap();
        m.copy_out(80,&[65,0,0,0]);m.copy_out(16+64,&[65,0,0,0]);
        // Keep the WNDCLASS and its name in disjoint ranges.
        m.copy_out(112,&[65,0,0,0]);
        m.copy_out(80,&112u64.to_le_bytes());
        m.copy_out(24,&0x2000u64.to_le_bytes());
        assert_eq!(a.register(&m,16),Err(998));
        m.copy_out(24,&0x1100u64.to_le_bytes());
        assert_eq!(a.register(&m,16),Ok(0xc000));
        assert_eq!(a.register(&m,16),Err(1410));
        let hwnd=a.create(&[],64,64,true).unwrap();
        a.window_mut(hwnd).unwrap().proc=0x1100;
        assert_eq!(a.focused_callback_window(),Some(hwnd));
        assert_eq!(a.left_down(hwnd,64,0),Err(87));
        assert_eq!(a.key_down(hwnd,65),Ok(1));
        assert_eq!(a.left_down(hwnd,3,4),Ok(1));
        assert_eq!(a.post(hwnd,0x100,65,1),Err(50));
        let msg=a.queue[1].encode();m.copy_out(112,&msg);
        assert_eq!(a.dispatch(&mut m,112,120),Err(998));
        assert_eq!(a.dispatch(&mut m,112,176),Ok(0x1100));
        assert_eq!(&m.0[176..184],&hwnd.to_le_bytes());
        assert_eq!(&m.0[184..188],&0x201u32.to_le_bytes());
        assert_eq!(&m.0[200..208],&0x40003u64.to_le_bytes());
        a.destroy(hwnd).unwrap();
        assert_eq!(a.dispatch(&mut m,112,176),Err(1400));
        a.clear();assert!(a.empty());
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
