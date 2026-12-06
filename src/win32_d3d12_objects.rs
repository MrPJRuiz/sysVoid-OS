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
const QUEUE:[u8;16]=[0xa6,0x70,0xc8,0x0e,0x7e,0x5d,0x22,0x4c,0x8c,0xfc,0x5b,0xaa,0xe0,0x76,0x16,0xed];
const ALLOC:[u8;16]=[0xe4,0xde,0x02,0x61,0x59,0xaf,0x09,0x4b,0xb9,0x99,0xb4,0x4d,0x73,0xf0,0x9b,0x24];
const LIST:[u8;16]=[0x0f,0x0d,0x16,0x5b,0x1b,0xac,0x85,0x41,0x8b,0xa8,0xb3,0xae,0x42,0xa5,0xa4,0x55];
const BASE_LIST:[u8;16]=[0x1c,0xd9,0x16,0x71,0xe4,0xe7,0xce,0x47,0xb8,0xc6,0xec,0x81,0x68,0xf4,0x37,0xe5];
const RESOURCE:[u8;16]=[0xbe,0x42,0x64,0x69,0x2e,0xa7,0x59,0x40,0xbc,0x79,0x5b,0x5c,0x98,0x04,0x0f,0xad];
const HEAP:[u8;16]=[0x1d,0x47,0xfb,0x8e,0x6c,0x61,0x49,0x4f,0x90,0xf7,0x12,0x7b,0xb7,0x63,0xfa,0x51];
const REMOVED:u64=0x887a0005;
pub struct Objects{device:u64,fence:u64,refs:[u32;7],value:u64,epoch:u64,list_epoch:u64,open:bool,poisoned:bool,removed:bool,submitted:u64,buffer:[u8;4096],size:usize,descriptors:u32}
impl Objects{
    pub const fn new(device:u64,fence:u64)->Self{Self{device,fence,refs:[0;7],value:0,epoch:1,list_epoch:0,open:false,poisoned:false,removed:false,submitted:0,buffer:[0;4096],size:0,descriptors:0}}
    pub fn clear(&mut self){*self=Self::new(self.device,self.fence);}
    pub fn empty(&self)->bool{self.refs==[0;7]}
    fn iid(mem:&impl UserMemory,p:u64)->Option<[u8;16]>{let mut b=[0;16];(p!=0&&mem.copy_in(p,&mut b)).then_some(b)}
    fn output(mem:&mut impl UserMemory,p:u64,v:u64)->bool{p!=0&&mem.copy_out(p,&v.to_le_bytes())}
    fn address(&self,i:usize)->u64{if i==0{self.device}else{self.fence+8*(i as u64-1)}}
    fn live(&self,a:u64)->Option<usize>{(0..7).find(|&i|self.refs[i]>0&&self.address(i)==a)}
    fn accepts(i:usize,id:[u8;16])->bool{id==UNKNOWN||id==OBJECT||match i{0=>id==DEVICE,1=>id==FENCE||id==CHILD||id==PAGEABLE,2=>id==QUEUE||id==CHILD||id==PAGEABLE,3=>id==ALLOC||id==CHILD||id==PAGEABLE,4=>id==LIST||id==BASE_LIST||id==CHILD,5=>id==RESOURCE||id==CHILD||id==PAGEABLE,6=>id==HEAP||id==CHILD||id==PAGEABLE,_=>false}}
    fn add(&mut self,mem:&mut impl UserMemory,i:usize,out:u64)->u64{
        let addr=self.address(i);
        if !mem.validate(addr,8,false)||mem.validate(addr,8,true){return INVALID;}
        let Some(n)=self.refs[i].checked_add(1)else{return FAIL;};
        if !Self::output(mem,out,addr){return POINTER;}
        self.refs[i]=n;OK
    }
    fn create_child(&mut self,mem:&mut impl UserMemory,i:usize,id:u64,out:u64)->u64{
        let Some(id)=Self::iid(mem,id)else{return POINTER;};
        if !Self::output(mem,out,0){return POINTER;}
        if !Self::accepts(i,id){return NO_INTERFACE;}
        if self.refs[i]!=0||self.refs[0]==u32::MAX{return FAIL;}
        let status=self.add(mem,i,out);if status==OK{self.refs[0]+=1;}status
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
                let internal=if i==0{self.refs[1..].iter().filter(|&&n|n!=0).count() as u32}else if i==3&&self.refs[4]!=0{1}else{0};
                if self.refs[i]<=internal{return u64::from(self.refs[i]);}
                self.refs[i]-=1;
                if i!=0&&self.refs[i]==0{
                    self.refs[0]-=1;
                    if i==1{self.value=0;}
                    if i==5{self.buffer.fill(0);self.size=0;}
                    if i==6{self.descriptors=0;}
                    if i==4{
                        self.open=false;self.poisoned=false;self.list_epoch=0;
                        self.refs[3]-=1;if self.refs[3]==0{self.refs[0]-=1;}
                    }
                }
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
            113 if i!=0=>{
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
            117 if i==0=>if self.removed{REMOVED}else{OK},
            // Only DIRECT, normal-priority, non-shared, single-node queues.
            118 if i==0=>{
                let mut desc=[0;16];
                if !Self::output(mem,d,0){return POINTER;}
                if !mem.copy_in(b,&mut desc){return POINTER;}
                if self.removed{return REMOVED;}
                if desc!=[0;16]{return INVALID;}
                self.create_child(mem,2,c,d)
            }
            119 if i==0=>{
                if !Self::output(mem,d,0){return POINTER;}
                if self.removed{return REMOVED;}
                if b!=0{return INVALID;}
                let result=self.create_child(mem,3,c,d);
                if result==OK{self.epoch=1;}result
            }
            // CreateCommandList has six explicit arguments. The thunk checks
            // the initial pipeline is null, then packs IID/output into r9/r10.
            120 if i==0=>{
                if !Self::output(mem,e,0){return POINTER;}
                if self.removed{return REMOVED;}
                if b!=0||c!=self.address(3)||self.refs[3]==0||self.refs[3]==u32::MAX{return INVALID;}
                let result=self.create_child(mem,4,d,e);
                if result==OK{self.refs[3]+=1;self.open=true;self.poisoned=false;self.list_epoch=self.epoch;}result
            }
            121 if i==3=>{
                if self.removed{return REMOVED;}
                if self.refs[4]!=0&&self.open{return FAIL;}
                let Some(next)=self.epoch.checked_add(1)else{return FAIL;};self.epoch=next;OK
            }
            122 if i==4=>0, // DIRECT
            123 if i==4=>{
                if self.removed{return REMOVED;}
                if !self.open||self.poisoned{return FAIL;}
                self.open=false;OK
            }
            124 if i==4=>{
                if self.removed{return REMOVED;}
                if self.open||self.poisoned||b!=self.address(3)||self.refs[3]==0||c!=0{return INVALID;}
                self.open=true;self.list_epoch=self.epoch;OK
            }
            125 if i==2=>{
                // Empty list execution is synchronous. The real API is void;
                // invalid submissions latch device removal, never fake success.
                let mut pointer=[0;8];
                if self.removed||b!=1||!mem.copy_in(c,&mut pointer)||u64::from_le_bytes(pointer)!=self.address(4)
                    ||self.refs[4]==0||self.open||self.poisoned||self.list_epoch!=self.epoch{
                    self.removed=true;return REMOVED;
                }
                let Some(next)=self.submitted.checked_add(1)else{self.removed=true;return REMOVED;};
                self.submitted=next;OK
            }
            126|127 if i==2=>{
                if self.removed{return REMOVED;}
                if b!=self.fence||self.refs[1]==0||c==u64::MAX{return INVALID;}
                if op==126{self.value=c;OK}else if c<=self.value{OK}else{NOT_IMPL}
            }
            128 if i==4=>{self.poisoned=true;NOT_IMPL}
            128 if i==2=>{self.removed=true;REMOVED},
            129 if i==0=>{
                // Packed by the trusted thunk: heap properties, descriptor,
                // IID, output. Flags, initial state and clear value must be zero.
                let mut h=[0;20];let mut desc=[0;56];
                if !Self::output(mem,e,0){return POINTER;}
                if self.removed{return REMOVED;}
                if !mem.copy_in(b,&mut h)||!mem.copy_in(c,&mut desc){return POINTER;}
                let word=|p:usize|u32::from_le_bytes(desc[p..p+4].try_into().unwrap());
                let wide=|p:usize|u64::from_le_bytes(desc[p..p+8].try_into().unwrap());
                let n=wide(16);
                if h!=[1,0,0,0,0,0,0,0,0,0,0,0,1,0,0,0,1,0,0,0]
                    ||word(0)!=1||!matches!(wide(8),0|65536)||!(1..=4096).contains(&n)
                    ||word(24)!=1||word(28)!=0x10001||word(32)!=0||word(36)!=1||word(40)!=0||word(44)!=1||word(48)!=0{return INVALID;}
                let status=self.create_child(mem,5,d,e);
                if status==OK{self.size=n as usize;self.buffer.fill(0);}status
            }
            130 if i==0=>{
                let mut desc=[0;16];
                if !Self::output(mem,d,0){return POINTER;}
                if self.removed{return REMOVED;}
                if !mem.copy_in(b,&mut desc){return POINTER;}
                let count=u32::from_le_bytes(desc[4..8].try_into().unwrap());
                if desc[..4]!=[0;4]||desc[8..]!=[0;8]||!(1..=8).contains(&count){return INVALID;}
                let status=self.create_child(mem,6,c,d);
                if status==OK{self.descriptors=count;}status
            }
            131 if i==0=>if b==0{32}else{0},
            132 if i==5=>{
                let heap=[1,0,0,0,0,0,0,0,0,0,0,0,1,0,0,0,1,0,0,0];
                if (b!=0&&!mem.validate(b,20,true))||(c!=0&&!mem.validate(c,4,true)){return POINTER;}
                if b!=0&&!mem.copy_out(b,&heap){return POINTER;}
                if c!=0&&!mem.copy_out(c,&[0;4]){return POINTER;}OK
            }
            // Private diagnostic access, never a standard Map implementation.
            133|134 if i==5=>{
                let Ok(offset)=usize::try_from(b)else{return INVALID;};
                let Ok(n)=usize::try_from(d)else{return INVALID;};
                let Some(end)=offset.checked_add(n)else{return INVALID;};
                if n==0||end>self.size{return INVALID;}
                if op==133{
                    let mut tmp=[0;4096];
                    if !mem.copy_in(c,&mut tmp[..n]){return POINTER;}
                    self.buffer[offset..end].copy_from_slice(&tmp[..n]);
                }else if !mem.copy_out(c,&self.buffer[offset..end]){return POINTER;}
                OK
            }
            // Diagnostic descriptor count; no CPU/GPU handles or views yet.
            135 if i==6=>u64::from(self.descriptors),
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
    #[test]fn buffer_and_descriptor_bounds(){
        let mut m=M([0;512]);m.0[16..32].copy_from_slice(&DEVICE);m.0[32..48].copy_from_slice(&RESOURCE);m.0[96..112].copy_from_slice(&HEAP);
        let mut d=Objects::new(48,56);
        assert_eq!(d.call(&mut m,107,[16,128,48,56,0]),OK);
        m.0[200]=1;m.0[212]=1;m.0[216]=1;
        m.0[240]=1;m.0[256..264].copy_from_slice(&64u64.to_le_bytes());
        m.0[264]=1;m.0[268]=1;m.0[270]=1;m.0[276]=1;m.0[284]=1;
        assert_eq!(d.call(&mut m,129,[48,200,240,32,136]),OK);
        assert_eq!(d.call(&mut m,134,[88,0,320,64,0]),OK);
        assert_eq!(&m.0[320..384],&[0;64]);
        m.0[400..404].copy_from_slice(b"test");
        assert_eq!(d.call(&mut m,133,[88,60,400,4,0]),OK);
        assert_eq!(d.call(&mut m,133,[88,61,400,4,0]),INVALID);
        assert_eq!(d.call(&mut m,134,[88,60,410,4,0]),OK);
        assert_eq!(&m.0[410..414],b"test");
        m.0[164]=9;assert_eq!(d.call(&mut m,130,[48,160,96,144,0]),INVALID);
        m.0[164]=4;assert_eq!(d.call(&mut m,130,[48,160,96,144,0]),OK);
        assert_eq!(d.call(&mut m,135,[96,0,0,0,0]),4);
        assert_eq!(d.call(&mut m,110,[88,0,0,0,0]),0);
        assert_eq!(d.call(&mut m,129,[48,200,240,32,136]),OK);
        assert_eq!(d.call(&mut m,134,[88,60,410,4,0]),OK);assert_eq!(&m.0[410..414],&[0;4]);
        for a in [88,96,48]{d.call(&mut m,110,[a,0,0,0,0]);}assert!(d.empty());
    }
    #[test]fn queue_allocator_list_epoch_and_removal(){
        let mut m=M([0;512]);for (offset,id) in [(16,DEVICE),(32,FENCE),(80,QUEUE),(96,ALLOC),(112,LIST)]{m.0[offset..offset+16].copy_from_slice(&id);}
        let mut d=Objects::new(48,56);
        assert_eq!(d.call(&mut m,107,[16,128,48,56,0]),OK);
        assert_eq!(d.call(&mut m,118,[48,160,80,136,0]),OK);
        assert_eq!(d.call(&mut m,119,[48,0,96,144,0]),OK);
        assert_eq!(d.call(&mut m,120,[48,0,72,112,152]),OK);
        assert_eq!(d.call(&mut m,121,[72,0,0,0,0]),FAIL);
        assert_eq!(d.call(&mut m,123,[80,0,0,0,0]),OK);
        m.0[184..192].copy_from_slice(&80u64.to_le_bytes());
        assert_eq!(d.call(&mut m,125,[64,1,184,0,0]),OK);
        assert_eq!(d.submitted,1);
        assert_eq!(d.call(&mut m,121,[72,0,0,0,0]),OK);
        assert_eq!(d.call(&mut m,124,[80,72,0,0,0]),OK);
        assert_eq!(d.call(&mut m,123,[80,0,0,0,0]),OK);
        assert_eq!(d.call(&mut m,125,[64,1,184,0,0]),OK);
        assert_eq!(d.call(&mut m,121,[72,0,0,0,0]),OK);
        assert_eq!(d.call(&mut m,125,[64,1,184,0,0]),REMOVED);
        assert_eq!(d.submitted,2);
        assert_eq!(d.call(&mut m,117,[48,0,0,0,0]),REMOVED);
        for a in [80,72,64,48]{d.call(&mut m,110,[a,0,0,0,0]);}
        assert!(d.empty());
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
