//! Bounded, offline PCI BAR and aperture admission for network endpoints.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Bar { Unused, Io(u32), Memory{base:u64,wide:bool,prefetch:bool}, Upper }
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Aperture { pub base:u64, pub length:u64 }
pub fn bars(raw:[u32;6])->Option<[Bar;6]>{
    let mut out=[Bar::Unused;6];let mut i=0;
    while i<6 {
        let v=raw[i];if v==u32::MAX{return None}
        if v==0 {i+=1;continue}
        if v&1!=0 {
            if v&2!=0{return None}
            out[i]=Bar::Io(v&!3);
        }else{
            let wide=match (v>>1)&3 {0=>false,2=>true,_=>return None};
            let mut base=u64::from(v&!15);
            if wide {if i==5{return None}base|=u64::from(raw[i+1])<<32;out[i+1]=Bar::Upper;}
            out[i]=Bar::Memory{base,wide,prefetch:v&8!=0};
            if wide{i+=1;}
        }
        i+=1;
    }
    Some(out)
}
/// UEFI PCI I/O GetBarAttributes single QWORD memory descriptor + end tag.
/// This reports an aperture only; it does not authorize mapping or register access.
pub fn aperture(bar:Bar,raw:&[u8])->Option<Aperture>{
    let Bar::Memory{base,wide,..}=bar else{return None};
    if raw.len()!=48||raw[..4]!=[0x8a,43,0,0]||raw[46]!=0x79{return None}
    let q=|i:usize|u64::from_le_bytes(raw[i..i+8].try_into().unwrap());
    let len=q(38);
    if q(6)!=if wide{64}else{32}||q(14)!=base||q(30)!=0||base==0||len<16||!len.is_power_of_two()||base%len!=0{return None}
    let end=base.checked_add(len)?;
    if !wide&&end>0x1_0000_0000{return None}
    Some(Aperture{base,length:len})
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn decoding(){
        let b=bars([0x90000004,1,0x1001,0,0,0]).unwrap();
        assert_eq!(b[0],Bar::Memory{base:0x190000000,wide:true,prefetch:false});
        assert_eq!(b[1],Bar::Upper);assert_eq!(b[2],Bar::Io(0x1000));
        assert!(bars([0,0,0,0,0,4]).is_none());assert!(bars([u32::MAX,0,0,0,0,0]).is_none());
    }
    #[test]fn resources(){
        let b=bars([0x90000000,0,0,0,0,0]).unwrap()[0];
        let mut raw=[0u8;48];raw[..4].copy_from_slice(&[0x8a,43,0,0]);raw[46]=0x79;
        for (i,v) in [(6,32u64),(14,0x90000000),(38,65536)]{raw[i..i+8].copy_from_slice(&v.to_le_bytes());}
        assert_eq!(aperture(b,&raw),Some(Aperture{base:0x90000000,length:65536}));
        raw[30]=1;assert!(aperture(b,&raw).is_none());
        assert!(aperture(b,&raw[..47]).is_none());
    }
}
