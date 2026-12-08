//! Offline RTL8126-family legacy descriptor planning.
//! These are ordinary bytes, not live DMA mappings. No registers are accessed.
#[path="net_dma.rs"] pub mod dma;
use dma::{Access,Domain,State};
const OWN:u32=1<<31;
const END:u32=1<<30;
const FIRST:u32=1<<29;
const LAST:u32=1<<28;
pub const COUNT:usize=64;
pub const BUFFER:u64=2048;
const RING_BYTES:u64=COUNT as u64*16;
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Error { Alignment, Overflow, Overlap, Index, Length, Busy, Invalid }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Region{base:u64,size:u64}
impl Region{
    fn new(base:u64,size:u64,align:u64)->Result<Self,Error>{
        if base==0||base%align!=0{return Err(Error::Alignment)}
        base.checked_add(size).ok_or(Error::Overflow)?;
        Ok(Self{base,size})
    }
    fn overlaps(self,b:Self)->bool{self.base<b.base+b.size&&b.base<self.base+self.size}
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Layout{tx:Region,rx:Region,tx_buffers:Region,rx_buffers:Region}
impl Layout{
    /// Inputs must eventually come from a verified IOMMU/DMA owner, not raw physical addresses.
    pub fn plan(tx:u64,rx:u64,tx_buffers:u64,rx_buffers:u64)->Result<Self,Error>{
        let parts=[Region::new(tx,RING_BYTES,256)?,Region::new(rx,RING_BYTES,256)?,
            Region::new(tx_buffers,BUFFER*COUNT as u64,BUFFER)?,Region::new(rx_buffers,BUFFER*COUNT as u64,BUFFER)?];
        for i in 0..parts.len(){for j in 0..i{if parts[i].overlaps(parts[j]){return Err(Error::Overlap)}}}
        Ok(Self{tx:parts[0],rx:parts[1],tx_buffers:parts[2],rx_buffers:parts[3]})
    }
    /// All rings and data buffers must fit within explicitly admitted IOVAs.
    /// This does not program the IOMMU or authorize hardware activation.
    pub fn admitted(&self,domain:&Domain)->bool{
        domain.state()==State::Mapped &&
            domain.covers(self.tx.base,self.tx.size,Access::Both)&&
            domain.covers(self.rx.base,self.rx.size,Access::Both)&&
            domain.covers(self.tx_buffers.base,self.tx_buffers.size,Access::Read)&&
            domain.covers(self.rx_buffers.base,self.rx_buffers.size,Access::Write)
    }
    pub fn ring_bases(&self)->(u64,u64){(self.tx.base,self.rx.base)}
    fn address(&self,rx:bool,index:usize)->Result<u64,Error>{
        if index>=COUNT{return Err(Error::Index)}
        let region=if rx{self.rx_buffers}else{self.tx_buffers};
        Ok(region.base+index as u64*BUFFER)
    }
    pub fn rx_slot(&self,index:usize)->Result<[u8;16],Error>{
        Ok(descriptor(OWN|end(index)|BUFFER as u32,self.address(true,index)?))
    }
    /// Legacy receive completion, copied only after an ownership acquire.
    /// Assumes the controller is explicitly configured for legacy descriptors
    /// with CRC retained, no VLAN stripping and no jumbo frames.
    pub fn rx_complete(&self,index:usize,snapshot:[u8;16])->Result<usize,Error>{
        let address=self.address(true,index)?;
        let flags=u32::from_le_bytes(snapshot[..4].try_into().unwrap());
        if flags&OWN!=0{return Err(Error::Busy)}
        if flags&END!=end(index)||flags&(FIRST|LAST)!=(FIRST|LAST)||
            flags&(1<<21)!=0||u64::from_le_bytes(snapshot[8..].try_into().unwrap())!=address{
            return Err(Error::Invalid)
        }
        let length=(flags&0x3fff)as usize;
        if !(64..=1518).contains(&length){return Err(Error::Length)}
        Ok(length-4)
    }
    /// Stages a single untagged Ethernet frame. OWN is deliberately clear.
    pub fn tx_slot(&self,index:usize,len:usize)->Result<[u8;16],Error>{
        if !(60..=1514).contains(&len){return Err(Error::Length)}
        Ok(descriptor(end(index)|FIRST|LAST|len as u32,self.address(false,index)?))
    }
    /// Validate a staged descriptor, producing a separate publication image.
    /// Actual DMA publication requires volatile access and memory barriers.
    pub fn tx_publish_image(&self,index:usize,staged:[u8;16])->Result<[u8;16],Error>{
        let flags=u32::from_le_bytes(staged[..4].try_into().unwrap());
        if flags&OWN!=0{return Err(Error::Busy)}
        let len=(flags&0xffff) as usize;
        if staged!=self.tx_slot(index,len)?{return Err(Error::Invalid)}
        Ok(descriptor(flags|OWN,self.address(false,index)?))
    }
}
fn end(index:usize)->u32{if index==COUNT-1{END}else{0}}
fn descriptor(flags:u32,addr:u64)->[u8;16]{
    let mut b=[0;16];b[..4].copy_from_slice(&flags.to_le_bytes());b[8..].copy_from_slice(&addr.to_le_bytes());b
}
#[cfg(test)]
mod tests{
    use super::*;
    fn layout()->Layout{Layout::plan(0x10000,0x11000,0x20000,0x40000).unwrap()}
    #[test]fn bounds(){
        assert_eq!(Layout::plan(0x10001,0x11000,0x20000,0x40000),Err(Error::Alignment));
        assert_eq!(Layout::plan(0x10000,0x10000,0x20000,0x40000),Err(Error::Overlap));
        assert_eq!(Layout::plan(0x10000,0x11000,0x20000,0x20000),Err(Error::Overlap));
        assert_eq!(Layout::plan(u64::MAX-255,0x11000,0x20000,0x40000),Err(Error::Overflow));
        assert_eq!(layout().rx_slot(COUNT),Err(Error::Index));
        assert_eq!(layout().tx_slot(0,59),Err(Error::Length));
        assert_eq!(layout().tx_slot(0,1515),Err(Error::Length));
    }
    #[test]fn admission(){
        use dma::{Requester,Mapping};
        let l=layout();let mut d=Domain::new(Requester{segment:0,bus:3,slot:0,function:0}).unwrap();
        for (iova,phys,pages,access) in [(0x10000,0x100000,1,Access::Both),(0x11000,0x101000,1,Access::Both),(0x20000,0x200000,32,Access::Read),(0x40000,0x400000,32,Access::Write)]{
            d.add(Mapping{iova,phys,pages,access}).unwrap();
        }
        assert!(!l.admitted(&d));d.mapped(true,true,true).unwrap();assert!(l.admitted(&d));
        d.start(true).unwrap();assert!(!l.admitted(&d));
    }
    #[test]fn completion(){
        let l=layout();let i=COUNT-1;let addr=0x40000+i as u64*BUFFER;
        let ok=descriptor(END|FIRST|LAST|64,addr);
        assert_eq!(l.rx_complete(i,ok),Ok(60));
        assert_eq!(l.rx_complete(i,descriptor(OWN|END|FIRST|LAST|64,addr)),Err(Error::Busy));
        assert_eq!(l.rx_complete(i,descriptor(END|FIRST|64,addr)),Err(Error::Invalid));
        assert_eq!(l.rx_complete(i,descriptor(END|FIRST|LAST|(1<<21)|64,addr)),Err(Error::Invalid));
        assert_eq!(l.rx_complete(i,descriptor(END|FIRST|LAST|63,addr)),Err(Error::Length));
        assert_eq!(l.rx_complete(i,descriptor(END|FIRST|LAST|64,addr+8)),Err(Error::Invalid));
    }
    #[test]fn images(){
        let l=layout();
        for i in 0..COUNT{
            let rx=l.rx_slot(i).unwrap();
            assert_eq!(u32::from_le_bytes(rx[..4].try_into().unwrap()),OWN|end(i)|2048);
            assert_eq!(u64::from_le_bytes(rx[8..].try_into().unwrap()),0x40000+i as u64*2048);
            let tx=l.tx_slot(i,60).unwrap();
            let live=l.tx_publish_image(i,tx).unwrap();
            assert_eq!(u32::from_le_bytes(live[..4].try_into().unwrap()),OWN|end(i)|FIRST|LAST|60);
            assert_eq!(l.tx_publish_image(i,live),Err(Error::Busy));
            let mut bad=tx;bad[8]^=1;
            assert_eq!(l.tx_publish_image(i,bad),Err(Error::Invalid));
        }
    }
}
