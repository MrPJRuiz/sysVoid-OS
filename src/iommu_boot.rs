//! ACPI discovery before changing the firmware's bootstrap identity map.
//! Never write registers or enable translation based on discovery.
use crate::{iommu_inventory as inv,uefi::MemoryMap,serial};
fn readable(map:&MemoryMap,start:u64,len:usize)->bool{
    let Some(end)=start.checked_add(len as u64)else{return false;};
    if start==0||len==0||end>0x0000_8000_0000_0000{return false;}
    let mut covered=false;
    // Refuse ranges crossing descriptors or conflicting with a RAM/MMIO
    // descriptor. ACPI reclaim and NVS are not used by the frame allocator.
    for d in map.descriptors(){
        let kind=u32::from_le_bytes(d[..4].try_into().unwrap());
        let base=u64::from_le_bytes(d[8..16].try_into().unwrap());
        let pages=u64::from_le_bytes(d[24..32].try_into().unwrap());
        let Some(limit)=pages.checked_mul(4096).and_then(|n|base.checked_add(n))else{return false;};
        if start<limit&&base<end{
            if !matches!(kind,9|10)||start<base||end>limit||covered{return false;}
            covered=true;
        }
    }
    covered
}
fn bytes(map:&MemoryMap,address:u64,len:usize)->Option<&[u8]>{
    if !readable(map,address,len){return None;}
    // The UEFI x64 bootstrap mapping is retained here. No page table change
    // has occurred, and only ACPI-reserved physical memory is read.
    Some(unsafe{core::slice::from_raw_parts(address as *const u8,len)})
}
fn sdt(map:&MemoryMap,address:u64)->Option<&[u8]>{
    let head=bytes(map,address,36)?;
    let len=inv::table_length(head).ok()?;
    inv::table(bytes(map,address,len)?).ok()
}
fn discover(root:u64,map:&MemoryMap)->Option<inv::Inventory>{
    let head=bytes(map,root,36)?;
    let len=u32::from_le_bytes(head[20..24].try_into().ok()?) as usize;
    if !(36..=4096).contains(&len){return None;}
    let xsdt=inv::rsdp_xsdt(bytes(map,root,len)?).ok()?;
    let mut found=None;
    for address in inv::xsdt(sdt(map,xsdt)?).ok()?{
        // Read only the signature of unrelated tables (no interpretation).
        let Some(signature)=bytes(map,address,4)else{continue;};
        if signature!=b"DMAR"&&signature!=b"IVRS"{continue;}
        if found.is_some(){return None;}
        found=Some(inv::Inventory::parse(sdt(map,address)?).ok()?);
    }
    found
}
pub fn report(root:Option<u64>,map:&MemoryMap){
    if let Some(inventory)=root.and_then(|r|discover(r,map)){
        for unit in inventory.iter(){
            match unit.kind{
                inv::Kind::Intel=>{serial::write(b"sysVoid: Intel DMAR remapping unit discovered; translation not enabled\r\n");serial::write(b"SVDBG1 net=intel-dmar-discovered\r\n");},
                inv::Kind::Amd=>{serial::write(b"sysVoid: AMD IVRS remapping unit discovered; translation not enabled\r\n");serial::write(b"SVDBG1 net=amd-ivrs-discovered\r\n");},
            }
            serial::write(b"sysVoid: IOMMU register base=");serial::write_hex(unit.register_base);
            serial::write(b" segment=");serial::write_hex(u64::from(unit.segment));serial::write(b"\r\n");
        }
    }else{serial::write(b"sysVoid: IOMMU inventory unavailable or refused; physical device DMA not admitted\r\n");}
}
