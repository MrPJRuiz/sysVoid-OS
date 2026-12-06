//! Opt-in D3D12-shaped COM object experiment. Never advertises a feature level.
use crate::file_calls::UserMemory;
const OK:u64=0;
const INVALID:u64=0x80070057;
const NO_INTERFACE:u64=0x80004002;
const POINTER:u64=0x80004003;
const NOT_IMPL:u64=0x80004001;
const FAIL:u64=0x80004005;
const UNKNOWN:[u8;16]=[0,0,0,0,0,0,0,0,0xc0,0,0,0,0,0,0,0x46];
const OBJECT:[u8;16]=[0x8f,0xc2,0xfe,0xc4,0x66,0x79,0x95,0x4e,0x9f,0x94,0xf4,0x31,0xcb,0x56,0xc3,0xb8];
const DEVICE:[u8;16]=[0xf1,0x19,0x98,0x18,0xb6,0x1d,0x57,0x4b,0xbe,0x54,0x18,0x21,0x33,0x9b,0x85,0xf7];
const CHILD:[u8;16]=[0x4b,0xb9,0x5d,0x90,0x0c,0xa0,0x40,0x41,0x9d,0xf5,0x2b,0x64,0xca,0x9e,0xa3,0x57];
const PAGEABLE:[u8;16]=[0xfb,0x58,0xee,0x63,0x68,0x12,0x35,0x48,0x86,0xda,0xf0,0x08,0xce,0x62,0xf0,0xd6];
const FENCE:[u8;16]=[0xcf,0x3d,0x75,0x0a,0xd8,0xc4,0x91,0x4b,0xad,0xf6,0xbe,0x5a,0x60,0xd9,0x5a,0x76];
pub struct Objects{device:u64,fence:u64,refs:[u32;2],value:u64}
impl Objects{
    pub const fn new(device:u64,fence:u64)->Self{Self{device,fence,refs:[0;2],value:0}}
    pub fn clear(&mut self){self.refs=[0;2];self.value=0;}
    pub fn empty(&self)->bool{self.refs==[0;2]}
    fn iid(mem:&impl UserMemory,p:u64)->Option<[u8;16]>{let mut b=[0;16];(p!=0&&mem.copy_in(p,&mut b)).then_some(b)}
    fn output(mem:&mut impl UserMemory,p:u64,v:u64)->bool{p!=0&&mem.copy_out(p,&v.to_le_bytes())}
    fn address(&self,i:usize)->u64{if i==0{self.device}else{self.fence}}
    fn live(&self,a:u64)->Option<usize>{(0..2).find(|&i|self.refs[i]>0&&self.address(i)==a)}
    fn accepts(i:usize,id:[u8;16])->bool{id==UNKNOWN||id==OBJECT||if i==0{id==DEVICE}else{id==FENCE||id==CHILD||id==PAGEABLE}}
    fn add(&mut self,mem:&mut impl UserMemory,i:usize,out:u64)->u64{
        let addr=self.address(i);
        if !mem.validate(addr,8,false)||mem.validate(addr,8,true){return INVALID;}
        let Some(n)=self.refs[i].checked_add(1)else{return FAIL;};
        if !Self::output(mem,out,addr){return POINTER;}
        self.refs[i]=n;OK
    }
    pub fn call(&mut self,mem:&mut impl UserMemory,op:u64,args:[u64;5])->u64{
        let [a,b,c,d,e]=args;
        if op==107{
            // Private, explicit opt-in constructor; exact trusted object addresses.
            let Some(id)=Self::iid(mem,a)else{return POINTER;};
            if !Self::output(mem,b,0){return POINTER;}
            if c!=self.device||d!=self.fence{return INVALID;}
            if !Self::accepts(0,id){return NO_INTERFACE;}
            return self.add(mem,0,b);
        }
        let Some(i)=self.live(a)else{return if matches!(op,109|110|111){0}else if op==114{u64::MAX}else{INVALID};};
        match op{
            108=>{
                let Some(id)=Self::iid(mem,b)else{return POINTER;};
                if !Self::output(mem,c,0){return POINTER;}
                if !Self::accepts(i,id){return NO_INTERFACE;}
                self.add(mem,i,c)
            }
            109=>{self.refs[i]=self.refs[i].saturating_add(1);u64::from(self.refs[i])}
            110=>{
                // Fence owns one device reference until its final release.
                // The internal parent reference cannot be released by a stale
                // external device pointer after all external refs are gone.
                if i==0&&self.refs[0]==1&&self.refs[1]!=0{return 1;}
                self.refs[i]-=1;
                if i==1&&self.refs[i]==0{self.refs[0]-=1;self.value=0;}
                u64::from(self.refs[i])
            }
            111 if i==0=>1, // one software node in this experimental object
            112 if i==0=>{
                // CreateFence(initial, flags, riid, ppFence).
                let Some(id)=Self::iid(mem,d)else{return POINTER;};
                if !Self::output(mem,e,0){return POINTER;}
                if c!=0||b==u64::MAX{return INVALID;}
                if !Self::accepts(1,id){return NO_INTERFACE;}
                if self.refs[1]!=0||self.refs[0]==u32::MAX{return FAIL;}
                let status=self.add(mem,1,e);
                if status==OK{self.refs[0]+=1;self.value=b;}
                status
            }
            113 if i==1=>{
                let Some(id)=Self::iid(mem,b)else{return POINTER;};
                if !Self::output(mem,c,0){return POINTER;}
                if !Self::accepts(0,id){return NO_INTERFACE;}
                self.add(mem,0,c)
            }
            114 if i==1=>self.value,
            115 if i==1=>{
                // CPU Signal allows rewinding. MAX is reserved for removal.
                if b==u64::MAX{return INVALID;}self.value=b;OK
            }
            116 if i==1=>if c==0&&b<=self.value{OK}else{NOT_IMPL},
            117 if i==0=>OK, // no device-removal event in this test object
            _=>NOT_IMPL,
        }
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    struct M([u8;512]);
    impl UserMemory for M{
        fn validate(&self,a:u64,n:usize,w:bool)->bool{a>=16&&a.checked_add(n as u64).is_some_and(|e|e<=512)&&(!w||a>=128)}
        fn copy_in(&self,a:u64,o:&mut[u8])->bool{if !self.validate(a,o.len(),false){return false;}o.copy_from_slice(&self.0[a as usize..a as usize+o.len()]);true}
        fn copy_out(&mut self,a:u64,b:&[u8])->bool{if !self.validate(a,b.len(),true){return false;}self.0[a as usize..a as usize+b.len()].copy_from_slice(b);true}
    }
    #[test]fn lifetime_and_cpu_fence(){
        let mut m=M([0;512]);m.0[16..32].copy_from_slice(&DEVICE);m.0[32..48].copy_from_slice(&FENCE);
        let mut d=Objects::new(64,72);let mut peer=Objects::new(64,72);
        assert_eq!(d.call(&mut m,107,[16,128,64,72,0]),OK);
        assert_eq!(peer.call(&mut m,111,[64,0,0,0,0]),0);
        assert_eq!(d.call(&mut m,112,[64,7,1,32,136]),INVALID);
        assert_eq!(d.call(&mut m,112,[64,7,0,32,136]),OK);
        assert_eq!(d.call(&mut m,112,[64,8,0,32,144]),FAIL);
        assert_eq!(d.call(&mut m,114,[72,0,0,0,0]),7);
        assert_eq!(d.call(&mut m,115,[72,9,0,0,0]),OK);
        assert_eq!(d.call(&mut m,115,[72,3,0,0,0]),OK);
        assert_eq!(d.call(&mut m,116,[72,4,0,0,0]),NOT_IMPL);
        assert_eq!(d.call(&mut m,116,[72,3,0,0,0]),OK);
        assert_eq!(d.call(&mut m,110,[64,0,0,0,0]),1);
        assert_eq!(d.call(&mut m,113,[72,16,144,0,0]),OK);
        assert_eq!(d.call(&mut m,110,[64,0,0,0,0]),1);
        assert_eq!(d.call(&mut m,110,[72,0,0,0,0]),0);
        assert!(d.empty());assert_eq!(d.call(&mut m,114,[72,0,0,0,0]),u64::MAX);
        assert!(peer.empty());
    }
}
