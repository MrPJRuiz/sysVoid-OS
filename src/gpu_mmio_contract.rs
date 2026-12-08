//! Read-only checks of firmware aperture ownership. No MMIO mapping, no
//! bus mastering, no interrupts, and no device-specific register access.
use crate::graphics_inventory::{Aperture,Catalog,Adapter};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Inventory,MissingApertures,Overlap,MemoryMap,NotMmio}
#[derive(Clone,Copy)]
struct Region{start:u64,end:u64,kind:u32}
fn region(raw:&[u8])->Option<Region>{
    let kind=u32::from_le_bytes(raw.get(..4)?.try_into().ok()?);
    let start=u64::from_le_bytes(raw.get(8..16)?.try_into().ok()?);
    let pages=u64::from_le_bytes(raw.get(24..32)?.try_into().ok()?);
    if start%4096!=0||pages==0{return None;}
    let end=start.checked_add(pages.checked_mul(4096)?)?;
    Some(Region{start,end,kind})
}
fn check_aperture<'a,I>(a:Aperture,descriptors:I)->Result<(),Error>
where I:Iterator<Item=&'a [u8]>+Clone{
    let start=a.base();let end=start.checked_add(a.len()).ok_or(Error::MemoryMap)?;
    if start%4096!=0||end%4096!=0{return Err(Error::NotMmio);}
    // Every overlapping descriptor must identify memory-mapped IO, not RAM
    // or runtime/ACPI memory. Coverage may consist of adjacent descriptors.
    for raw in descriptors.clone(){
        let r=region(raw).ok_or(Error::MemoryMap)?;
        if start<r.end&&r.start<end&&r.kind!=11{return Err(Error::NotMmio);}
    }
    let mut cursor=start;
    while cursor<end{
        let mut covered=cursor;
        for raw in descriptors.clone(){
            let r=region(raw).ok_or(Error::MemoryMap)?;
            if r.kind==11&&r.start<=cursor&&cursor<r.end{covered=covered.max(r.end);}
        }
        if covered==cursor{return Err(Error::NotMmio);}
        cursor=covered.min(end);
    }
    Ok(())
}
pub fn inspect<'a,I>(catalog:&Catalog,adapter:&Adapter,descriptors:I)->Result<(),Error>
where I:Iterator<Item=&'a [u8]>+Clone{
    if !catalog.complete()||!catalog.iter().any(|a|a==adapter){return Err(Error::Inventory);}
    let r=adapter.resources.ok_or(Error::MissingApertures)?;
    if !r.apertures_complete(){return Err(Error::MissingApertures);}
    for a in r.apertures.iter().flatten(){
        for other in catalog.iter().filter(|b|b.address!=adapter.address){
            // Fail closed when another physical adapter has not disclosed
            // its apertures; never infer ownership from vendor or BAR base.
            let Some(o)=other.resources else{return Err(Error::Inventory);};
            if !o.apertures_complete(){return Err(Error::Inventory);}
            for b in o.apertures.iter().flatten(){
                if a.base()<b.base()+b.len()&&b.base()<a.base()+a.len(){return Err(Error::Overlap);}
            }
        }
        check_aperture(*a,descriptors.clone())?;
    }
    Ok(())
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::graphics_inventory::Bar;
    fn desc(kind:u32,start:u64,pages:u64)->[u8;40]{
        let mut d=[0;40];d[..4].copy_from_slice(&kind.to_le_bytes());
        d[8..16].copy_from_slice(&start.to_le_bytes());d[24..32].copy_from_slice(&pages.to_le_bytes());d
    }
    fn aperture()->Aperture{
        let base=0x80000000u64;let mut raw=[0u8;48];raw[..4].copy_from_slice(&[0x8a,43,0,0]);raw[46]=0x79;
        for (i,v) in [(6,32u64),(14,base),(38,8192)]{raw[i..i+8].copy_from_slice(&v.to_le_bytes());}
        Aperture::parse(Bar::Memory{base,prefetch:false,wide:false},&raw).unwrap()
    }
    #[test]fn only_explicit_mmio_coverage_is_accepted(){
        let a=aperture();
        let full=[desc(11,a.base(),2)];
        assert_eq!(check_aperture(a,full.iter().map(|d|&d[..])),Ok(()));
        let split=[desc(11,a.base()+4096,1),desc(11,a.base(),1)];
        assert_eq!(check_aperture(a,split.iter().map(|d|&d[..])),Ok(()));
        assert_eq!(check_aperture(a,split[..1].iter().map(|d|&d[..])),Err(Error::NotMmio));
        let conflict=[full[0],desc(7,a.base()+4096,1)];
        assert_eq!(check_aperture(a,conflict.iter().map(|d|&d[..])),Err(Error::NotMmio));
        let overflow=[full[0],desc(11,0xfffffffffffff000,2)];
        assert_eq!(check_aperture(a,overflow.iter().map(|d|&d[..])),Err(Error::MemoryMap));
    }
}
