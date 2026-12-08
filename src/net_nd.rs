//! IPv6 Neighbor Discovery NS/NA wire validation and bounded neighbor resolution.
#[cfg(test)]
#[path="net_ipv6.rs"] mod net_ipv6;
#[cfg(not(test))]
use crate::net_ipv6;
use net_ipv6::{Ip6,Packet};
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Error{Invalid,Checksum,Truncated,Unsupported}
pub type Mac=[u8;6];
fn unicast_mac(m:Mac)->bool{m!=[0;6]&&m[0]&1==0}
fn target_ok(a:Ip6)->bool{a!=[0;16]&&a[0]!=0xff}
fn link_option(mut bytes:&[u8],kind:u8)->Result<Option<Mac>,Error>{
    let mut result=None;
    while !bytes.is_empty(){
        if bytes.len()<2{return Err(Error::Truncated)}
        let n=usize::from(bytes[1])*8;
        if n==0{return Err(Error::Invalid)}
        let node=bytes.get(..n).ok_or(Error::Truncated)?;
        if node[0]==kind {
            if n!=8||result.is_some(){return Err(Error::Invalid)}
            let mac:Mac=node[2..8].try_into().unwrap();
            if !unicast_mac(mac){return Err(Error::Invalid)}
            result=Some(mac);
        }
        bytes=&bytes[n..];
    }
    Ok(result)
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Advertisement{pub target:Ip6,pub mac:Option<Mac>,pub solicited:bool,pub override_existing:bool,pub router:bool}
pub fn advertisement(p:&Packet<'_>)->Result<Advertisement,Error>{
    if p.next!=58||p.hop!=255||!target_ok(p.src){return Err(Error::Invalid)}
    let b=p.payload;
    if b.len()<24{return Err(Error::Truncated)}
    if b[0]!=136||b[1]!=0{return Err(Error::Invalid)}
    if net_ipv6::transport_checksum(p.src,p.dst,58,b).map_err(|_|Error::Invalid)?!=0{return Err(Error::Checksum)}
    let target=b[8..24].try_into().unwrap();let solicited=b[4]&0x40!=0;
    if !target_ok(target)||(solicited&&p.dst[0]==0xff){return Err(Error::Invalid)}
    Ok(Advertisement{target,mac:link_option(&b[24..],2)?,solicited,override_existing:b[4]&0x20!=0,router:b[4]&0x80!=0})
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Solicitation{pub target:Ip6,pub mac:Option<Mac>,pub dad:bool}
pub fn solicitation(p:&Packet<'_>)->Result<Solicitation,Error>{
    if p.next!=58||p.hop!=255||p.src[0]==0xff{return Err(Error::Invalid)}
    let b=p.payload;
    if b.len()<24{return Err(Error::Truncated)}
    if b[0]!=135||b[1]!=0{return Err(Error::Invalid)}
    if net_ipv6::transport_checksum(p.src,p.dst,58,b).map_err(|_|Error::Invalid)?!=0{return Err(Error::Checksum)}
    let target=b[8..24].try_into().unwrap();let dad=p.src==[0;16];let mac=link_option(&b[24..],1)?;
    if !target_ok(target)||(dad&&(mac.is_some()||p.dst!=net_ipv6::solicited_node(target))){return Err(Error::Invalid)}
    Ok(Solicitation{target,mac,dad})
}
/// Multicast resolution request from an already assigned address.
pub fn resolve(src:Ip6,target:Ip6,mac:Mac)->Result<[u8;72],Error>{
    if !target_ok(src)||!target_ok(target)||!unicast_mac(mac){return Err(Error::Invalid)}
    let dst=net_ipv6::solicited_node(target);let mut b=[0;72];
    b[0]=0x60;b[5]=32;b[6]=58;b[7]=255;b[8..24].copy_from_slice(&src);b[24..40].copy_from_slice(&dst);
    b[40]=135;b[48..64].copy_from_slice(&target);b[64]=1;b[65]=1;b[66..72].copy_from_slice(&mac);
    let c=net_ipv6::transport_checksum(src,dst,58,&b[40..]).map_err(|_|Error::Invalid)?;
    b[42..44].copy_from_slice(&c.to_be_bytes());Ok(b)
}
/// Single pending query. No unsolicited cache updates; no trust assertion.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Pending{pub local:Ip6,pub target:Ip6,pub expires:u64}
impl Pending{
    pub fn accept(&self,p:&Packet<'_>,ether_src:Mac,now:u64)->Result<Mac,Error>{
        if now>=self.expires||p.dst!=self.local||p.src!=self.target{return Err(Error::Invalid)}
        let a=advertisement(p)?;
        if !a.solicited||a.target!=self.target||a.mac!=Some(ether_src){return Err(Error::Invalid)}
        Ok(ether_src)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    fn ip(n:u8)->Ip6{let mut a=[0;16];a[0]=0xfe;a[1]=0x80;a[15]=n;a}
    #[test]fn ns(){
        let b=resolve(ip(1),ip(2),[2,0,0,0,0,1]).unwrap();
        let p=net_ipv6::parse(&b).unwrap();let s=solicitation(&p).unwrap();assert_eq!(s.target,ip(2));assert!(!s.dad);
        let d=net_ipv6::dad_probe(ip(2)).unwrap();assert!(solicitation(&net_ipv6::parse(&d).unwrap()).unwrap().dad);
    }
    #[test]fn na(){
        let m=[2,0,0,0,0,2];let mut b=[0u8;32];b[0]=136;b[4]=0x60;b[8..24].copy_from_slice(&ip(2));b[24]=2;b[25]=1;b[26..].copy_from_slice(&m);
        let c=net_ipv6::transport_checksum(ip(2),ip(1),58,&b).unwrap();b[2..4].copy_from_slice(&c.to_be_bytes());
        let p=Packet{src:ip(2),dst:ip(1),hop:255,next:58,payload:&b};
        let pending=Pending{local:ip(1),target:ip(2),expires:10};
        assert_eq!(pending.accept(&p,m,9),Ok(m));assert_eq!(pending.accept(&p,m,10),Err(Error::Invalid));assert!(pending.accept(&p,[2;6],9).is_err());
        assert!(advertisement(&Packet{hop:64,..p}).is_err());
    }
}
