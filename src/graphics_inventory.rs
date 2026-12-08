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
    pub interrupt:InterruptInfo,
    pub apertures:[Option<Aperture>;6],
    pub subsystem_vendor:u16,pub subsystem_device:u16,pub bars:[Bar;6],
    pub pcie:Option<u8>,pub msi:Option<u8>,pub msix:Option<u8>,
}
/// Read-only interrupt capability metadata. Firmware state is never
/// treated as ownership of a vector or an enabled interrupt route.
#[derive(Clone,Copy,Debug,PartialEq,Eq,Default)]
pub struct InterruptInfo{pub msi:Option<Msi>,pub msix:Option<Msix>}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Msi{pub vectors:u8,pub address64:bool,pub maskable:bool,pub enabled:bool}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Msix{pub vectors:u16,pub enabled:bool,pub masked:bool,table:u32,pending:u32}
impl Msix{
    pub fn locations(self,resources:&Resources)->Option<[(u64,u64);2]>{
        let span=|field:u32,len:u64|{
            let i=(field&7)as usize;let offset=u64::from(field&!7);
            let a=resources.apertures.get(i).copied().flatten()?;
            if offset.checked_add(len)?>a.len(){return None;}
            let start=a.base().checked_add(offset)?;
            Some((start,start.checked_add(len)?))
        };
        let table=span(self.table,u64::from(self.vectors)*16)?;
        let pending=span(self.pending,u64::from(self.vectors).div_ceil(64)*8)?;
        if table.0<pending.1&&pending.0<table.1{return None;}
        Some([table,pending])
    }
}
impl InterruptInfo{
    fn parse(c:&[u8;256],msi:Option<u8>,msix:Option<u8>)->Option<Self>{
        let mut out=Self::default();
        if let Some(at)=msi{
            let at=usize::from(at);
            let ctrl=u16::from_le_bytes(c.get(at+2..at+4)?.try_into().ok()?);
            let capable=(ctrl>>1)&7;let enabled_count=(ctrl>>4)&7;
            let address64=ctrl&128!=0;let maskable=ctrl&256!=0;
            if capable>5||enabled_count>capable{return None;}
            let len=(if address64{14}else{10})+if maskable{10}else{0};
            c.get(at..at+len)?;
            out.msi=Some(Msi{vectors:1u8<<capable,address64,maskable,enabled:ctrl&1!=0});
        }
        if let Some(at)=msix{
            let at=usize::from(at);
            let ctrl=u16::from_le_bytes(c.get(at+2..at+4)?.try_into().ok()?);
            let table=u32::from_le_bytes(c.get(at+4..at+8)?.try_into().ok()?);
            let pending=u32::from_le_bytes(c.get(at+8..at+12)?.try_into().ok()?);
            if table&7>5||pending&7>5{return None;}
            out.msix=Some(Msix{vectors:(ctrl&0x7ff)+1,enabled:ctrl&0x8000!=0,masked:ctrl&0x4000!=0,table,pending});
        }
        if out.msi.is_some_and(|m|m.enabled)&&out.msix.is_some_and(|m|m.enabled){return None;}
        Some(out)
    }
}
/// A firmware-reported, identity-translated memory aperture. This is
/// inventory only: it grants neither MMIO mapping nor access permission.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Aperture{base:u64,len:u64}
impl Aperture{
    pub fn base(self)->u64{self.base}
    pub fn len(self)->u64{self.len}
    pub fn parse(bar:Bar,raw:&[u8])->Option<Self>{
        let Bar::Memory{base,wide,..}=bar else{return None;};
        // UEFI PCI I/O GetBarAttributes: QWORD descriptor + End Tag.
        // Accept one identity-translated, naturally aligned memory range.
        if raw.len()!=48||raw[..4]!=[0x8a,43,0,0]||raw[46]!=0x79{return None;}
        let q=|i:usize|u64::from_le_bytes(raw[i..i+8].try_into().unwrap());
        let granularity=q(6);let minimum=q(14);let translation=q(30);let len=q(38);
        if granularity!=if wide{64}else{32}||base==0||minimum!=base||translation!=0||
            !len.is_power_of_two()||len<16||base%len!=0{return None;}
        let end=base.checked_add(len)?;
        if !wide&&end>0x1_0000_0000{return None;}
        Some(Self{base,len})
    }
    fn overlaps(self,other:Self)->bool{self.base<other.base+other.len&&other.base<self.base+self.len}
}
impl Resources{
    pub fn record_aperture(&mut self,index:usize,raw:&[u8])->bool{
        let Some(bar)=self.bars.get(index).copied()else{return false;};
        let Some(aperture)=Aperture::parse(bar,raw)else{return false;};
        if self.apertures.iter().enumerate().any(|(i,a)|i!=index&&a.is_some_and(|a|a.overlaps(aperture))){return false;}
        if self.apertures[index].is_some_and(|a|a!=aperture){return false;}
        self.apertures[index]=Some(aperture);true
    }
    pub fn apertures_complete(&self)->bool{
        self.bars.iter().zip(self.apertures.iter()).all(|(bar,a)|!matches!(bar,Bar::Memory{base,..} if *base!=0)||a.is_some())&&self.apertures.iter().any(Option::is_some)
    }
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
        Some(Self{interrupt:InterruptInfo::parse(c,msi,msix)?,apertures:[None;6],subsystem_vendor:word(0x2c),subsystem_device:word(0x2e),bars,pcie,msi,msix})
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
    #[test]fn firmware_bar_lengths_are_bounded_and_never_grant_access(){
        fn descriptor(base:u64,len:u64,wide:bool)->[u8;48]{
            let mut d=[0;48];d[..4].copy_from_slice(&[0x8a,43,0,0]);d[46]=0x79;
            for (i,v) in [(6,if wide{64u64}else{32}),(14,base),(38,len)]{d[i..i+8].copy_from_slice(&v.to_le_bytes());}d
        }
        let bar=Bar::Memory{base:0xf0000000,prefetch:false,wide:false};
        let raw=descriptor(0xf0000000,0x1000000,false);
        let a=Aperture::parse(bar,&raw).unwrap();assert_eq!(a.base(),0xf0000000);assert_eq!(a.len(),0x1000000);
        for n in 0..48{assert!(Aperture::parse(bar,&raw[..n]).is_none());}
        for (at,v) in [(6,64u64),(14,0xf1000000),(30,1),(38,0),(38,3),(38,0x20000000)]{
            let mut bad=raw;bad[at..at+8].copy_from_slice(&v.to_le_bytes());assert!(Aperture::parse(bar,&bad).is_none());
        }
        let wide=Bar::Memory{base:0x800000000,prefetch:true,wide:true};
        let b=descriptor(0x800000000,0x100000000,true);
        let mut r=Resources{interrupt:InterruptInfo::default(),subsystem_vendor:0,subsystem_device:0,bars:[bar,wide,Bar::HighHalf,bar,Bar::Absent,Bar::Absent],pcie:None,msi:None,msix:None,apertures:[None;6]};
        assert!(r.record_aperture(0,&raw));assert!(r.record_aperture(1,&b));
        assert!(!r.record_aperture(2,&b));assert!(!r.record_aperture(3,&raw));assert!(!r.apertures_complete());
        r.bars[3]=Bar::Absent;assert!(r.apertures_complete());
        let overflow=Bar::Memory{base:0xfffffffffffff000,prefetch:false,wide:true};
        assert!(Aperture::parse(overflow,&descriptor(0xfffffffffffff000,4096,true)).is_none());
    }
    #[test]fn msi_and_msix_are_bounded_and_never_enabled_by_inventory(){
        let mut c=[0u8;256];
        c[0x42..0x44].copy_from_slice(&0x0186u16.to_le_bytes());
        c[0x62..0x64].copy_from_slice(&127u16.to_le_bytes());
        c[0x64..0x68].copy_from_slice(&0x1000u32.to_le_bytes());
        c[0x68..0x6c].copy_from_slice(&0x2000u32.to_le_bytes());
        let ir=InterruptInfo::parse(&c,Some(0x40),Some(0x60)).unwrap();
        assert_eq!(ir.msi,Some(Msi{vectors:8,address64:true,maskable:true,enabled:false}));
        let x=ir.msix.unwrap();assert_eq!(x.vectors,128);
        let base=0x80000000u64;let bar=Bar::Memory{base,prefetch:false,wide:false};
        let mut raw=[0;48];raw[..4].copy_from_slice(&[0x8a,43,0,0]);raw[46]=0x79;
        for (i,v) in [(6,32u64),(14,base),(38,0x4000)]{raw[i..i+8].copy_from_slice(&v.to_le_bytes());}
        let mut r=Resources{interrupt:ir,subsystem_vendor:0,subsystem_device:0,bars:[bar,Bar::Absent,Bar::Absent,Bar::Absent,Bar::Absent,Bar::Absent],pcie:None,msi:Some(0x40),msix:Some(0x60),apertures:[None;6]};
        assert!(x.locations(&r).is_none());assert!(r.record_aperture(0,&raw));
        assert_eq!(x.locations(&r),Some([(base+0x1000,base+0x1800),(base+0x2000,base+0x2010)]));
        assert!(Msix{table:0x3800,vectors:129,..x}.locations(&r).is_none());
        assert!(Msix{pending:0x1000,..x}.locations(&r).is_none());
        assert!(Msix{table:1,..x}.locations(&r).is_none());
        c[0x42]=0x0e;assert!(InterruptInfo::parse(&c,Some(0x40),None).is_none());
        c[0x42]=1;c[0x63]=0x80;assert!(InterruptInfo::parse(&c,Some(0x40),Some(0x60)).is_none());
        assert!(InterruptInfo::parse(&c,None,Some(0xfc)).is_none());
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
