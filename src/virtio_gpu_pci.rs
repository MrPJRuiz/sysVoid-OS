//! Bounded modern virtio PCI capability parser, based on OASIS VIRTIO 1.2.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Region{pub base:usize,pub len:usize}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Transport{pub common:Region,pub notify:Region,pub multiplier:u32,pub device:Option<Region>}
fn dword(c:&[u8;256],at:usize)->Option<u32>{Some(u32::from_le_bytes(c.get(at..at.checked_add(4)?)?.try_into().ok()?))}
fn bar(c:&[u8;256],index:usize)->Option<usize>{
    if index>=6{return None;}
    let mut i=0;
    while i<6{
        let low=dword(c,16+i*4)?;
        let wide=low&7==4;
        if i==index{
            if low&1!=0||(!wide&&low&6!=0){return None;}
            let high=if wide{if i==5{return None;}u64::from(dword(c,20+i*4)?)<<32}else{0};
            let base=usize::try_from(high|u64::from(low&!15)).ok()?;
            return (base>=0x100000&&base%4096==0).then_some(base);
        }
        i+=if wide{2}else{1};
    }
    None
}
pub fn parse(c:&[u8;256])->Option<Transport>{
    if dword(c,0)?!=0x10501af4||c[11]!=3||c[14]&0x7f!=0||c[6]&0x10==0{return None;}
    let mut ptr=usize::from(c[0x34]);let mut visited=[false;64];let mut common=None;let mut notify=None;let mut device=None;
    while ptr!=0{
        if !(0x40..=0xfc).contains(&ptr)||ptr%4!=0||visited[ptr/4]{return None;}
        visited[ptr/4]=true;
        let next=usize::from(c[ptr+1]);
        if c[ptr]==9{
            let size=usize::from(c[ptr+2]);let kind=c[ptr+3];
            if size<16||ptr.checked_add(size)?>256{return None;}
            if matches!(kind,1|2|4){
                let base=bar(c,usize::from(c[ptr+4]))?;
                let offset=usize::try_from(dword(c,ptr+8)?).ok()?;
                let len=usize::try_from(dword(c,ptr+12)?).ok()?;
                // Restricted test-device aperture, never infer arbitrary BAR sizes.
                if len==0||offset.checked_add(len)?>0x10000{return None;}
                let region=Region{base:base.checked_add(offset)?,len};
                region.base.checked_add(region.len)?;
                if kind==1{
                    if common.is_some()||len<56||region.base%4!=0{return None;}
                    common=Some(region);
                }else if kind==4{
                    if device.is_some()||len<16||region.base%4!=0{return None;}
                    device=Some(region);
                }else{
                    if notify.is_some()||size<20||len<2||region.base%2!=0{return None;}
                    notify=Some((region,dword(c,ptr+16)?));
                }
            }
        }
        ptr=next;
    }
    let common=common?;let(notify,multiplier)=notify?;
    if common.base<notify.base+notify.len&&notify.base<common.base+common.len{return None;}
    if let Some(d)=device{
        let overlaps=|r:Region|d.base<r.base+r.len&&r.base<d.base+d.len;
        if overlaps(common)||overlaps(notify){return None;}
    }
    Some(Transport{common,notify,multiplier,device})
}
/// GET_CAPSET_INFO payload (header and fence checked by the queue).
/// Bound all reported sizes before any future allocation. This parser
/// does not admit a context, command stream, or physical driver.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Capset{pub id:u32,pub max_version:u32,pub max_size:u32}
impl Capset{
    pub fn parse(payload:&[u8])->Option<Self>{
        if payload.len()!=16{return None;}
        let w=|i:usize|u32::from_le_bytes(payload[i..i+4].try_into().unwrap());
        let (id,max_version,max_size)=(w(0),w(4),w(8));
        if !(1..=5).contains(&id)||max_size==0||max_size>1024*1024||w(12)!=0{return None;}
        Some(Self{id,max_version,max_size})
    }
    pub fn virgl(self)->bool{matches!(self.id,1|2)}
}
#[derive(Clone,Copy)]
pub struct Endpoint{pub transport:Transport,pub config_address:u32}
impl Endpoint{
    pub fn new(transport:Transport,segment:usize,bus:usize,device:usize,function:usize)->Option<Self>{
        if segment!=0||bus>255||device>31||function>7{return None;}
        Some(Self{transport,config_address:0x80000000|((bus as u32)<<16)|((device as u32)<<11)|((function as u32)<<8)})
    }
}
impl Transport{
    pub fn doorbell(self,offset:u16)->Option<usize>{
        let delta=usize::from(offset).checked_mul(self.multiplier as usize)?;
        if delta.checked_add(2)?>self.notify.len{return None;}
        let address=self.notify.base.checked_add(delta)?;
        (address%2==0).then_some(address)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    fn config()->[u8;256]{
        let mut c=[0;256];c[0..4].copy_from_slice(&0x10501af4u32.to_le_bytes());c[11]=3;c[6]=0x10;c[0x34]=0x40;
        c[32..36].copy_from_slice(&0x80000004u32.to_le_bytes());
        c[0x40..0x50].copy_from_slice(&[9,0x50,16,1,4,0,0,0,0,0,0,0,56,0,0,0]);
        c[0x50..0x64].copy_from_slice(&[9,0,20,2,4,0,0,0,0,0x10,0,0,0,0x10,0,0,4,0,0,0]);c
    }
    #[test]fn device_configuration_and_capsets_are_bounded(){
        let mut c=config();c[0x51]=0x64;
        c[0x64..0x74].copy_from_slice(&[9,0,16,4,4,0,0,0,0,0x20,0,0,16,0,0,0]);
        assert_eq!(parse(&c).unwrap().device,Some(Region{base:0x80002000,len:16}));
        let mut bad=c;bad[0x6d]=0x10;assert!(parse(&bad).is_none());
        let mut bad=c;bad[0x70]=15;assert!(parse(&bad).is_none());
        let mut raw=[0u8;16];raw[..4].copy_from_slice(&2u32.to_le_bytes());raw[4..8].copy_from_slice(&1u32.to_le_bytes());raw[8..12].copy_from_slice(&512u32.to_le_bytes());
        let cap=Capset::parse(&raw).unwrap();assert!(cap.virgl());assert_eq!(cap.max_size,512);
        for n in 0..16{assert!(Capset::parse(&raw[..n]).is_none());}
        for (offset,value) in [(0,0u32),(0,6),(8,0),(8,1024*1024+1),(12,1)]{
            let mut bad=raw;bad[offset..offset+4].copy_from_slice(&value.to_le_bytes());assert!(Capset::parse(&bad).is_none());
        }
    }
    #[test]fn bounded_capabilities_and_notification(){
        let c=config();let t=parse(&c).unwrap();assert_eq!(t.common.base,0x80000000);assert_eq!(t.doorbell(3),Some(0x8000100c));assert_eq!(t.doorbell(1024),None);
        for (i,v) in [(0x51,0x40),(0x44,5),(0x52,12),(0x58,1),(0x49,0x10),(0,0)]{
            let mut bad=c;bad[i]=v;assert!(parse(&bad).is_none(),"{i:x}");
        }
    }
}
