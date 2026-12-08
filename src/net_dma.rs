//! Network DMA admission and teardown contract. No hardware operations.
//! A backend must prove that each IOVA maps only the pinned pages of its
//! exclusive requester domain. This model cannot itself verify a live IOMMU.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Error { State, Range, Overlap, Unverified, UnsafeRelease }
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Access { Read, Write, Both }
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Mapping {pub iova:u64,pub phys:u64,pub pages:u32,pub access:Access}
impl Mapping {
    fn end(self,physical:bool)->Option<u64>{
        let base=if physical{self.phys}else{self.iova};
        if base==0||base%4096!=0||self.pages==0{return None}
        base.checked_add(u64::from(self.pages)*4096)
    }
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Requester {pub segment:u16,pub bus:u8,pub slot:u8,pub function:u8}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum State { Offline, Mapped, Running, Quiesced, Faulted, Released }
pub struct Domain {requester:Requester,maps:[Option<Mapping>;8],state:State}
impl Domain {
    pub fn new(requester:Requester)->Result<Self,Error>{
        if requester.slot>=32||requester.function>=8{return Err(Error::Range)}
        Ok(Self{requester,maps:[None;8],state:State::Offline})
    }
    pub fn state(&self)->State{self.state}
    pub fn requester(&self)->Requester{self.requester}
    pub fn add(&mut self,m:Mapping)->Result<(),Error>{
        if self.state!=State::Offline{return Err(Error::State)}
        let ie=m.end(false).ok_or(Error::Range)?;let pe=m.end(true).ok_or(Error::Range)?;
        for old in self.maps.iter().flatten(){
            if (m.iova<old.end(false).unwrap()&&old.iova<ie)||(m.phys<old.end(true).unwrap()&&old.phys<pe){return Err(Error::Overlap)}
        }
        *self.maps.iter_mut().find(|s|s.is_none()).ok_or(Error::Range)?=Some(m);Ok(())
    }
    pub fn covers(&self,base:u64,len:u64,required:Access)->bool{
        if len==0{return false}
        let Some(end)=base.checked_add(len)else{return false};
        self.maps.iter().flatten().any(|m|base>=m.iova&&end<=m.end(false).unwrap()&&(m.access==required||m.access==Access::Both))
    }
    /// These are backend assertions for a future driver, not hardware proof.
    pub fn mapped(&mut self,exclusive_domain:bool,pinned:bool,invalidated:bool)->Result<(),Error>{
        if self.state!=State::Offline{return Err(Error::State)}
        if !exclusive_domain||!pinned||!invalidated||self.maps.iter().all(Option::is_none){return Err(Error::Unverified)}
        self.state=State::Mapped;Ok(())
    }
    pub fn start(&mut self,rings_ready:bool)->Result<(),Error>{
        if self.state!=State::Mapped{return Err(Error::State)}
        if !rings_ready{return Err(Error::Unverified)}
        self.state=State::Running;Ok(())
    }
    pub fn quiesce(&mut self,engines_stopped:bool,bus_master_disabled:bool)->Result<(),Error>{
        if !matches!(self.state,State::Running|State::Mapped|State::Faulted){return Err(Error::State)}
        if !engines_stopped||!bus_master_disabled{self.state=State::Faulted;return Err(Error::UnsafeRelease)}
        self.state=State::Quiesced;Ok(())
    }
    pub fn release(&mut self,unmapped:bool,iotlb_invalidated:bool)->Result<(),Error>{
        if self.state!=State::Quiesced{return Err(Error::UnsafeRelease)}
        if !unmapped||!iotlb_invalidated{return Err(Error::UnsafeRelease)}
        self.maps.fill(None);self.state=State::Released;Ok(())
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    fn domain()->Domain{Domain::new(Requester{segment:0,bus:3,slot:0,function:0}).unwrap()}
    fn map()->Mapping{Mapping{iova:0x10000,phys:0x100000,pages:2,access:Access::Both}}
    #[test]fn lifecycle(){
        let mut d=domain();d.add(map()).unwrap();
        assert_eq!(d.start(true),Err(Error::State));
        assert_eq!(d.mapped(true,true,false),Err(Error::Unverified));
        d.mapped(true,true,true).unwrap();d.start(true).unwrap();
        assert_eq!(d.release(true,true),Err(Error::UnsafeRelease));
        assert_eq!(d.quiesce(true,false),Err(Error::UnsafeRelease));assert_eq!(d.state(),State::Faulted);
        d.quiesce(true,true).unwrap();assert_eq!(d.release(true,false),Err(Error::UnsafeRelease));
        d.release(true,true).unwrap();assert_eq!(d.state(),State::Released);assert!(!d.covers(0x10000,1,Access::Read));
    }
    #[test]fn mappings(){
        let mut d=domain();let m=map();d.add(m).unwrap();
        assert!(d.covers(0x10000,8192,Access::Write));assert!(!d.covers(0x11000,8192,Access::Read));
        assert_eq!(d.add(Mapping{iova:0x20000,..m}),Err(Error::Overlap));
        assert_eq!(d.add(Mapping{phys:0x200000,..m}),Err(Error::Overlap));
        assert_eq!(d.add(Mapping{iova:u64::MAX-4095,..m}),Err(Error::Range));
        d.add(Mapping{iova:0x20000,phys:0x200000,pages:1,access:Access::Read}).unwrap();
        assert!(!d.covers(0x20000,1,Access::Write));assert!(d.covers(0x20000,1,Access::Read));
    }
}
