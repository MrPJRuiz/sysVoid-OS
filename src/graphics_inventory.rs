//! Read-only PCI display inventory and fail-closed driver admission boundary.
//! Firmware data are copied before ExitBootServices. No BAR probing or GPU DMA.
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
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Adapter{
    pub address:Address,pub vendor:u16,pub device:u16,pub class:u16,pub revision:u8,pub interface:u8,
    pub firmware_command:u16,
}
impl Adapter{
    pub fn from_config(address:Address,config:[u32;3])->Option<Self>{
        let vendor=config[0]as u16;let device=(config[0]>>16)as u16;let class=(config[2]>>16)as u16;
        if matches!(vendor,0|0xffff)||device==0xffff||class>>8!=3{return None;}
        Some(Self{address,vendor,device,class,revision:config[2]as u8,interface:(config[2]>>8)as u8,firmware_command:config[1]as u16})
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
