//! Bounded parser for one firmware PXE child path. No device access.
pub const MAX_PATH:usize=512;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Family{V4,V6}
#[derive(Debug,PartialEq,Eq)]
pub struct Path<'a>{pub parent:&'a[u8],pub family:Family}
pub fn parse(raw:&[u8])->Option<Path<'_>>{
    if raw.len()>MAX_PATH{return None}
    let mut at=0usize;let mut mac=false;
    while at<raw.len(){
        let h=raw.get(at..at+4)?;
        let n=usize::from(u16::from_le_bytes([h[2],h[3]]));
        if n<4{return None}
        let end=at.checked_add(n)?;
        let node=raw.get(at..end)?;
        if h[0]==0x7f{return None}
        if (h[0],h[1])==(3,11){
            if n!=37||mac{return None}
            mac=true;
        }
        if h[0]==3&&matches!(h[1],12|13){
            let family=if h[1]==12&&n==27{Family::V4}else if h[1]==13&&n==60{Family::V6}else{return None};
            if !mac||raw.get(end..)!=Some(&[0x7f,0xff,4,0][..]){return None}
            return Some(Path{parent:&raw[..at],family})
        }
        if node.is_empty(){return None}
        at=end;
    }
    None
}
#[cfg(test)]
mod tests{
    use super::*;
    fn path(f:Family)->Vec<u8>{
        let mut v=vec![3,11,37,0];v.extend([0;33]);
        let (sub,len)=if f==Family::V4{(12,27)}else{(13,60)};
        v.extend([3,sub,len,0]);v.extend(vec![0;len as usize-4]);v.extend([0x7f,0xff,4,0]);v
    }
    #[test]fn pair(){
        let a=path(Family::V4);let b=path(Family::V6);
        let p=parse(&a).unwrap();let q=parse(&b).unwrap();
        assert_eq!(p.parent,q.parent);assert_eq!(p.family,Family::V4);assert_eq!(q.family,Family::V6);
        for n in 0..b.len(){assert!(parse(&b[..n]).is_none())}
        let mut other=b.clone();other[4]=2;assert_ne!(parse(&other).unwrap().parent,p.parent);
        let mut malformed=b;malformed[39]=0;assert!(parse(&malformed).is_none());
    }
}
