//! Allocation-free Ethernet/ARP/IPv4/UDP wire primitives for future native NICs.
//! No IO, DMA or network activation. No IP fragmentation, VLANs or IP options.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Error { Truncated, Unsupported, Invalid, Checksum }
pub type Mac=[u8;6];
pub type Ip4=[u8;4];
fn word(b:&[u8])->u16 { u16::from_be_bytes([b[0],b[1]]) }
pub fn checksum(bytes:&[u8])->u16 {
    let mut sum=0u32;
    for pair in bytes.chunks(2) {
        sum+=u32::from(u16::from_be_bytes([pair[0],*pair.get(1).unwrap_or(&0)]));
        sum=(sum&0xffff)+(sum>>16);
    }
    !(sum as u16)
}
#[derive(Debug,PartialEq,Eq)]
pub struct Ethernet<'a> { pub dst:Mac,pub src:Mac,pub kind:u16,pub payload:&'a[u8] }
pub fn ethernet(b:&[u8])->Result<Ethernet<'_>,Error> {
    if b.len()<14 {return Err(Error::Truncated)}
    let kind=word(&b[12..14]);
    if !matches!(kind,0x0800|0x0806|0x86dd){return Err(Error::Unsupported)}
    Ok(Ethernet{dst:b[..6].try_into().unwrap(),src:b[6..12].try_into().unwrap(),kind,payload:&b[14..]})
}
#[derive(Debug,PartialEq,Eq)]
pub struct Arp {pub op:u16,pub sender_mac:Mac,pub sender_ip:Ip4,pub target_mac:Mac,pub target_ip:Ip4}
pub fn arp(b:&[u8])->Result<Arp,Error>{
    if b.len()<28{return Err(Error::Truncated)}
    if b[..6]!=[0,1,8,0,6,4]{return Err(Error::Unsupported)}
    let op=word(&b[6..8]);
    if !matches!(op,1|2){return Err(Error::Unsupported)}
    Ok(Arp{op,sender_mac:b[8..14].try_into().unwrap(),sender_ip:b[14..18].try_into().unwrap(),target_mac:b[18..24].try_into().unwrap(),target_ip:b[24..28].try_into().unwrap()})
}
pub fn arp_request(mac:Mac,ip:Ip4,target:Ip4)->[u8;60]{
    let mut b=[0;60];
    b[..6].fill(255);b[6..12].copy_from_slice(&mac);
    b[12..22].copy_from_slice(&[8,6,0,1,8,0,6,4,0,1]);
    b[22..28].copy_from_slice(&mac);b[28..32].copy_from_slice(&ip);
    b[38..42].copy_from_slice(&target);b
}
#[derive(Debug,PartialEq,Eq)]
pub struct Ipv4<'a>{pub src:Ip4,pub dst:Ip4,pub protocol:u8,pub payload:&'a[u8]}
pub fn ipv4(b:&[u8])->Result<Ipv4<'_>,Error>{
    if b.len()<20{return Err(Error::Truncated)}
    if b[0]!=0x45{return Err(Error::Unsupported)}
    let len=usize::from(word(&b[2..4]));
    if len<20{return Err(Error::Invalid)}
    if len>b.len(){return Err(Error::Truncated)}
    if word(&b[6..8])&0xbfff!=0{return Err(Error::Unsupported)}
    if b[8]==0{return Err(Error::Invalid)}
    if checksum(&b[..20])!=0{return Err(Error::Checksum)}
    Ok(Ipv4{src:b[12..16].try_into().unwrap(),dst:b[16..20].try_into().unwrap(),protocol:b[9],payload:&b[20..len]})
}
#[derive(Debug,PartialEq,Eq)]
pub struct Udp<'a>{pub src:u16,pub dst:u16,pub payload:&'a[u8]}
pub fn udp<'a>(ip:&Ipv4<'a>)->Result<Udp<'a>,Error>{
    if ip.protocol!=17{return Err(Error::Unsupported)}
    let b=ip.payload;
    if b.len()<8{return Err(Error::Truncated)}
    let len=usize::from(word(&b[4..6]));
    if len<8||len!=b.len()||len>65515{return Err(Error::Invalid)}
    // IPv4 permits a zero UDP checksum. Otherwise verify the pseudoheader.
    if word(&b[6..8])!=0 {
        let mut pseudo=[0u8;12];
        pseudo[..4].copy_from_slice(&ip.src);pseudo[4..8].copy_from_slice(&ip.dst);
        pseudo[9]=17;pseudo[10..12].copy_from_slice(&(len as u16).to_be_bytes());
        let sum=u32::from(!checksum(&pseudo))+u32::from(!checksum(b));
        if (sum&0xffff)+(sum>>16)!=0xffff{return Err(Error::Checksum)}
    }
    Ok(Udp{src:word(b),dst:word(&b[2..4]),payload:&b[8..]})
}
/// Encode an unfragmented IPv4 UDP datagram with both checksums.
/// An unspecified source is admitted only for DHCP client broadcasts.
pub fn encode_udp(src:Ip4,dst:Ip4,sport:u16,dport:u16,data:&[u8],out:&mut[u8])->Result<usize,Error>{
    if sport==0||dport==0||dst==[0;4]||data.len()>1472||
        (src==[0;4]&&(dst!=[255;4]||sport!=68||dport!=67)){return Err(Error::Invalid)}
    let n=28+data.len();if out.len()<n{return Err(Error::Truncated)}
    let b=&mut out[..n];b.fill(0);b[0]=0x45;b[2..4].copy_from_slice(&(n as u16).to_be_bytes());
    b[6]=0x40;b[8]=64;b[9]=17;b[12..16].copy_from_slice(&src);b[16..20].copy_from_slice(&dst);
    let c=checksum(&b[..20]);b[10..12].copy_from_slice(&c.to_be_bytes());
    b[20..22].copy_from_slice(&sport.to_be_bytes());b[22..24].copy_from_slice(&dport.to_be_bytes());b[24..26].copy_from_slice(&((n-20)as u16).to_be_bytes());b[28..].copy_from_slice(data);
    let mut pseudo=[0u8;12];pseudo[..4].copy_from_slice(&src);pseudo[4..8].copy_from_slice(&dst);pseudo[9]=17;pseudo[10..12].copy_from_slice(&((n-20)as u16).to_be_bytes());
    let sum=u32::from(!checksum(&pseudo))+u32::from(!checksum(&b[20..]));
    let c=!(((sum&0xffff)+(sum>>16))as u16);
    b[26..28].copy_from_slice(&(if c==0{65535}else{c}).to_be_bytes());Ok(n)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn arp_roundtrip(){
        let mac=[2,0,0,0,0,1];let ip=[192,168,1,2];let target=[192,168,1,1];
        let frame=arp_request(mac,ip,target);let eth=ethernet(&frame).unwrap();
        assert_eq!(eth.kind,0x806);assert_eq!(eth.dst,[255;6]);
        assert_eq!(arp(eth.payload).unwrap(),Arp{op:1,sender_mac:mac,sender_ip:ip,target_mac:[0;6],target_ip:target});
        for len in 0..42 {assert!(ethernet(&frame[..len]).and_then(|e|arp(e.payload)).is_err())}
    }
    #[test]fn ip_udp(){
        let mut b=[0u8;31];
        b[..20].copy_from_slice(&[0x45,0,0,31,0,0,0x40,0,64,17,0,0,192,168,1,2,192,168,1,1]);
        let sum=checksum(&b[..20]);b[10..12].copy_from_slice(&sum.to_be_bytes());
        b[20..].copy_from_slice(&[0,68,0,67,0,11,0,0,1,2,3]);
        let ip=ipv4(&b).unwrap();assert_eq!(udp(&ip).unwrap().payload,&[1,2,3]);
        let mut pseudo=[0u8;23];pseudo[..4].copy_from_slice(&ip.src);pseudo[4..8].copy_from_slice(&ip.dst);
        pseudo[9]=17;pseudo[10..12].copy_from_slice(&11u16.to_be_bytes());pseudo[12..].copy_from_slice(&b[20..]);
        let c=checksum(&pseudo);b[26..28].copy_from_slice(&c.to_be_bytes());
        assert!(udp(&ipv4(&b).unwrap()).is_ok());b[30]^=1;
        assert_eq!(udp(&ipv4(&b).unwrap()),Err(Error::Checksum));
        b[6]=0x20;assert_eq!(ipv4(&b),Err(Error::Unsupported));
    }
    #[test]fn encode_dhcp(){
        let mut b=[0u8;128];let n=encode_udp([0;4],[255;4],68,67,b"odd",&mut b).unwrap();
        let ip=ipv4(&b[..n]).unwrap();let u=udp(&ip).unwrap();
        assert_eq!((u.src,u.dst,u.payload),(68,67,&b"odd"[..]));assert_ne!(&b[26..28],&[0,0]);
        b[n-1]^=1;assert_eq!(udp(&ipv4(&b[..n]).unwrap()),Err(Error::Checksum));
        assert_eq!(encode_udp([0;4],[255;4],1,53,b"x",&mut b),Err(Error::Invalid));
    }
    #[test]fn malformed(){
        for n in 0..20 {assert_eq!(ipv4(&[0;20][..n]),Err(Error::Truncated))}
        assert_eq!(ethernet(&[0;14]),Err(Error::Unsupported));
        assert_eq!(checksum(&[0x12,0x34,0x56]),0x97cb);
    }
}
