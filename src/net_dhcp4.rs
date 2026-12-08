//! Bounded DHCPv4 discover/request/offer/ack codec and one initial lease state.
//! Used only when the IPv6-first connection policy permits IPv4 fallback.
//! No live timers, renewal, address conflict detection, sockets, or routing.
pub type Ip=[u8;4];
pub type Mac=[u8;6];
const COOKIE:[u8;4]=[99,130,83,99];
const ZERO:Ip=[0;4];
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Error{Bounds,Invalid,Mismatch,Unsupported,State}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Lease{pub address:Ip,pub server:Ip,pub mask:Ip,pub gateway:Option<Ip>,pub dns:Option<Ip>,pub seconds:u32}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Reply{Offer(Lease),Ack(Lease),Nak{server:Ip}}
fn unicast(a:Ip)->bool{a[0]!=0&&a[0]<224&&a[0]!=127}
fn client(mac:Mac,xid:u32)->bool{mac!=[0;6]&&mac[0]&1==0&&xid!=0}
fn prefix(mask:Ip)->bool{let n=u32::from_be_bytes(mask);n!=0&&(!n).wrapping_add(1).is_power_of_two()}
fn option(out:&mut[u8],at:&mut usize,kind:u8,bytes:&[u8])->Result<(),Error>{
    if bytes.len()>255{return Err(Error::Bounds)}
    let end=(*at).checked_add(2+bytes.len()).ok_or(Error::Bounds)?;
    let b=out.get_mut(*at..end).ok_or(Error::Bounds)?;
    b[0]=kind;b[1]=bytes.len()as u8;b[2..].copy_from_slice(bytes);*at=end;Ok(())
}
pub fn request(mac:Mac,xid:u32,offer:Option<Lease>,out:&mut[u8])->Result<usize,Error>{
    if !client(mac,xid)||offer.is_some_and(|x|!unicast(x.address)||!unicast(x.server)){return Err(Error::Invalid)}
    if out.len()<300{return Err(Error::Bounds)}
    out[..300].fill(0);out[..4].copy_from_slice(&[1,1,6,0]);out[4..8].copy_from_slice(&xid.to_be_bytes());
    out[10]=0x80;out[28..34].copy_from_slice(&mac);out[236..240].copy_from_slice(&COOKIE);
    let mut at=240;option(out,&mut at,53,&[if offer.is_some(){3}else{1}])?;
    let mut id=[1;7];id[1..].copy_from_slice(&mac);option(out,&mut at,61,&id)?;
    if let Some(x)=offer{option(out,&mut at,50,&x.address)?;option(out,&mut at,54,&x.server)?;}
    option(out,&mut at,55,&[1,3,6,51,54,58,59])?;
    option(out,&mut at,57,&576u16.to_be_bytes())?;
    *out.get_mut(at).ok_or(Error::Bounds)?=255;Ok((at+1).max(300))
}
pub fn reply(b:&[u8],mac:Mac,xid:u32)->Result<Reply,Error>{
    if b.len()<241||b.len()>1472{return Err(Error::Bounds)}
    if !client(mac,xid)||b[..3]!=[2,1,6]||b[236..240]!=COOKIE{return Err(Error::Invalid)}
    if b[4..8]!=xid.to_be_bytes()||b[28..34]!=mac{return Err(Error::Mismatch)}
    let address:Ip=b[16..20].try_into().unwrap();
    let(mut msg,mut server,mut mask,mut gateway,mut dns,mut lease)=(None,None,None,None,None,None);
    let mut at=240;let mut ended=false;
    while at<b.len(){
        let k=b[at];at+=1;if k==0{continue}if k==255{ended=true;break}
        let len=usize::from(*b.get(at).ok_or(Error::Bounds)?);at+=1;
        let v=b.get(at..at+len).ok_or(Error::Bounds)?;at+=len;
        match k{
            53 if len==1&&msg.is_none()=>msg=Some(v[0]),
            54 if len==4&&server.is_none()=>server=Some(v.try_into().unwrap()),
            1 if len==4&&mask.is_none()=>mask=Some(v.try_into().unwrap()),
            3 if len>=4&&len%4==0&&gateway.is_none()=>gateway=Some(v[..4].try_into().unwrap()),
            6 if len>=4&&len%4==0&&dns.is_none()=>dns=Some(v[..4].try_into().unwrap()),
            51 if len==4&&lease.is_none()=>lease=Some(u32::from_be_bytes(v.try_into().unwrap())),
            52=>return Err(Error::Unsupported), // option overload not supported
            53|54|1|3|6|51=>return Err(Error::Invalid),
            _=>{},
        }
    }
    if !ended{return Err(Error::Invalid)}
    let server=server.filter(|a|unicast(*a)).ok_or(Error::Invalid)?;
    let msg=msg.ok_or(Error::Invalid)?;
    if msg==6{return if address==ZERO{Ok(Reply::Nak{server})}else{Err(Error::Invalid)}}
    let mask=mask.filter(|m|prefix(*m)).ok_or(Error::Invalid)?;
    let seconds=lease.filter(|n|*n>0).ok_or(Error::Invalid)?;
    if !unicast(address)||gateway.is_some_and(|a|!unicast(a))||dns.is_some_and(|a|!unicast(a)){return Err(Error::Invalid)}
    if let Some(g)=gateway{
        if u32::from_be_bytes(g)&u32::from_be_bytes(mask)!=u32::from_be_bytes(address)&u32::from_be_bytes(mask){return Err(Error::Invalid)}
    }
    let l=Lease{address,server,mask,gateway,dns,seconds};
    match msg{2=>Ok(Reply::Offer(l)),5=>Ok(Reply::Ack(l)),_=>Err(Error::Unsupported)}
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum State{Discovering,Requesting(Lease),Tentative(Lease),Failed}
pub struct Client{pub state:State,mac:Mac,xid:u32}
impl Client{
    pub fn new(mac:Mac,xid:u32)->Result<Self,Error>{
        if !client(mac,xid){return Err(Error::Invalid)}
        Ok(Self{state:State::Discovering,mac,xid})
    }
    pub fn outgoing(&self,out:&mut[u8])->Result<usize,Error>{
        match self.state{State::Discovering=>request(self.mac,self.xid,None,out),State::Requesting(l)=>request(self.mac,self.xid,Some(l),out),_=>Err(Error::State)}
    }
    pub fn incoming(&mut self,b:&[u8])->Result<(),Error>{
        match (self.state,reply(b,self.mac,self.xid)?){
            (State::Discovering,Reply::Offer(l))=>self.state=State::Requesting(l),
            (State::Requesting(o),Reply::Ack(l))if o.address==l.address&&o.server==l.server=>self.state=State::Tentative(l),
            (State::Requesting(o),Reply::Nak{server})if server==o.server=>self.state=State::Failed,
            _=>return Err(Error::Mismatch),
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    const MAC:Mac=[2,0,0,0,0,1];
    fn response(kind:u8)->[u8;300]{
        let mut b=[0;300];b[..4].copy_from_slice(&[2,1,6,0]);b[4..8].copy_from_slice(&42u32.to_be_bytes());b[28..34].copy_from_slice(&MAC);b[236..240].copy_from_slice(&COOKIE);
        if kind!=6{b[16..20].copy_from_slice(&[192,0,2,20]);}
        let opts=[53,1,kind,54,4,192,0,2,1,1,4,255,255,255,0,3,4,192,0,2,1,6,4,192,0,2,53,51,4,0,0,14,16,255];
        b[240..240+opts.len()].copy_from_slice(&opts);b
    }
    #[test]fn dora(){
        let mut c=Client::new(MAC,42).unwrap();let mut out=[0;300];
        assert_eq!(c.outgoing(&mut out),Ok(300));assert_eq!(&out[240..243],&[53,1,1]);
        assert_eq!(c.incoming(&response(5)),Err(Error::Mismatch));
        c.incoming(&response(2)).unwrap();assert_eq!(c.outgoing(&mut out),Ok(300));assert_eq!(&out[240..243],&[53,1,3]);
        c.incoming(&response(5)).unwrap();assert!(matches!(c.state,State::Tentative(l) if l.address==[192,0,2,20]&&l.seconds==3600));assert_eq!(c.outgoing(&mut out),Err(Error::State));
    }
    #[test]fn invalid(){
        let mut b=response(2);b[4]=1;assert_eq!(reply(&b,MAC,42),Err(Error::Mismatch));
        b=response(2);b[253]=1;assert!(reply(&b,MAC,42).is_err());
        let mut c=Client::new(MAC,42).unwrap();c.incoming(&response(2)).unwrap();c.incoming(&response(6)).unwrap();assert_eq!(c.state,State::Failed);
        assert!(!prefix([255,0,255,0]));assert!(prefix([255,255,255,0]));
        for n in 0..240{assert!(reply(&response(2)[..n],MAC,42).is_err())}
    }
}
