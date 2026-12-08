//! Bounded IPv6 and Neighbor Discovery wire handling. No device IO.
pub type Ip6 = [u8;16];
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Error { Truncated, Invalid, Unsupported, Checksum }
#[derive(Debug,PartialEq,Eq)]
pub struct Packet<'a>{pub src:Ip6,pub dst:Ip6,pub next:u8,pub hop:u8,pub payload:&'a[u8]}
pub fn parse(b:&[u8])->Result<Packet<'_>,Error>{
    if b.len()<40{return Err(Error::Truncated)}
    if b[0]>>4!=6{return Err(Error::Invalid)}
    let n=usize::from(u16::from_be_bytes([b[4],b[5]]));
    if n==0{return Err(Error::Unsupported)}
    if b.len()<40+n{return Err(Error::Truncated)}
    if !matches!(b[6],6|17|58){return Err(Error::Unsupported)}
    Ok(Packet{src:b[8..24].try_into().unwrap(),dst:b[24..40].try_into().unwrap(),next:b[6],hop:b[7],payload:&b[40..40+n]})
}
fn sum(b:&[u8])->u32{
    b.chunks(2).fold(0u32,|s,p|s+u32::from(u16::from_be_bytes([p[0],*p.get(1).unwrap_or(&0)])))
}
pub fn transport_checksum(src:Ip6,dst:Ip6,next:u8,b:&[u8])->Result<u16,Error>{
    if b.len()>65535{return Err(Error::Unsupported)}
    let mut s=sum(&src)+sum(&dst)+b.len() as u32+u32::from(next)+sum(b);
    while s>>16!=0{s=(s&65535)+(s>>16);}
    Ok(!(s as u16))
}
pub fn link_local(a:Ip6)->bool{a[0]==0xfe && a[1]&0xc0==0x80}
pub fn solicited_node(a:Ip6)->Ip6{
    let mut out=[0;16];out[0]=0xff;out[1]=2;out[11]=1;out[12]=0xff;
    out[13..].copy_from_slice(&a[13..]);out
}
pub fn multicast_mac(a:Ip6)->Option<[u8;6]>{
    if a[0]!=0xff{return None}
    Some([0x33,0x33,a[12],a[13],a[14],a[15]])
}
#[derive(Debug,PartialEq,Eq)]
pub struct Advertisement<'a>{pub lifetime:u16,pub managed:bool,pub other:bool,pub options:&'a[u8]}
pub fn advertisement<'a>(p:&Packet<'a>)->Result<Advertisement<'a>,Error>{
    let b=p.payload;
    if p.next!=58||p.hop!=255||!link_local(p.src){return Err(Error::Invalid)}
    if b.len()<16{return Err(Error::Truncated)}
    if b[0]!=134||b[1]!=0{return Err(Error::Invalid)}
    if transport_checksum(p.src,p.dst,58,b)?!=0{return Err(Error::Checksum)}
    let mut rest=&b[16..];
    while !rest.is_empty(){
        if rest.len()<2{return Err(Error::Truncated)}
        let n=usize::from(rest[1])*8;
        if n==0{return Err(Error::Invalid)}
        if n>rest.len(){return Err(Error::Truncated)}
        if (rest[0]==3 && n!=32)||(rest[0]==5 && n!=8)||(rest[0]==25 && (n<24 || rest[1]%2==0)){return Err(Error::Invalid)}
        rest=&rest[n..];
    }
    Ok(Advertisement{lifetime:u16::from_be_bytes([b[6],b[7]]),managed:b[5]&0x80!=0,other:b[5]&0x40!=0,options:&b[16..]})
}
/// Prefix Information option, suitable only as an input to future SLAAC/DAD.
pub fn autonomous_prefix(b:&[u8])->Result<Option<(Ip6,u32,u32)>,Error>{
    if b.len()!=32||b[0]!=3||b[1]!=4{return Err(Error::Invalid)}
    let valid=u32::from_be_bytes(b[4..8].try_into().unwrap());
    let preferred=u32::from_be_bytes(b[8..12].try_into().unwrap());
    let prefix:Ip6=b[16..32].try_into().unwrap();
    if b[2]!=64||b[3]&0x40==0||preferred>valid||link_local(prefix)||prefix[0]==0xff{return Ok(None)}
    let mut normalized=prefix;normalized[8..].fill(0);
    Ok(Some((normalized,valid,preferred)))
}
pub fn udp_payload<'a>(p:&Packet<'a>)->Result<&'a[u8],Error>{
    if p.next!=17{return Err(Error::Unsupported)}
    let b=p.payload;
    if b.len()<8{return Err(Error::Truncated)}
    if usize::from(u16::from_be_bytes([b[4],b[5]]))!=b.len()||b[6..8]==[0,0]{return Err(Error::Invalid)}
    if transport_checksum(p.src,p.dst,17,b)?!=0{return Err(Error::Checksum)}
    Ok(&b[8..])
}
/// Build the IPv6+ICMPv6 router solicitation without an Ethernet header.
/// Unspecified source is permitted before link-local DAD; no SLLA option then.
pub fn router_solicitation(src:Ip6,mac:[u8;6],out:&mut [u8;56])->Result<usize,Error>{
    if src!=[0;16]&&!link_local(src){return Err(Error::Invalid)}
    let mut dst=[0;16];dst[0]=0xff;dst[1]=2;dst[15]=2;
    let n=if src==[0;16]{8}else{16};
    *out=[0;56];out[0]=0x60;out[5]=n as u8;out[6]=58;out[7]=255;
    out[8..24].copy_from_slice(&src);out[24..40].copy_from_slice(&dst);
    out[40]=133;
    if n==16{
        if mac==[0;6]||mac[0]&1!=0{return Err(Error::Invalid)}
        out[48]=1;out[49]=1;out[50..56].copy_from_slice(&mac);
    }
    let c=transport_checksum(src,dst,58,&out[40..40+n])?;
    out[42..44].copy_from_slice(&c.to_be_bytes());
    Ok(40+n)
}
/// DAD probe: unspecified source, solicited-node multicast, no SLLA.
/// Caller must join multicast and handle reception, timing and loopback.
pub fn dad_probe(target:Ip6)->Result<[u8;64],Error>{
    if target==[0;16]||target[0]==0xff{return Err(Error::Invalid)}
    let dst=solicited_node(target);
    let mut out=[0;64];out[0]=0x60;out[5]=24;out[6]=58;out[7]=255;
    out[24..40].copy_from_slice(&dst);out[40]=135;out[48..64].copy_from_slice(&target);
    let c=transport_checksum([0;16],dst,58,&out[40..])?;
    out[42..44].copy_from_slice(&c.to_be_bytes());Ok(out)
}
/// Construct a tentative address from a normalized /64 and supplied opaque IID.
/// IID generation and DAD are separate responsibilities.
pub fn tentative_address(prefix:Ip6,iid:[u8;8])->Result<Ip6,Error>{
    if prefix[8..]!=[0;8]||prefix[0]==0xff||iid==[0;8]||prefix==[0;16]{return Err(Error::Invalid)}
    let mut out=prefix;out[8..].copy_from_slice(&iid);Ok(out)
}
/// Encode one IPv6 UDP datagram, including mandatory pseudo-header checksum.
pub fn encode_udp(src:Ip6,dst:Ip6,sport:u16,dport:u16,data:&[u8],out:&mut[u8])->Result<usize,Error>{
    if src==[0;16]||src[0]==0xff||dst==[0;16]||sport==0||dport==0||data.len()>1232{return Err(Error::Invalid)}
    let n=48+data.len();
    if out.len()<n{return Err(Error::Truncated)}
    let b=&mut out[..n];b.fill(0);b[0]=0x60;b[4..6].copy_from_slice(&((n-40)as u16).to_be_bytes());
    b[6]=17;b[7]=64;b[8..24].copy_from_slice(&src);b[24..40].copy_from_slice(&dst);
    b[40..42].copy_from_slice(&sport.to_be_bytes());b[42..44].copy_from_slice(&dport.to_be_bytes());
    b[44..46].copy_from_slice(&((n-40)as u16).to_be_bytes());b[48..].copy_from_slice(data);
    let c=transport_checksum(src,dst,17,&b[40..])?;
    b[46..48].copy_from_slice(&if c==0{65535u16}else{c}.to_be_bytes());
    Ok(n)
}
#[cfg(test)]
mod tests{
    use super::*;
    fn addresses()->(Ip6,Ip6){let mut s=[0;16];s[0]=0xfe;s[1]=0x80;s[15]=1;let mut d=[0;16];d[0]=0xff;d[1]=2;d[15]=1;(s,d)}
    #[test]fn discovery_transmit(){
        let (s,_)=addresses();let mut b=[0;56];
        let n=router_solicitation([0;16],[0;6],&mut b).unwrap();assert_eq!(n,48);
        let p=parse(&b[..n]).unwrap();assert_eq!(p.payload[0],133);assert_eq!(transport_checksum(p.src,p.dst,58,p.payload),Ok(0));
        let n=router_solicitation(s,[2,0,0,0,0,1],&mut b).unwrap();assert_eq!(n,56);
        let p=parse(&b[..n]).unwrap();assert_eq!(&p.payload[8..],&[1,1,2,0,0,0,0,1]);assert_eq!(transport_checksum(p.src,p.dst,58,p.payload),Ok(0));
        let d=dad_probe(s).unwrap();let p=parse(&d).unwrap();assert_eq!(p.src,[0;16]);assert_eq!(p.dst,solicited_node(s));assert_eq!(&p.payload[8..],&s);assert_eq!(transport_checksum(p.src,p.dst,58,p.payload),Ok(0));
        assert_eq!(dad_probe([0;16]),Err(Error::Invalid));
        let mut prefix=[0;16];prefix[0]=0xfe;prefix[1]=0x80;
        assert_eq!(tentative_address(prefix,[0,0,0,0,0,0,0,1]),Ok(s));
    }
    #[test]fn multicast(){let (s,_)=addresses();let a=solicited_node(s);assert_eq!(multicast_mac(a),Some([0x33,0x33,0xff,0,0,1]));assert_eq!(multicast_mac(s),None);}
    #[test]fn ra(){
        let (s,d)=addresses();let mut b=[0u8;48];b[0]=134;b[6..8].copy_from_slice(&1800u16.to_be_bytes());b[16..20].copy_from_slice(&[3,4,64,0x40]);b[20..24].copy_from_slice(&7200u32.to_be_bytes());b[24..28].copy_from_slice(&3600u32.to_be_bytes());b[32]=0x20;b[33]=1;
        let c=transport_checksum(s,d,58,&b).unwrap();b[2..4].copy_from_slice(&c.to_be_bytes());
        let p=Packet{src:s,dst:d,next:58,hop:255,payload:&b};let a=advertisement(&p).unwrap();assert_eq!(a.lifetime,1800);assert_eq!(autonomous_prefix(a.options).unwrap().unwrap().1,7200);
        assert_eq!(advertisement(&Packet{hop:64,..p}),Err(Error::Invalid));
        b[17]=0;b[2..4].fill(0);let c=transport_checksum(s,d,58,&b).unwrap();b[2..4].copy_from_slice(&c.to_be_bytes());
        assert_eq!(advertisement(&Packet{src:s,dst:d,next:58,hop:255,payload:&b}),Err(Error::Invalid));
    }
    #[test]fn udp_encode(){
        let (s,d)=addresses();let mut b=[0u8;1280];let n=encode_udp(s,d,53056,53,b"test",&mut b).unwrap();
        let p=parse(&b[..n]).unwrap();assert_eq!(udp_payload(&p).unwrap(),b"test");
        assert_eq!(encode_udp([0;16],d,1,53,b"x",&mut b),Err(Error::Invalid));
        assert_eq!(encode_udp(s,d,1,53,b"x",&mut b[..48]),Err(Error::Truncated));
    }
    #[test]fn udp(){
        let (s,d)=addresses();let mut b=[0u8;49];b[0]=0x60;b[5]=9;b[6]=17;b[7]=64;b[8..24].copy_from_slice(&s);b[24..40].copy_from_slice(&d);b[40..].copy_from_slice(&[0,1,0,2,0,9,0,0,42]);
        assert_eq!(udp_payload(&parse(&b).unwrap()),Err(Error::Invalid));
        let c=transport_checksum(s,d,17,&b[40..]).unwrap();b[46..48].copy_from_slice(&if c==0{65535u16}else{c}.to_be_bytes());
        assert_eq!(udp_payload(&parse(&b).unwrap()).unwrap(),&[42]);b[48]^=1;
        assert_eq!(udp_payload(&parse(&b).unwrap()),Err(Error::Checksum));
        for n in 0..49{assert!(parse(&b[..n]).is_err())}
    }
}
