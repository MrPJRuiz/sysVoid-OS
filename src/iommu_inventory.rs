//! ACPI IOMMU discovery only. A reported unit is not a DMA isolation domain.
const MAX_TABLE:usize=65536;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Header,Checksum,Length,Unsupported,Conflict,Capacity}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Kind{Intel,Amd}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Unit{pub kind:Kind,pub segment:u16,pub register_base:u64,pub requester:Option<u16>,pub include_all:bool}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Inventory{units:[Option<Unit>;16],count:usize}
fn u16at(b:&[u8],i:usize)->Option<u16>{Some(u16::from_le_bytes(b.get(i..i+2)?.try_into().ok()?))}
fn u32at(b:&[u8],i:usize)->Option<u32>{Some(u32::from_le_bytes(b.get(i..i+4)?.try_into().ok()?))}
fn u64at(b:&[u8],i:usize)->Option<u64>{Some(u64::from_le_bytes(b.get(i..i+8)?.try_into().ok()?))}
fn sum(b:&[u8])->u8{b.iter().fold(0u8,|a,&b|a.wrapping_add(b))}
pub fn rsdp_xsdt(b:&[u8])->Result<u64,Error>{
    if b.len()<36||b.get(..8)!=Some(b"RSD PTR ")||b[15]<2{return Err(Error::Header);}
    let len=u32at(b,20).ok_or(Error::Length)? as usize;
    if !(36..=4096).contains(&len)||b.len()!=len{return Err(Error::Length);}
    if sum(&b[..20])!=0||sum(b)!=0{return Err(Error::Checksum);}
    let x=u64at(b,24).ok_or(Error::Header)?;
    if x==0||x%4!=0{return Err(Error::Header);}
    Ok(x)
}
pub fn table_length(h:&[u8])->Result<usize,Error>{
    let len=u32at(h,4).ok_or(Error::Length)? as usize;
    if !(36..=MAX_TABLE).contains(&len){return Err(Error::Length);}
    Ok(len)
}
pub fn table(b:&[u8])->Result<&[u8],Error>{
    if b.len()!=table_length(b)?{return Err(Error::Length);}
    if sum(b)!=0{return Err(Error::Checksum);}
    Ok(b)
}
pub fn xsdt(b:&[u8])->Result<impl Iterator<Item=u64>+'_ ,Error>{
    let b=table(b)?;
    if b.get(..4)!=Some(b"XSDT")||(b.len()-36)%8!=0||(b.len()-36)/8>128{return Err(Error::Header);}
    Ok(b[36..].chunks_exact(8).map(|x|u64::from_le_bytes(x.try_into().unwrap())))
}
impl Inventory{
    pub const fn new()->Self{Self{units:[None;16],count:0}}
    pub fn iter(&self)->impl Iterator<Item=&Unit>{self.units[..self.count].iter().flatten()}
    fn record(&mut self,u:Unit)->Result<(),Error>{
        if u.register_base==0||u.register_base%4096!=0||u.register_base.checked_add(4096).is_none(){return Err(Error::Header);}
        for old in self.iter(){
            if old.register_base==u.register_base{
                return if *old==u&&u.kind==Kind::Amd{Ok(())}else{Err(Error::Conflict)};
            }
            if old.kind==u.kind&&old.segment==u.segment&&((u.kind==Kind::Intel&&old.include_all&&u.include_all)||(u.kind==Kind::Amd&&old.requester==u.requester)){return Err(Error::Conflict);}
        }
        if self.count==self.units.len(){return Err(Error::Capacity);}
        self.units[self.count]=Some(u);self.count+=1;Ok(())
    }
    /// Structural discovery. Scope entries are bounded but NOT resolved to
    /// a requester, and reserved-memory requirements are NOT installed.
    pub fn parse(b:&[u8])->Result<Self,Error>{
        let b=table(b)?;
        if b.len()<48{return Err(Error::Length);}
        let kind=match b.get(..4){Some(b"DMAR")=>Kind::Intel,Some(b"IVRS")=>Kind::Amd,_=>return Err(Error::Header)};
        let mut out=Self::new();let mut at=48usize;
        while at<b.len(){
            let len=u16at(b,at+2).ok_or(Error::Length)? as usize;
            if len<4{return Err(Error::Length);}
            let end=at.checked_add(len).ok_or(Error::Length)?;
            let row=b.get(at..end).ok_or(Error::Length)?;
            match kind{
                Kind::Intel if u16at(row,0)==Some(0)=>{
                    if len<16{return Err(Error::Length);}
                    let mut s=16;
                    while s<len{
                        let n=*row.get(s+1).ok_or(Error::Length)? as usize;
                        if n<8||n%2!=0||s+n>len{return Err(Error::Length);}
                        for pair in row[s+6..s+n].chunks_exact(2){if pair[0]>31||pair[1]>7{return Err(Error::Header);}}
                        s+=n;
                    }
                    out.record(Unit{kind,segment:u16at(row,6).ok_or(Error::Length)?,register_base:u64at(row,8).ok_or(Error::Length)?,requester:None,include_all:row[4]&1!=0})?;
                }
                Kind::Amd if matches!(row[0],0x10|0x11|0x40)=>{
                    if len<if row[0]==0x10{24}else{40}{return Err(Error::Length);}
                    out.record(Unit{kind,segment:u16at(row,16).ok_or(Error::Length)?,register_base:u64at(row,8).ok_or(Error::Length)?,requester:u16at(row,4),include_all:false})?;
                }
                _=>{} // bounded other records; not interpreted or authorized
            }
            at=end;
        }
        if out.count==0{return Err(Error::Unsupported);}
        Ok(out)
    }
}

/// A firmware-rooted PCI path, not an unverified flat bus/device/function.
/// The caller must independently discover and validate every bridge hop.
/// This is a read-only routing candidate, NEVER permission to activate DMA.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Hop{pub device:u8,pub function:u8}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum RouteError{Invalid(Error),Unsupported,Ambiguous,ReservedMemory,Unrouted}
impl From<Error> for RouteError{fn from(e:Error)->Self{Self::Invalid(e)}}

/// Match endpoint scopes exactly and subhierarchy scopes by a strict path
/// prefix. IOAPIC/HPET scopes are not PCI endpoint scopes. Unknown scope
/// types are refused rather than treated as an unclaimed requester.
fn scope_matches(bytes:&[u8],root:u8,path:&[Hop])->Result<bool,RouteError>{
    let mut matched=false;
    let mut at=0;
    while at<bytes.len(){
        let h=bytes.get(at..at+6).ok_or(Error::Length)?;
        let len=usize::from(h[1]);
        if len<8||len%2!=0{return Err(Error::Length.into());}
        let row=bytes.get(at..at+len).ok_or(Error::Length)?;
        let hops=&row[6..];
        if hops.len()/2>16||hops.chunks_exact(2).any(|p|p[0]>31||p[1]>7){
            return Err(Error::Header.into());
        }
        match h[0]{
            1|2=>{
                let count=hops.len()/2;
                let size_ok=if h[0]==1{count==path.len()}else{count<path.len()};
                if h[5]==root&&size_ok&&hops.chunks_exact(2).zip(path.iter()).all(|(a,b)|a[0]==b.device&&a[1]==b.function){
                    if matched{return Err(RouteError::Ambiguous);}
                    matched=true;
                }
            }
            3|4=>{},
            _=>return Err(RouteError::Unsupported),
        }
        at+=len;
    }
    Ok(matched)
}

/// Resolve a candidate Intel DRHD for one independently verified PCI path.
/// Explicit scope has priority over INCLUDE_PCI_ALL. Matching RMRRs are
/// refused until reserved-memory mapping is implemented. Other DMAR record
/// types are deliberately refused in this restricted resolver; inventory
/// remains available independently. No live IOMMU or PCI access occurs.
/// Spec: Intel VT-d 4.1, sections 8.3–8.4.
pub fn intel_route_candidate(b:&[u8],segment:u16,root:u8,path:&[Hop])->Result<Unit,RouteError>{
    if path.is_empty()||path.len()>16||path.iter().any(|p|p.device>31||p.function>7){
        return Err(Error::Header.into());
    }
    let b=table(b)?;
    if b.get(..4)!=Some(b"DMAR"){return Err(RouteError::Unsupported);}
    let _inventory=Inventory::parse(b)?;
    let mut explicit=None;
    let mut fallback=None;
    let mut reserved=false;
    let mut at=48;
    while at<b.len(){
        let len=usize::from(u16at(b,at+2).ok_or(Error::Length)?);
        if len<4{return Err(Error::Length.into());}
        let row=b.get(at..at+len).ok_or(Error::Length)?;
        match u16at(row,0).ok_or(Error::Length)?{
            0=>{
                if len<16||row[4]&!1!=0{return Err(RouteError::Unsupported);}
                let seg=u16at(row,6).ok_or(Error::Length)?;
                if seg==segment{
                    let all=row[4]&1!=0;
                    let hit=scope_matches(&row[16..],root,path)?;
                    let unit=Unit{kind:Kind::Intel,segment:seg,register_base:u64at(row,8).ok_or(Error::Length)?,requester:None,include_all:all};
                    if all{
                        // A catch-all may only have non-PCI device scopes.
                        if len>16{
                            let mut s=16;
                            while s<len{
                                if matches!(row[s],1|2){return Err(RouteError::Unsupported);}
                                s+=usize::from(row[s+1]);
                            }
                        }
                        if fallback.replace(unit).is_some(){return Err(RouteError::Ambiguous);}
                    }else{
                        if fallback.is_some(){return Err(RouteError::Unsupported);}
                        if hit&&explicit.replace(unit).is_some(){return Err(RouteError::Ambiguous);}
                    }
                }
            }
            1=>{
                if len<32{return Err(Error::Length.into());}
                let seg=u16at(row,6).ok_or(Error::Length)?;
                let base=u64at(row,8).ok_or(Error::Length)?;
                let limit=u64at(row,16).ok_or(Error::Length)?;
                if base%4096!=0||limit%4096!=4095||limit<base||limit.checked_add(1).is_none(){
                    return Err(Error::Header.into());
                }
                if seg==segment&&scope_matches(&row[24..],root,path)?{reserved=true;}
            }
            _=>return Err(RouteError::Unsupported),
        }
        at+=len;
    }
    if reserved{return Err(RouteError::ReservedMemory);}
    explicit.or(fallback).ok_or(RouteError::Unrouted)
}

#[cfg(test)]
mod tests{
    use super::*;
    fn seal(b:&mut[u8]){let len=b.len()as u32;b[4..8].copy_from_slice(&len.to_le_bytes());b[9]=0;b[9]=0u8.wrapping_sub(sum(b));}
    fn dmar()->[u8;72]{
        let mut b=[0;72];b[..4].copy_from_slice(b"DMAR");b[50..52].copy_from_slice(&24u16.to_le_bytes());
        b[56..64].copy_from_slice(&0xfed90000u64.to_le_bytes());b[64]=1;b[65]=8;b[70]=2;seal(&mut b);b
    }
    #[test]fn bounded_intel_discovery_and_bad_scopes(){
        let b=dmar();let i=Inventory::parse(&b).unwrap();
        assert_eq!(i.iter().next().unwrap().register_base,0xfed90000);
        for n in 0..b.len(){assert!(Inventory::parse(&b[..n]).is_err());}
        let mut bad=b;bad[70]=32;seal(&mut bad);assert_eq!(Inventory::parse(&bad),Err(Error::Header));
        let mut bad=b;bad[65]=0;seal(&mut bad);assert_eq!(Inventory::parse(&bad),Err(Error::Length));
        let mut bad=b;bad[56]=1;seal(&mut bad);assert_eq!(Inventory::parse(&bad),Err(Error::Header));
        let mut bad=b;bad[56]=1;assert_eq!(Inventory::parse(&bad),Err(Error::Checksum));
    }
    #[test]fn amd_alternative_descriptions_are_deduplicated(){
        let mut b=[0u8;112];b[..4].copy_from_slice(b"IVRS");
        for (at,typ,len) in [(48,0x10,24u16),(72,0x11,40)]{
            b[at]=typ;b[at+2..at+4].copy_from_slice(&len.to_le_bytes());
            b[at+4..at+6].copy_from_slice(&0x10u16.to_le_bytes());
            b[at+8..at+16].copy_from_slice(&0xfed80000u64.to_le_bytes());
        }
        seal(&mut b);let i=Inventory::parse(&b).unwrap();assert_eq!(i.iter().count(),1);
        assert_eq!(i.iter().next().unwrap().requester,Some(0x10));
        b[76]=0x11;seal(&mut b);assert_eq!(Inventory::parse(&b),Err(Error::Conflict));
    }
    #[test]fn root_checksums_and_entry_budget(){
        let mut r=[0u8;36];r[..8].copy_from_slice(b"RSD PTR ");r[15]=2;
        r[20..24].copy_from_slice(&36u32.to_le_bytes());r[24..32].copy_from_slice(&0x1000u64.to_le_bytes());
        r[8]=0u8.wrapping_sub(sum(&r[..20]));r[32]=0u8.wrapping_sub(sum(&r));
        assert_eq!(rsdp_xsdt(&r),Ok(0x1000));r[32]^=1;assert_eq!(rsdp_xsdt(&r),Err(Error::Checksum));
        let mut x=[0u8;44];x[..4].copy_from_slice(b"XSDT");x[36..44].copy_from_slice(&0x2000u64.to_le_bytes());seal(&mut x);
        assert_eq!(xsdt(&x).unwrap().collect::<Vec<_>>(),vec![0x2000]);
    }

    fn route_table(records:&[Vec<u8>])->Vec<u8>{
        let mut b=vec![0u8;48];b[..4].copy_from_slice(b"DMAR");
        for row in records{b.extend_from_slice(row);}
        seal(&mut b);b
    }
    fn scope(kind:u8,root:u8,path:&[Hop])->Vec<u8>{
        let mut b=vec![kind,(6+2*path.len())as u8,0,0,0,root];
        for p in path{b.extend_from_slice(&[p.device,p.function]);}
        b
    }
    fn drhd(base:u64,segment:u16,all:bool,scopes:&[u8])->Vec<u8>{
        let mut b=vec![0;16];b[4]=u8::from(all);
        b[2..4].copy_from_slice(&((16+scopes.len())as u16).to_le_bytes());
        b[6..8].copy_from_slice(&segment.to_le_bytes());
        b[8..16].copy_from_slice(&base.to_le_bytes());
        b.extend_from_slice(scopes);b
    }
    fn rmrr(segment:u16,scopes:&[u8])->Vec<u8>{
        let mut b=vec![0;24];b[0]=1;
        b[2..4].copy_from_slice(&((24+scopes.len())as u16).to_le_bytes());
        b[6..8].copy_from_slice(&segment.to_le_bytes());
        b[8..16].copy_from_slice(&0x100000u64.to_le_bytes());
        b[16..24].copy_from_slice(&0x100fffu64.to_le_bytes());
        b.extend_from_slice(scopes);b
    }
    #[test]fn explicit_routes_precede_segment_fallback(){
        let p=[Hop{device:2,function:0}];
        let q=[Hop{device:3,function:0}];
        let a=drhd(0xfed90000,0,false,&scope(1,0,&p));
        let b=drhd(0xfed91000,0,true,&[]);
        let t=route_table(&[a.clone(),b.clone()]);
        assert_eq!(intel_route_candidate(&t,0,0,&p).unwrap().register_base,0xfed90000);
        assert_eq!(intel_route_candidate(&t,0,0,&q).unwrap().register_base,0xfed91000);
        assert_eq!(intel_route_candidate(&t,1,0,&p),Err(RouteError::Unrouted));
        assert_eq!(intel_route_candidate(&t,0,0,&[]),Err(RouteError::Invalid(Error::Header)));
        assert_eq!(intel_route_candidate(&route_table(&[b,a]),0,0,&p),Err(RouteError::Unsupported));
    }
    #[test]fn bridge_prefix_and_reserved_memory_are_fail_closed(){
        let bridge=[Hop{device:1,function:0}];
        let p=[bridge[0],Hop{device:0,function:1}];
        let q=[bridge[0],Hop{device:0,function:2}];
        let a=drhd(0xfed90000,0,false,&scope(2,0,&bridge));
        let fallback=drhd(0xfed91000,0,true,&[]);
        let r=rmrr(0,&scope(1,0,&p));
        let t=route_table(&[a.clone(),fallback.clone(),r]);
        assert_eq!(intel_route_candidate(&t,0,0,&p),Err(RouteError::ReservedMemory));
        assert_eq!(intel_route_candidate(&t,0,0,&q).unwrap().register_base,0xfed90000);
        assert_eq!(intel_route_candidate(&t,0,1,&q).unwrap().register_base,0xfed91000);
        let duplicate=drhd(0xfed92000,0,false,&scope(1,0,&q));
        let t=route_table(&[a,duplicate,fallback]);
        assert_eq!(intel_route_candidate(&t,0,0,&q),Err(RouteError::Ambiguous));
        for n in 0..t.len(){assert!(intel_route_candidate(&t[..n],0,0,&q).is_err());}
    }
    #[test]fn unknown_records_and_scope_types_refuse_routing(){
        let p=[Hop{device:2,function:0}];
        let a=drhd(0xfed90000,0,false,&scope(5,0,&p));
        let b=drhd(0xfed91000,0,true,&[]);
        assert_eq!(intel_route_candidate(&route_table(&[a,b.clone()]),0,0,&p),Err(RouteError::Unsupported));
        assert_eq!(intel_route_candidate(&route_table(&[b,vec![2,0,4,0]]),0,0,&p),Err(RouteError::Unsupported));
    }
}
