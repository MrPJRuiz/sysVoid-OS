//! Read-only PCI display inventory and fail-closed driver admission boundary.
//! Firmware data are copied before ExitBootServices. No BAR sizing writes, mapping or GPU DMA.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Address{pub segment:u16,pub bus:u8,pub device:u8,pub function:u8}
impl Address{
    pub fn checked(segment:usize,bus:usize,device:usize,function:usize)->Option<Self>{
        if segment>u16::MAX as usize||bus>255||device>31||function>7{return None;}
        Some(Self{segment:segment as u16,bus:bus as u8,device:device as u8,function:function as u8})
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Family{Nvidia,Amd,Intel,QemuDisplay,Virtio,Other}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Driver{Unbound,SoftwareReference}
/// Firmware-assigned BAR address, not an MMIO ownership or size claim.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Bar{Absent,Io(u32),Memory{base:u64,prefetch:bool,wide:bool},HighHalf}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Resources{
    pub subsystem_vendor:u16,pub subsystem_device:u16,pub bars:[Bar;6],
    pub pcie:Option<u8>,pub msi:Option<u8>,pub msix:Option<u8>,
}
impl Resources{
    fn parse(c:&[u8;256])->Option<Self>{
        let word=|i:usize|u16::from_le_bytes(c[i..i+2].try_into().unwrap());
        let dword=|i:usize|u32::from_le_bytes(c[i..i+4].try_into().unwrap());
        if c[0x0e]&0x7f!=0{return None;}
        let mut bars=[Bar::Absent;6];let mut i=0;
        while i<6{
            let low=dword(0x10+4*i);
            if low==0{i+=1;continue;}
            if low==u32::MAX{return None;}
            if low&1!=0{
                if low&2!=0{return None;}
                bars[i]=Bar::Io(low&!3);
            }else{
                let prefetch=low&8!=0;
                let base=u64::from(low&!15);
                match (low>>1)&3{
                    0=>bars[i]=Bar::Memory{base,prefetch,wide:false},
                    2=>{
                        if i==5{return None;}
                        bars[i]=Bar::Memory{base:base|(u64::from(dword(0x14+4*i))<<32),prefetch,wide:true};
                        i+=1;bars[i]=Bar::HighHalf;
                    }
                    _=>return None,
                }
            }
            i+=1;
        }
        let(mut pcie,mut msi,mut msix)=(None,None,None);
        if word(6)&0x10!=0{
            let mut at=c[0x34];let mut seen=0u64;
            while at!=0{
                if at<0x40||at&3!=0{return None;}
                let bit=1u64<<(at/4);
                if seen&bit!=0{return None;}seen|=bit;
                let pos=usize::from(at);
                let item=match c[pos]{0x10=>Some(&mut pcie),0x05=>Some(&mut msi),0x11=>Some(&mut msix),0xff=>return None,_=>None};
                if let Some(item)=item{
                    if item.replace(at).is_some(){return None;}
                }
                at=c[pos+1];
            }
        }
        Some(Self{subsystem_vendor:word(0x2c),subsystem_device:word(0x2e),bars,pcie,msi,msix})
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Adapter{
    pub address:Address,pub vendor:u16,pub device:u16,pub class:u16,pub revision:u8,pub interface:u8,
    pub firmware_command:u16,pub resources:Option<Resources>,
}
impl Adapter{
    pub fn from_config(address:Address,config:[u32;3])->Option<Self>{
        let vendor=config[0]as u16;let device=(config[0]>>16)as u16;let class=(config[2]>>16)as u16;
        if matches!(vendor,0|0xffff)||device==0xffff||class>>8!=3{return None;}
        Some(Self{address,vendor,device,class,revision:config[2]as u8,interface:(config[2]>>8)as u8,firmware_command:config[1]as u16,resources:None})
    }
    pub fn with_resources(mut self,config:&[u8;256])->Option<Self>{
        let id=u32::from_le_bytes(config[..4].try_into().unwrap());
        let class=u32::from_le_bytes(config[8..12].try_into().unwrap());
        if id!=(u32::from(self.device)<<16)|u32::from(self.vendor)||
            class!=(u32::from(self.class)<<16)|(u32::from(self.interface)<<8)|u32::from(self.revision){return None;}
        self.resources=Some(Resources::parse(config)?);Some(self)
    }
    pub fn family(self)->Family{
        match (self.vendor,self.device){
            (0x10de,_)=>Family::Nvidia,
            (0x1002,_)=>Family::Amd,
            (0x8086,_)=>Family::Intel,
            (0x1234,0x1111)=>Family::QemuDisplay,
            (0x1af4,0x1050)=>Family::Virtio,
            _=>Family::Other,
        }
    }
    /// Even recognized hardware must not be treated as a usable device.
    /// A future driver needs verified MMIO ownership, DMA isolation, reset,
    /// interrupt and memory management; no physical driver is admitted here.
    pub fn driver(self)->Driver{Driver::Unbound}
}
#[derive(Default)]
pub struct Catalog{adapters:[Option<Adapter>;8],count:usize,incomplete:bool}
impl Catalog{
    pub fn record(&mut self,adapter:Adapter)->bool{
        let existing=self.iter().find(|a|a.address==adapter.address).copied();
        if let Some(existing)=existing{
            if existing!=adapter{self.incomplete=true;return false;}
            return true;
        }
        if self.count==self.adapters.len(){self.incomplete=true;return false;}
        self.adapters[self.count]=Some(adapter);self.count+=1;true
    }
    pub fn mark_incomplete(&mut self){self.incomplete=true;}
    pub fn complete(&self)->bool{!self.incomplete}
    pub fn iter(&self)->impl Iterator<Item=&Adapter>{self.adapters[..self.count].iter().flatten()}
    pub fn software_driver(&self)->Driver{Driver::SoftwareReference}
}
#[cfg(test)]
mod tests{
    use super::*;
    fn adapter(vendor:u16,device:u16,bus:usize)->Adapter{
        Adapter::from_config(Address::checked(0,bus,1,0).unwrap(),[(u32::from(device)<<16)|u32::from(vendor),6,0x03000001]).unwrap()
    }
    #[test]fn read_only_resource_snapshot_rejects_changed_devices_and_malformed_caps(){
        for (vendor,device) in [(0x10de,0x2204),(0x1002,0x744c),(0x8086,0x56a0)]{
            let a=adapter(vendor,device,0);
            let mut c=[0u8;256];
            c[..4].copy_from_slice(&((u32::from(device)<<16)|u32::from(vendor)).to_le_bytes());
            c[6]=0x10;c[8..12].copy_from_slice(&0x03000001u32.to_le_bytes());
            c[0x10..0x14].copy_from_slice(&0xf0000000u32.to_le_bytes());
            c[0x14..0x18].copy_from_slice(&0x0000000cu32.to_le_bytes());
            c[0x18..0x1c].copy_from_slice(&0x00000008u32.to_le_bytes());
            c[0x2c..0x2e].copy_from_slice(&vendor.to_le_bytes());
            c[0x34]=0x40;c[0x40]=0x10;c[0x41]=0x50;c[0x50]=0x05;c[0x51]=0x60;c[0x60]=0x11;
            let b=a.with_resources(&c).unwrap();
            let r=b.resources.unwrap();
            assert_eq!(r.subsystem_vendor,vendor);
            assert_eq!(r.bars[0],Bar::Memory{base:0xf0000000,prefetch:false,wide:false});
            assert_eq!(r.bars[1],Bar::Memory{base:0x800000000,prefetch:true,wide:true});
            assert_eq!(r.bars[2],Bar::HighHalf);
            assert_eq!((r.pcie,r.msi,r.msix),(Some(0x40),Some(0x50),Some(0x60)));
            assert_eq!(b.driver(),Driver::Unbound);
            let mut bad=c;bad[0]^=1;assert!(a.with_resources(&bad).is_none());
            let mut bad=c;bad[0x61]=0x40;assert!(a.with_resources(&bad).is_none());
            let mut bad=c;bad[0x61]=0x41;assert!(a.with_resources(&bad).is_none());
            let mut bad=c;bad[0x24]=4;assert!(a.with_resources(&bad).is_none());
            let mut bad=c;bad[0x50]=0x10;assert!(a.with_resources(&bad).is_none());
        }
    }
    #[test]fn inventory_does_not_admit_acceleration(){
        let mut c=Catalog::default();
        for (i,(v,d,f)) in [(0x10de,0x2702,Family::Nvidia),(0x1002,0x744c,Family::Amd),(0x8086,0x56a0,Family::Intel),(0x1234,0x1111,Family::QemuDisplay),(0x1af4,0x1050,Family::Virtio)].into_iter().enumerate(){
            let a=adapter(v,d,i);assert_eq!(a.family(),f);assert_eq!(a.driver(),Driver::Unbound);
            assert!(c.record(a));assert!(c.record(a));
        }
        assert_eq!(c.iter().count(),5);assert!(c.complete());
        let mut changed=adapter(0x10de,0x2702,0);changed.device=1;
        assert!(!c.record(changed));assert!(!c.complete());
        assert_eq!(c.software_driver(),Driver::SoftwareReference);
        assert!(Address::checked(0,256,0,0).is_none());assert!(Address::checked(0,0,32,0).is_none());
        assert!(Adapter::from_config(Address::checked(0,0,0,0).unwrap(),[0xffff,0,0x03000000]).is_none());
        assert!(Adapter::from_config(Address::checked(0,0,0,0).unwrap(),[0x1234,0,0x01080000]).is_none());
    }
}
