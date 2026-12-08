//! Bounded DNS query/response codec (RFC 1035). No sockets or resolver trust.
//! Accept direct A/AAAA answers only; CNAME and truncation require a future resolver.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Invalid,Truncated,Unsupported,Mismatch,Overflow}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Family{V6,V4}
impl Family{fn kind(self)->u16{match self{Self::V6=>28,Self::V4=>1}}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Address{V6([u8;16]),V4([u8;4])}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Answer{pub address:Address,pub ttl:u32}
#[derive(Debug,PartialEq,Eq)]
pub struct Answers{pub entries:[Option<Answer>;8]}
fn u16_at(b:&[u8],at:usize)->Result<u16,Error>{Ok(u16::from_be_bytes(b.get(at..at+2).ok_or(Error::Truncated)?.try_into().unwrap()))}
fn wire_name(host:&str,out:&mut [u8;255])->Result<usize,Error>{
    let mut at=0;
    let host=host.strip_suffix('.').unwrap_or(host);
    for label in host.split('.'){
        let b=label.as_bytes();
        if b.is_empty()||b.len()>63||b[0]==b'-'||b[b.len()-1]==b'-'||!b.iter().all(|c|c.is_ascii_alphanumeric()||*c==b'-'){return Err(Error::Invalid)}
        if at+1+b.len()>=out.len(){return Err(Error::Overflow)}
        out[at]=b.len() as u8;at+=1;
        for c in b{out[at]=c.to_ascii_lowercase();at+=1;}
    }
    out[at]=0;Ok(at+1)
}
/// The caller must use unpredictable transaction IDs and an unpredictable source
/// port and match the source endpoint before handing responses to this codec.
pub fn query(host:&str,id:u16,family:Family,out:&mut [u8])->Result<usize,Error>{
    let mut name=[0;255];let n=wire_name(host,&mut name)?;
    let len=12+n+4;
    if out.len()<len{return Err(Error::Truncated)}
    out[..len].fill(0);out[..2].copy_from_slice(&id.to_be_bytes());
    out[2]=1;out[5]=1;out[12..12+n].copy_from_slice(&name[..n]);
    out[12+n..14+n].copy_from_slice(&family.kind().to_be_bytes());
    out[15+n]=1;Ok(len)
}
fn decode_name(b:&[u8],start:usize,out:&mut [u8;255])->Result<(usize,usize),Error>{
    let mut at=start;let mut consumed=None;let mut written=0usize;let mut jumps=0;
    loop{
        let first=*b.get(at).ok_or(Error::Truncated)?;
        if first&0xc0==0xc0{
            let second=*b.get(at+1).ok_or(Error::Truncated)?;
            let ptr=(usize::from(first&0x3f)<<8)|usize::from(second);
            // Backward pointers only; additionally bound traversal work.
            if ptr>=at||ptr<12||jumps>=16{return Err(Error::Invalid)}
            if consumed.is_none(){consumed=Some(at+2)}
            at=ptr;jumps+=1;continue
        }
        if first&0xc0!=0{return Err(Error::Unsupported)}
        let n=usize::from(first);
        if written+1+n>255{return Err(Error::Overflow)}
        out[written]=first;written+=1;at+=1;
        if n==0{return Ok((consumed.unwrap_or(at),written))}
        let data=b.get(at..at+n).ok_or(Error::Truncated)?;
        for c in data{out[written]=c.to_ascii_lowercase();written+=1;}
        at+=n;
    }
}
pub fn response(b:&[u8],id:u16,host:&str,family:Family)->Result<Answers,Error>{
    if b.len()<12{return Err(Error::Truncated)}
    if b.len()>4096{return Err(Error::Overflow)}
    if u16_at(b,0)?!=id{return Err(Error::Mismatch)}
    let flags=u16_at(b,2)?;
    if flags&0x8000==0||flags&0x7800!=0||flags&0x0200!=0||flags&0xf!=0{return Err(Error::Unsupported)}
    let qd=u16_at(b,4)?;let an=u16_at(b,6)?;let ns=u16_at(b,8)?;let ar=u16_at(b,10)?;
    if qd!=1||u32::from(an)+u32::from(ns)+u32::from(ar)>32{return Err(Error::Unsupported)}
    let mut expected=[0;255];let n=wire_name(host,&mut expected)?;
    let mut name=[0;255];let (next,got)=decode_name(b,12,&mut name)?;
    if got!=n||name[..got]!=expected[..n]||u16_at(b,next)?!=family.kind()||u16_at(b,next+2)?!=1{return Err(Error::Mismatch)}
    let mut at=next+4;let mut entries=[None;8];let mut count=0usize;
    for index in 0..u32::from(an)+u32::from(ns)+u32::from(ar){
        let (next,got)=decode_name(b,at,&mut name)?;at=next;
        let h=b.get(at..at+10).ok_or(Error::Truncated)?;
        let kind=u16::from_be_bytes([h[0],h[1]]);let class=u16::from_be_bytes([h[2],h[3]]);
        let ttl=u32::from_be_bytes(h[4..8].try_into().unwrap());
        let len=usize::from(u16::from_be_bytes([h[8],h[9]]));at+=10;
        let data=b.get(at..at+len).ok_or(Error::Truncated)?;at+=len;
        if index>=u32::from(an)||class!=1||got!=n||name[..got]!=expected[..n]{continue}
        if kind==5{return Err(Error::Unsupported)}
        if kind!=family.kind(){continue}
        let address=match family{
            Family::V6=>Address::V6(data.try_into().map_err(|_|Error::Invalid)?),
            Family::V4=>Address::V4(data.try_into().map_err(|_|Error::Invalid)?),
        };
        if count==entries.len(){return Err(Error::Overflow)}
        entries[count]=Some(Answer{address,ttl});count+=1;
    }
    if at!=b.len(){return Err(Error::Invalid)}
    Ok(Answers{entries})
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn aaaa(){
        let mut buf=[0;512];let n=query("Jarvis.example",0x4321,Family::V6,&mut buf).unwrap();
        buf[2]=0x81;buf[3]=0x80;buf[7]=1;
        let mut r=buf[..n].to_vec();
        r.extend([0xc0,12,0,28,0,1,0,0,0,60,0,16]);
        let mut addr=[0u8;16];addr[0]=0x20;addr[1]=1;addr[15]=2;r.extend(addr);
        let a=response(&r,0x4321,"jarvis.example.",Family::V6).unwrap();
        assert_eq!(a.entries[0],Some(Answer{address:Address::V6(addr),ttl:60}));
        assert_eq!(response(&r,1,"jarvis.example",Family::V6),Err(Error::Mismatch));
        assert_eq!(response(&r,0x4321,"else.example",Family::V6),Err(Error::Mismatch));
        for len in 0..r.len(){assert!(response(&r[..len],0x4321,"jarvis.example",Family::V6).is_err())}
        r[n+1]=n as u8;assert_eq!(response(&r,0x4321,"jarvis.example",Family::V6),Err(Error::Invalid));
    }
    #[test]fn a(){
        let mut buf=[0;512];let n=query("host.example",1,Family::V4,&mut buf).unwrap();
        buf[2]=0x81;buf[3]=0x80;buf[7]=1;
        let mut r=buf[..n].to_vec();r.extend([0xc0,12,0,1,0,1,0,0,0,9,0,4,192,0,2,1]);
        assert_eq!(response(&r,1,"host.example",Family::V4).unwrap().entries[0],Some(Answer{address:Address::V4([192,0,2,1]),ttl:9}));
        r[2]|=2;assert_eq!(response(&r,1,"host.example",Family::V4),Err(Error::Unsupported));
        assert_eq!(query("bad..host",1,Family::V6,&mut buf),Err(Error::Invalid));
    }
}
