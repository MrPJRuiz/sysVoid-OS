//! Restricted DXGI factory/adapter ABI. No physical adapter is advertised.
use crate::file_calls::UserMemory;
const OK:u64=0;
const INVALID:u64=0x80070057;
const NO_INTERFACE:u64=0x80004002;
const POINTER:u64=0x80004003;
const UNSUPPORTED:u64=0x887a0004;
const NOT_FOUND:u64=0x887a0002;
const FAIL:u64=0x80004005;
const UNKNOWN:[u8;16]=[0,0,0,0,0,0,0,0,0xc0,0,0,0,0,0,0,0x46];
const OBJECT:[u8;16]=[0xb8,0x2f,0xc2,0xae,0xf3,0x76,0x39,0x46,0x9b,0xe0,0x28,0xeb,0x43,0xa6,0x7a,0x2e];
const FACTORY:[u8;16]=[0xec,0x66,0x71,0x7b,0xc7,0x21,0xae,0x44,0xb2,0x1a,0xc9,0xae,0x32,0x1a,0xe3,0x69];
const FACTORY1:[u8;16]=[0x78,0xae,0x0a,0x77,0x6f,0xf2,0xba,0x4d,0xa8,0x29,0x25,0x3c,0x83,0xd1,0xb3,0x87];
const ADAPTER:[u8;16]=[0xe1,0xe7,0x11,0x24,0xac,0x12,0xcf,0x4c,0xbd,0x14,0x97,0x98,0xe8,0x53,0x4d,0xc0];
const ADAPTER1:[u8;16]=[0x61,0x8f,0x03,0x29,0x39,0x38,0x26,0x46,0x91,0xfd,0x08,0x68,0x79,0x01,0x1a,0x05];
#[derive(Clone,Copy)]
struct Object{address:u64,refs:u32}
impl Object{const EMPTY:Self=Self{address:0,refs:0};}
pub struct Dxgi{objects:[Object;2],range:(u64,u64)}
impl Dxgi{
    pub fn new(start:u64,end:u64)->Self{Self{objects:[Object::EMPTY;2],range:(start,end)}}
    pub fn clear(&mut self){self.objects=[Object::EMPTY;2];}
    pub fn empty(&self)->bool{self.objects.iter().all(|o|o.refs==0)}
    fn object(&self,p:u64)->Option<usize>{self.objects.iter().position(|o|o.refs>0&&o.address==p)}
    fn iid(mem:&impl UserMemory,p:u64)->Option<[u8;16]>{let mut i=[0;16];mem.copy_in(p,&mut i).then_some(i)}
    fn output(mem:&mut impl UserMemory,p:u64,value:u64)->bool{p!=0&&mem.copy_out(p,&value.to_le_bytes())}
    fn accepts(index:usize,iid:[u8;16])->bool{
        iid==UNKNOWN||iid==OBJECT||if index==0{iid==FACTORY||iid==FACTORY1}else{iid==ADAPTER||iid==ADAPTER1}
    }
    fn acquire(&mut self,mem:&mut impl UserMemory,index:usize,address:u64,out:u64)->u64{
        // Object locations must be immutable addresses within this task's
        // trusted original DXGI image; no kernel pointers or guest-supplied vtable is dereferenced.
        if address%8!=0||address<self.range.0||address.checked_add(8).is_none_or(|e|e>self.range.1)
            ||!mem.validate(address,8,false)||mem.validate(address,8,true){return INVALID;}
        let o=self.objects[index];
        if o.address!=0&&o.address!=address{return INVALID;}
        if self.objects[1-index].address==address{return INVALID;}
        let Some(refs)=o.refs.checked_add(1)else{return FAIL;};
        if !Self::output(mem,out,address){return POINTER;}
        self.objects[index]=Object{address,refs};OK
    }
    pub fn call(&mut self,mem:&mut impl UserMemory,op:u64,args:[u64;5])->u64{
        let [a,b,c,d,_]=args;
        match op{
            // CreateDXGIFactory / CreateDXGIFactory1
            85|86=>{
                let Some(iid)=Self::iid(mem,a)else{return POINTER;};
                if !Self::output(mem,b,0){return POINTER;}
                if !Self::accepts(0,iid){return NO_INTERFACE;}
                self.acquire(mem,0,c,b)
            }
            87=>{
                let Some(i)=self.object(a)else{return INVALID;};
                let Some(iid)=Self::iid(mem,b)else{return POINTER;};
                if !Self::output(mem,c,0){return POINTER;}
                if !Self::accepts(i,iid){return NO_INTERFACE;}
                self.acquire(mem,i,a,c)
            }
            88|89=>{
                let Some(i)=self.object(a)else{return 0;};
                let o=&mut self.objects[i];
                if op==88{o.refs=o.refs.saturating_add(1);}else{o.refs-=1;}
                u64::from(o.refs)
            }
            // EnumAdapters / EnumAdapters1. One experimental software adapter.
            90=>{
                if self.object(a)!=Some(0){return INVALID;}
                if !Self::output(mem,c,0){return POINTER;}
                if b as u32!=0{return NOT_FOUND;}
                self.acquire(mem,1,d,c)
            }
            // GetDesc / GetDesc1. Explicitly software, no VRAM or real GPU.
            91|92=>{
                if self.object(a)!=Some(1){return INVALID;}
                let mut raw=[0;312];
                for (i,ch) in b"sysVoid experimental software adapter".iter().enumerate(){raw[2*i]=*ch;}
                raw[296..304].copy_from_slice(&1u64.to_le_bytes()); // stable local LUID
                raw[304..308].copy_from_slice(&2u32.to_le_bytes()); // SOFTWARE
                let n=if op==91{304}else{312};
                if b==0||!mem.copy_out(b,&raw[..n]){POINTER}else{OK}
            }
            93=>u64::from(self.object(a)==Some(0)),
            // EnumOutputs: render-only adapter has no output objects.
            94=>{
                if self.object(a)!=Some(1){return INVALID;}
                if !Self::output(mem,c,0){return POINTER;}
                NOT_FOUND
            }
            _=>UNSUPPORTED,
        }
    }
}
// A capability probe, not a fake D3D12 device.
pub fn create_device(mem:&mut impl UserMemory,args:[u64;5])->u64{
    let [_,level,iid,out,_]=args;
    let mut raw=[0;16];
    if iid==0||!mem.copy_in(iid,&mut raw){return POINTER;}
    if out!=0&&!Dxgi::output(mem,out,0){return POINTER;}
    if !matches!(level as u32,0xb000|0xb100|0xc000|0xc100|0xc200){return INVALID;}
    UNSUPPORTED
}
#[cfg(test)]
mod tests{
    use super::*;
    struct Memory([u8;1024]);
    impl UserMemory for Memory{
        fn validate(&self,a:u64,n:usize,w:bool)->bool{a>=16&&a.checked_add(n as u64).is_some_and(|e|e<=1024)&&(!w||a>=128)}
        fn copy_in(&self,a:u64,out:&mut[u8])->bool{if !self.validate(a,out.len(),false){return false;}out.copy_from_slice(&self.0[a as usize..a as usize+out.len()]);true}
        fn copy_out(&mut self,a:u64,data:&[u8])->bool{if !self.validate(a,data.len(),true){return false;}self.0[a as usize..a as usize+data.len()].copy_from_slice(data);true}
    }
    #[test]
    fn interface_lifetime_and_capability_are_private_and_fail_closed(){
        let mut m=Memory([0;1024]);m.0[16..32].copy_from_slice(&FACTORY1);
        let mut d=Dxgi::new(64,128);let mut peer=Dxgi::new(64,128);
        assert_eq!(d.call(&mut m,86,[16,128,64,0,0]),OK);
        m.0[32..48].copy_from_slice(&OBJECT);
        assert_eq!(d.call(&mut m,87,[64,32,144,0,0]),OK);
        assert_eq!(d.call(&mut m,89,[64,0,0,0,0]),1);
        assert_eq!(peer.call(&mut m,88,[64,0,0,0,0]),0);
        assert_eq!(d.call(&mut m,90,[64,1,136,72,0]),NOT_FOUND);
        assert_eq!(d.call(&mut m,90,[64,0,136,72,0]),OK);
        assert_eq!(d.call(&mut m,92,[72,1000,0,0,0]),POINTER);
        assert_eq!(d.call(&mut m,92,[72,256,0,0,0]),OK);
        assert_eq!(&m.0[560..564],&2u32.to_le_bytes());
        assert_eq!(d.call(&mut m,94,[72,0,136,0,0]),NOT_FOUND);
        assert_eq!(d.call(&mut m,89,[72,0,0,0,0]),0);
        assert_eq!(d.call(&mut m,92,[72,256,0,0,0]),INVALID);
        assert_eq!(d.call(&mut m,89,[64,0,0,0,0]),0);assert!(d.empty());
        m.copy_out(128,&99u64.to_le_bytes());
        assert_eq!(create_device(&mut m,[0,0xc000,16,128,0]),UNSUPPORTED);
        assert_eq!(&m.0[128..136],&[0;8]);
    }
}
