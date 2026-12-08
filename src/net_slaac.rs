//! Restricted SLAAC state for one interface and one autonomous /64.
//! Clock, multicast membership and actual TX/RX are supplied by a future NIC.
#[path="net_ipv6.rs"] mod wire;
use wire::{Ip6,Packet};
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Error{Invalid,Clock,Conflict,NoAddress,NotReady}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum AddressState{Tentative{until:u64},Preferred,Deprecated,Duplicate}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Address{pub ip:Ip6,pub state:AddressState,pub valid_until:u64,pub preferred_until:u64}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Router{pub ip:Ip6,pub until:u64}
pub struct Interface{pub link:Address,pub global:Option<Address>,pub router:Option<Router>,iid:[u8;8],last:u64}
const DAD_WAIT:u64=1000;
fn deadline(now:u64,seconds:u32)->u64{now.saturating_add(u64::from(seconds)*1000)}
impl Interface{
    pub fn new(iid:[u8;8],now:u64)->Result<Self,Error>{
        let mut prefix=[0;16];prefix[0]=0xfe;prefix[1]=0x80;
        let ip=wire::tentative_address(prefix,iid).map_err(|_|Error::Invalid)?;
        Ok(Self{link:Address{ip,state:AddressState::Tentative{until:now.saturating_add(DAD_WAIT)},valid_until:u64::MAX,preferred_until:u64::MAX},global:None,router:None,iid,last:now})
    }
    fn time(&mut self,now:u64)->Result<(),Error>{
        if now<self.last{return Err(Error::Clock)}self.last=now;Ok(())
    }
    /// Caller guarantees one successfully transmitted DAD NS and a complete
    /// observation interval (no lost receive data). Never infer DAD from time alone.
    pub fn dad_complete(&mut self,ip:Ip6,now:u64,observed:bool)->Result<(),Error>{
        self.time(now)?;
        let a=if self.link.ip==ip{&mut self.link}else{self.global.as_mut().filter(|a|a.ip==ip).ok_or(Error::NoAddress)?};
        let AddressState::Tentative{until}=a.state else{return Err(Error::NotReady)};
        if !observed||now<until||now>=a.valid_until{return Err(Error::NotReady)}
        a.state=if now<a.preferred_until{AddressState::Preferred}else{AddressState::Deprecated};
        Ok(())
    }
    /// Caller must verify received ND and exclude its own looped-back probes.
    pub fn conflict(&mut self,ip:Ip6){
        if self.link.ip==ip&&matches!(self.link.state,AddressState::Tentative{..}){self.link.state=AddressState::Duplicate}
        if let Some(a)=self.global.as_mut(){if a.ip==ip&&matches!(a.state,AddressState::Tentative{..}){a.state=AddressState::Duplicate}}
    }
    pub fn tick(&mut self,now:u64)->Result<(),Error>{
        self.time(now)?;
        if self.router.is_some_and(|r|now>=r.until){self.router=None;}
        if self.global.is_some_and(|a|now>=a.valid_until){self.global=None;}
        if let Some(a)=self.global.as_mut(){if a.state==AddressState::Preferred&&now>=a.preferred_until{a.state=AddressState::Deprecated}}
        Ok(())
    }
    /// Accept one validated RA with at most one usable autonomous prefix.
    /// No authenticated router claim; not a complete RFC 4862 lifetime implementation.
    pub fn receive_ra(&mut self,p:&Packet<'_>,now:u64)->Result<(),Error>{
        self.tick(now)?;
        if self.link.state!=AddressState::Preferred{return Err(Error::NotReady)}
        let mut all=[0;16];all[0]=0xff;all[1]=2;all[15]=1;
        if p.dst!=all&&p.dst!=self.link.ip{return Err(Error::Invalid)}
        let ra=wire::advertisement(p).map_err(|_|Error::Invalid)?;
        let mut candidate=None;
        let mut opts=ra.options;
        while !opts.is_empty(){
            let n=usize::from(opts[1])*8;
            if opts[0]==3 {
                if let Some(prefix)=wire::autonomous_prefix(&opts[..n]).map_err(|_|Error::Invalid)? {
                    if candidate.replace(prefix).is_some(){return Err(Error::Invalid)}
                }
            }
            opts=&opts[n..];
        }
        if let Some((prefix,valid,preferred))=candidate {
            let ip=wire::tentative_address(prefix,self.iid).map_err(|_|Error::Invalid)?;
            if self.global.is_some_and(|a|a.ip!=ip){return Err(Error::Conflict)}
            if let Some(a)=self.global.as_mut(){
                // Conservative restricted refresh: do not shorten a valid
                // lifetime below the two-hour floor from an unauthenticated RA.
                let proposed=deadline(now,valid);
                let remaining=a.valid_until.saturating_sub(now);
                let two_hours=7_200_000;
                a.valid_until=if u64::from(valid)*1000>two_hours||proposed>a.valid_until{proposed}
                    else if remaining<=two_hours{a.valid_until}else{now.saturating_add(two_hours)};
                a.preferred_until=deadline(now,preferred).min(a.valid_until);
                if matches!(a.state,AddressState::Preferred|AddressState::Deprecated){
                    a.state=if now<a.preferred_until{AddressState::Preferred}else{AddressState::Deprecated};
                }
            }else if valid!=0{
                self.global=Some(Address{ip,state:AddressState::Tentative{until:now.saturating_add(DAD_WAIT)},valid_until:deadline(now,valid),preferred_until:deadline(now,preferred)});
            }
        }
        if ra.lifetime!=0{self.router=Some(Router{ip:p.src,until:deadline(now,u32::from(ra.lifetime))});}
        else if self.router.is_some_and(|r|r.ip==p.src){self.router=None;}
        Ok(())
    }
    pub fn ready(&self)->bool{
        self.link.state==AddressState::Preferred&&self.global.is_some_and(|a|a.state==AddressState::Preferred)&&self.router.is_some()
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    fn ra(src:Ip6,dst:Ip6,valid:u32,preferred:u32,life:u16)->[u8;48]{
        let mut b=[0;48];b[0]=134;b[6..8].copy_from_slice(&life.to_be_bytes());
        b[16..20].copy_from_slice(&[3,4,64,0x40]);b[20..24].copy_from_slice(&valid.to_be_bytes());b[24..28].copy_from_slice(&preferred.to_be_bytes());b[32]=0x20;b[33]=1;
        let c=wire::transport_checksum(src,dst,58,&b).unwrap();b[2..4].copy_from_slice(&c.to_be_bytes());b
    }
    #[test]fn lifecycle(){
        let mut i=Interface::new([0,0,0,0,0,0,0,2],0).unwrap();let link=i.link.ip;
        assert_eq!(i.dad_complete(link,1000,false),Err(Error::NotReady));
        i.dad_complete(link,1000,true).unwrap();
        let mut src=link;src[15]=1;
        let b=ra(src,link,100,50,30);let p=Packet{src,dst:link,next:58,hop:255,payload:&b};
        i.receive_ra(&p,1001).unwrap();let global=i.global.unwrap().ip;assert!(!i.ready());
        i.dad_complete(global,2001,true).unwrap();assert!(i.ready());
        i.tick(31001).unwrap();assert!(!i.ready());assert!(i.global.is_some());
        i.tick(51001).unwrap();assert_eq!(i.global.unwrap().state,AddressState::Deprecated);
        i.tick(101001).unwrap();assert!(i.global.is_none());assert_eq!(i.tick(0),Err(Error::Clock));
    }
    #[test]fn duplicate(){
        let mut i=Interface::new([0,0,0,0,0,0,0,2],0).unwrap();let ip=i.link.ip;
        i.conflict(ip);assert_eq!(i.dad_complete(ip,1000,true),Err(Error::NotReady));assert!(!i.ready());
    }
}
