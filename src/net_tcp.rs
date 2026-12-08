//! Restricted TCP/IPv6 segment codec and active-open state for the test stack.
//! No retransmission, stream reassembly, congestion control or production sockets.
#[cfg(test)]
#[path="net_ipv6.rs"] mod net_ipv6;
#[cfg(not(test))]
use crate::net_ipv6;
use net_ipv6::{Ip6,Packet};
pub const SYN:u8=2;
pub const ACK:u8=16;
pub const RST:u8=4;
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Error{Invalid,Unsupported,Checksum,Truncated,State,Rejected}
#[derive(Debug,PartialEq,Eq)]
pub struct Segment<'a>{pub src:u16,pub dst:u16,pub seq:u32,pub ack:u32,pub flags:u8,pub window:u16,pub data:&'a[u8]}
pub fn decode<'a>(p:&Packet<'a>)->Result<Segment<'a>,Error>{
    let b=p.payload;
    if p.next!=6{return Err(Error::Unsupported)}
    if b.len()<20{return Err(Error::Truncated)}
    if b[12]!=0x50||b[13]&!(SYN|ACK|RST|1|8)!=0||b[18..20]!=[0,0]{return Err(Error::Unsupported)}
    if net_ipv6::transport_checksum(p.src,p.dst,6,b).map_err(|_|Error::Invalid)?!=0{return Err(Error::Checksum)}
    let u16at=|i:usize|u16::from_be_bytes(b[i..i+2].try_into().unwrap());
    let u32at=|i:usize|u32::from_be_bytes(b[i..i+4].try_into().unwrap());
    if u16at(0)==0||u16at(2)==0{return Err(Error::Invalid)}
    Ok(Segment{src:u16at(0),dst:u16at(2),seq:u32at(4),ack:u32at(8),flags:b[13],window:u16at(14),data:&b[20..]})
}
pub fn encode(src:Ip6,dst:Ip6,s:&Segment<'_>,out:&mut[u8])->Result<usize,Error>{
    if src==[0;16]||dst==[0;16]||src[0]==0xff||dst[0]==0xff||s.src==0||s.dst==0||s.data.len()>1220||s.flags&!(SYN|ACK|RST|1|8)!=0{return Err(Error::Invalid)}
    let n=60+s.data.len();if out.len()<n{return Err(Error::Truncated)}
    let b=&mut out[..n];b.fill(0);b[0]=0x60;b[4..6].copy_from_slice(&((n-40)as u16).to_be_bytes());b[6]=6;b[7]=64;b[8..24].copy_from_slice(&src);b[24..40].copy_from_slice(&dst);
    b[40..42].copy_from_slice(&s.src.to_be_bytes());b[42..44].copy_from_slice(&s.dst.to_be_bytes());b[44..48].copy_from_slice(&s.seq.to_be_bytes());b[48..52].copy_from_slice(&s.ack.to_be_bytes());b[52]=0x50;b[53]=s.flags;b[54..56].copy_from_slice(&s.window.to_be_bytes());b[60..].copy_from_slice(s.data);
    let c=net_ipv6::transport_checksum(src,dst,6,&b[40..]).map_err(|_|Error::Invalid)?;
    b[56..58].copy_from_slice(&c.to_be_bytes());Ok(n)
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum State{SynSent,Established,Failed}
pub struct Open{pub state:State,local:u16,remote:u16,next:u32,unacked:u32,peer_window:u16,pub recv_next:u32}
impl Open{
    pub fn start(local:u16,remote:u16,isn:u32)->Result<Self,Error>{
        if local==0||remote==0{return Err(Error::Invalid)}
        Ok(Self{state:State::SynSent,local,remote,next:isn.wrapping_add(1),unacked:isn,peer_window:0,recv_next:0})
    }
    pub fn syn(&self)->Result<Segment<'static>,Error>{
        if self.state!=State::SynSent{return Err(Error::State)}
        Ok(Segment{src:self.local,dst:self.remote,seq:self.next.wrapping_sub(1),ack:0,flags:SYN,window:4096,data:&[]})
    }
    pub fn accept(&mut self,s:&Segment<'_>)->Result<Segment<'static>,Error>{
        if self.state!=State::SynSent{return Err(Error::State)}
        if s.src!=self.remote||s.dst!=self.local||s.ack!=self.next{return Err(Error::Rejected)}
        if s.flags==(RST|ACK){self.state=State::Failed;return Err(Error::Rejected)}
        if s.flags!=(SYN|ACK)||!s.data.is_empty(){return Err(Error::Rejected)}
        self.recv_next=s.seq.wrapping_add(1);self.unacked=s.ack;self.peer_window=s.window;self.state=State::Established;
        Ok(Segment{src:self.local,dst:self.remote,seq:self.next,ack:self.recv_next,flags:ACK,window:4096,data:&[]})
    }
    /// Single outstanding test payload. Refuse a second segment until acknowledged.
    pub fn send<'a>(&mut self,data:&'a[u8])->Result<Segment<'a>,Error>{
        if self.state!=State::Established||self.unacked!=self.next{return Err(Error::State)}
        if data.is_empty()||data.len()>1220||data.len()>usize::from(self.peer_window){return Err(Error::Invalid)}
        let seq=self.next;self.next=self.next.wrapping_add(data.len() as u32);
        Ok(Segment{src:self.local,dst:self.remote,seq,ack:self.recv_next,flags:ACK|8,window:4096,data})
    }
    /// Accept only the exact next peer data and complete acknowledgment.
    /// No buffering/reordering; caller validates addresses and consumes data.
    pub fn receive_data(&mut self,s:&Segment<'_>)->Result<Segment<'static>,Error>{
        if self.state!=State::Established{return Err(Error::State)}
        if s.src!=self.remote||s.dst!=self.local||s.seq!=self.recv_next||s.ack!=self.next||
            !matches!(s.flags,16|24)||s.data.is_empty()||s.data.len()>4096{return Err(Error::Rejected)}
        self.unacked=s.ack;self.peer_window=s.window;self.recv_next=self.recv_next.wrapping_add(s.data.len() as u32);
        Ok(Segment{src:self.local,dst:self.remote,seq:self.next,ack:self.recv_next,flags:ACK,window:4096,data:&[]})
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn handshake(){
        let mut o=Open::start(53057,443,u32::MAX).unwrap();assert_eq!(o.syn().unwrap().seq,u32::MAX);
        let mut r=Segment{src:443,dst:53057,seq:77,ack:1,flags:SYN|ACK,window:4096,data:&[]};
        assert_eq!(o.accept(&r),Err(Error::Rejected));r.ack=0;
        let a=o.accept(&r).unwrap();assert_eq!((a.seq,a.ack,a.flags),(0,78,ACK));assert_eq!(o.state,State::Established);
        assert_eq!(o.accept(&r),Err(Error::State));
    }
    #[test]fn one_payload(){
        let mut o=Open::start(1000,443,100).unwrap();
        o.accept(&Segment{src:443,dst:1000,seq:500,ack:101,flags:SYN|ACK,window:4,data:&[]}).unwrap();
        assert_eq!(o.send(b"12345"),Err(Error::Invalid));
        let s=o.send(b"ping").unwrap();assert_eq!((s.seq,s.ack),(101,501));
        assert_eq!(o.send(b"x"),Err(Error::State));
        let mut r=Segment{src:443,dst:1000,seq:501,ack:104,flags:ACK|8,window:4,data:b"pong"};
        assert_eq!(o.receive_data(&r),Err(Error::Rejected));r.ack=105;
        let a=o.receive_data(&r).unwrap();assert_eq!((a.seq,a.ack),(105,505));
        assert_eq!(o.receive_data(&r),Err(Error::Rejected));assert!(o.send(b"x").is_ok());
    }
    #[test]fn wire(){
        let mut s=[0u8;16];s[0]=0xfe;s[1]=0x80;s[15]=1;let mut d=s;d[15]=2;
        let o=Open::start(53057,443,123).unwrap();let syn=o.syn().unwrap();let mut b=[0u8;128];
        let n=encode(s,d,&syn,&mut b).unwrap();assert_eq!(decode(&net_ipv6::parse(&b[..n]).unwrap()).unwrap(),syn);
        b[44]^=1;assert_eq!(decode(&net_ipv6::parse(&b[..n]).unwrap()),Err(Error::Checksum));
    }
}
