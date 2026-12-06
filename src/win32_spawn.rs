//! Single-child, explicitly authorized PE launch experiment.
//! The scheduler preflights and owns the child pages. The service cannot launch
//! arbitrary files or grant access to other tasks. Handles never reuse a slot.
use crate::file_calls::{Service,UserMemory,Request,Reply,Status};
type Result<T>=core::result::Result<T,u32>;
pub const PARENT:u64=0x4a01;
pub const CHILD:u64=0x4a02;
pub const PROCESS:u64=0x5350_0000_0000_0001;
pub const THREAD:u64=0x5350_0000_0000_0002;
const ACTIVE:u32=259;
const APP:&[u8]=br"C:\Program Files\sysVoid\child.exe";
#[derive(Clone,Copy,PartialEq,Eq,Debug)]
enum State{Ready,Requested,Running,Exited(u32)}
pub struct Fixture{state:State,process:bool,thread:bool,parent_closed:bool,child_closed:bool}
impl Fixture {
    pub const fn new()->Self{Self{state:State::Ready,process:false,thread:false,parent_closed:false,child_closed:false}}
    pub fn requested(&self)->bool{self.state==State::Requested}
    pub fn running(&self)->bool{self.state==State::Running}
    pub fn start(&mut self)->bool{
        if !self.requested(){return false;}
        self.state=State::Running;true
    }
    pub fn complete(&mut self,code:u32)->bool{
        if !self.running() || !self.child_closed{return false;}
        self.state=State::Exited(code);true
    }
    pub fn verified(&self)->bool{
        self.state==State::Exited(CHILD as u32) && self.parent_closed && self.child_closed && !self.process && !self.thread
    }
    fn live(&self,task:u64,handle:u64)->Result<()>{
        if task!=PARENT || self.parent_closed {return Err(6);}
        if (handle==PROCESS && self.process)||(handle==THREAD && self.thread){Ok(())}else{Err(6)}
    }
    fn create(&mut self,task:u64,memory:&mut impl UserMemory,args:[u64;5])->Result<u64>{
        if task!=PARENT || self.parent_closed{return Err(5);}
        if self.state!=State::Ready{return Err(8);}
        let [application,command,process_attrs,thread_attrs,tail]=args;
        // Explicit executable only, default command line, no inheritance,
        // security descriptors, environment override, cwd override or flags.
        if command!=0 || process_attrs!=0 || thread_attrs!=0{return Err(87);}
        if application==0{return Err(87);}
        for i in 0..=APP.len(){
            let mut pair=[0;2];
            if !memory.copy_in(application.checked_add((2*i)as u64).ok_or(998u32)?,&mut pair){return Err(998);}
            let expected=APP.get(i).copied().unwrap_or(0);
            let unit=u16::from_le_bytes(pair);
            if unit>127 || !(unit as u8).eq_ignore_ascii_case(&expected){return Err(2);}
        }
        let mut raw=[0;48];
        if !memory.copy_in(tail,&mut raw){return Err(998);}
        let q=|i:usize|u64::from_le_bytes(raw[i*8..i*8+8].try_into().unwrap());
        if q(0)as u32!=0 || q(1)as u32!=0 || q(2)!=0 || q(3)!=0{return Err(87);}
        let startup=q(4);let info=q(5);
        let mut si=[0;104];
        if startup==0 || !memory.copy_in(startup,&mut si){return Err(998);}
        if u32::from_le_bytes(si[..4].try_into().unwrap())!=104 || si[4..].iter().any(|&b|b!=0){return Err(87);}
        if info==0 || !memory.validate(info,24,true){return Err(998);}
        let end=info.checked_add(24).ok_or(998u32)?;
        if info<startup.checked_add(104).ok_or(998u32)? && startup<end{return Err(998);}
        let mut result=[0;24];
        result[..8].copy_from_slice(&PROCESS.to_le_bytes());
        result[8..16].copy_from_slice(&THREAD.to_le_bytes());
        result[16..20].copy_from_slice(&(CHILD as u32).to_le_bytes());
        result[20..24].copy_from_slice(&((CHILD+0x10000)as u32).to_le_bytes());
        if !memory.copy_out(info,&result){return Err(998);}
        self.state=State::Requested;self.process=true;self.thread=true;
        Ok(1)
    }
    fn exit_code(&self,task:u64,memory:&mut impl UserMemory,handle:u64,out:u64,thread:bool)->Result<u64>{
        self.live(task,handle)?;
        if handle!=if thread{THREAD}else{PROCESS}{return Err(6);}
        if out==0 || !memory.validate(out,4,true){return Err(998);}
        let code=match self.state{State::Exited(code)=>code,_=>ACTIVE};
        if !memory.copy_out(out,&code.to_le_bytes()){return Err(998);}
        Ok(1)
    }
    fn wait(&self,task:u64,handle:u64,milliseconds:u32)->Result<u64>{
        self.live(task,handle)?;
        if milliseconds!=0{return Err(50);}
        Ok(if matches!(self.state,State::Exited(_)){0}else{258})
    }
    fn close(&mut self,task:u64,handle:u64)->Result<u64>{
        self.live(task,handle)?;
        if handle==PROCESS{self.process=false;}else{self.thread=false;}
        Ok(1)
    }
}
impl Service for Fixture{
    fn enabled(&self)->bool{false}
    fn call(&mut self,_:u64,_:&mut impl UserMemory,_:Request)->Reply{Reply{value:0,status:Status::Unavailable}}
    fn process_call(&mut self,task:u64,memory:&mut impl UserMemory,op:u64,args:[u64;5])->Option<Result<u64>>{
        Some(match op{
            30 if matches!(args[0],PROCESS|THREAD)=>self.close(task,args[0]),
            30=>return None,
            53=>self.create(task,memory,args),
            54=>self.exit_code(task,memory,args[0],args[1],false),
            55=>self.wait(task,args[0],args[1]as u32),
            56=>self.exit_code(task,memory,args[0],args[1],true),
            _=>Err(87),
        })
    }
    fn close_task(&mut self,task:u64)->core::result::Result<(),&'static [u8]>{
        match task{
            PARENT=>{self.parent_closed=true;self.process=false;self.thread=false;},
            CHILD if self.running()=>self.child_closed=true,
            _=>return Err(b"invalid process fixture teardown"),
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    struct Memory([u8;512]);
    impl UserMemory for Memory{
        fn validate(&self,a:u64,n:usize,_:bool)->bool{a>=16 && a.checked_add(n as u64).is_some_and(|e|e<=512)}
        fn copy_in(&self,a:u64,out:&mut [u8])->bool{if !self.validate(a,out.len(),false){return false;}out.copy_from_slice(&self.0[a as usize..a as usize+out.len()]);true}
        fn copy_out(&mut self,a:u64,data:&[u8])->bool{if !self.validate(a,data.len(),true){return false;}self.0[a as usize..a as usize+data.len()].copy_from_slice(data);true}
    }
    #[test]
    fn create_is_transactional_and_handle_lifetime_is_independent(){
        let mut m=Memory([0;512]);
        let app:Vec<u8>=APP.iter().copied().map(u16::from).chain([0]).flat_map(u16::to_le_bytes).collect();
        m.copy_out(16,&app);
        m.copy_out(128,&104u32.to_le_bytes());
        m.copy_out(272,&128u64.to_le_bytes());
        m.copy_out(280,&500u64.to_le_bytes());
        let mut f=Fixture::new();
        let args=[16,0,0,0,240];
        assert_eq!(f.create(PARENT,&mut m,args),Err(998));
        assert_eq!(f.state,State::Ready);
        m.copy_out(280,&320u64.to_le_bytes());
        assert_eq!(f.create(CHILD,&mut m,args),Err(5));
        assert_eq!(f.create(PARENT,&mut m,args),Ok(1));
        assert_eq!(f.create(PARENT,&mut m,args),Err(8));
        assert_eq!(f.wait(CHILD,PROCESS,0),Err(6));
        assert_eq!(f.wait(PARENT,THREAD,0),Ok(258));
        assert_eq!(f.exit_code(PARENT,&mut m,PROCESS,400,false),Ok(1));
        assert_eq!(&m.0[400..404],&ACTIVE.to_le_bytes());
        assert_eq!(f.exit_code(PARENT,&mut m,THREAD,400,false),Err(6));
        assert!(f.start());
        assert_eq!(f.close(PARENT,THREAD),Ok(1));
        assert_eq!(f.close(PARENT,THREAD),Err(6));
        f.close_task(CHILD).unwrap();
        assert!(f.complete(CHILD as u32));
        assert_eq!(f.wait(PARENT,PROCESS,0),Ok(0));
        assert_eq!(f.exit_code(PARENT,&mut m,PROCESS,400,false),Ok(1));
        assert_eq!(&m.0[400..404],&(CHILD as u32).to_le_bytes());
        f.close_task(PARENT).unwrap();
        assert!(f.verified());
    }
}
