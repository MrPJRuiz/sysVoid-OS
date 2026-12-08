//! Installer-facing, offline GPU driver selection. Profiles are not drivers.
//! No profile can grant MMIO, DMA, IRQ or executable loading authority.
use crate::graphics_inventory::{Adapter, Catalog, Family};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Profile{Nvidia,Amd,Intel}
impl Profile{
    pub const ALL:[Self;3]=[Self::Nvidia,Self::Amd,Self::Intel];
    pub fn id(self)->&'static str{match self{Self::Nvidia=>"nvidia",Self::Amd=>"amd",Self::Intel=>"intel"}}
    pub fn vendor(self)->u16{match self{Self::Nvidia=>0x10de,Self::Amd=>0x1002,Self::Intel=>0x8086}}
    pub fn manifest(self)->&'static str{match self{
        Self::Nvidia=>include_str!("../drivers/gpu/nvidia.profile"),
        Self::Amd=>include_str!("../drivers/gpu/amd.profile"),
        Self::Intel=>include_str!("../drivers/gpu/intel.profile"),
    }}
    pub fn matches(adapter:Adapter)->Option<Self>{
        match adapter.family(){Family::Nvidia=>Some(Self::Nvidia),Family::Amd=>Some(Self::Amd),Family::Intel=>Some(Self::Intel),_=>None}
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum DisplayMode{FirmwareFramebuffer,NoQualifiedDisplay}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct InstallPlan{pub detected:[bool;3],pub inventory_complete:bool,pub display:DisplayMode}
impl InstallPlan{
    pub fn from_inventory(catalog:&Catalog,framebuffer:bool)->Self{
        let mut detected=[false;3];
        for a in catalog.iter(){
            if let Some(p)=Profile::matches(*a){detected[p as usize]=true;}
        }
        Self{detected,inventory_complete:catalog.complete(),
            display:if framebuffer{DisplayMode::FirmwareFramebuffer}else{DisplayMode::NoQualifiedDisplay}}
    }
    /// Every installer medium contains all profiles, including on systems
    /// with no matching adapter. Never auto-install or activate a driver
    /// merely because its vendor was detected.
    pub fn bundled(&self)->[Profile;3]{Profile::ALL}
    pub fn physical_acceleration(&self)->bool{false}
    pub fn detected(&self,p:Profile)->bool{self.detected[p as usize]}
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::graphics_inventory::Address;
    fn adapter(vendor:u16,device:u16,bus:usize)->Adapter{
        Adapter::from_config(Address::checked(0,bus,0,0).unwrap(),[(u32::from(device)<<16)|u32::from(vendor),0,0x03000000]).unwrap()
    }
    #[test]fn offline_all_vendor_profiles_and_hybrid_selection(){
        let mut c=Catalog::default();
        assert_eq!(InstallPlan::from_inventory(&c,false).bundled(),Profile::ALL);
        assert!(c.record(adapter(0x8086,0x56a0,0)));
        assert!(c.record(adapter(0x10de,0x2204,1)));
        assert!(c.record(adapter(0x1002,0x744c,2)));
        assert!(c.record(adapter(0x1af4,0x1050,3)));
        let p=InstallPlan::from_inventory(&c,true);
        assert_eq!(p.detected,[true;3]);assert!(p.inventory_complete);
        assert_eq!(p.display,DisplayMode::FirmwareFramebuffer);
        assert!(!p.physical_acceleration());
        c.mark_incomplete();assert!(!InstallPlan::from_inventory(&c,false).inventory_complete);
        assert_eq!(InstallPlan::from_inventory(&c,false).display,DisplayMode::NoQualifiedDisplay);
    }
    #[test]fn profiles_are_embedded_and_explicitly_non_executable(){
        for p in Profile::ALL{
            let mut id=false;let mut vendor=false;let mut disabled=false;let mut none=false;
            for line in p.manifest().lines(){
                if let Some(v)=line.strip_prefix("id="){assert_eq!(v,p.id());id=true;}
                if let Some(v)=line.strip_prefix("vendor="){assert_eq!(u16::from_str_radix(v,16),Ok(p.vendor()));vendor=true;}
                if line=="activation=disabled"{disabled=true;}
                if line=="payload=none"{none=true;}
            }
            assert!(id&&vendor&&disabled&&none);
        }
    }
}
