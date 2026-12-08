//! Offline encoder for a restricted Intel VT-d legacy second-level
//! page-table image: 48-bit IOVA, four levels, 4 KiB pages, R/W bits.
//! No context table installation, IOTLB invalidation, MMIO or DMA enable.
use crate::gpu_dma_ledger::Access;
const PAGE:u64=4096;
const ENTRIES:usize=512;
const TABLES:usize=16;
const ADDRESS:u64=0x000f_ffff_ffff_f000;
const READ:u64=1;
const WRITE:u64=2;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Range,Conflict,Capacity,Absent,Corrupt}
#[derive(Clone)]
pub struct Image{base:u64,limit:u64,used:usize,tables:[[u64;ENTRIES];TABLES]}
impl Image{
    /// The physical base is a planning input, not a pin or allocation.
    pub fn new(base:u64,physical_bits:u8)->Result<Self,Error>{
        if !(32..=52).contains(&physical_bits){return Err(Error::Range);}
        let limit=1u64<<physical_bits;
        if base<PAGE||base%PAGE!=0||base.checked_add(TABLES as u64*PAGE).is_none_or(|end|end>limit){return Err(Error::Range);}
        Ok(Self{base,limit,used:1,tables:[[0;ENTRIES];TABLES]})
    }
    pub fn root(&self)->u64{self.base}
    pub fn pages(&self)->&[[u64;ENTRIES]]{&self.tables[..self.used]}
    fn ptr(&self,index:usize)->u64{self.base+index as u64*PAGE}
    fn child(&self,pte:u64)->Result<usize,Error>{
        if pte&!ADDRESS!=READ|WRITE{return Err(Error::Corrupt);}
        let addr=pte&ADDRESS;
        let off=addr.checked_sub(self.base).ok_or(Error::Corrupt)?;
        let index=(off/PAGE)as usize;
        if index==0||index>=self.used{return Err(Error::Corrupt);}
        Ok(index)
    }
    fn indices(iova:u64)->[usize;4]{[39,30,21,12].map(|shift|((iova>>shift)&511)as usize)}
    fn bounds(&self,iova:u64,physical:u64,bytes:u64)->Result<(),Error>{
        if iova<PAGE||physical<PAGE||iova%PAGE!=0||physical%PAGE!=0||bytes==0||bytes%PAGE!=0||bytes/PAGE>128{return Err(Error::Range);}
        let end=iova.checked_add(bytes).ok_or(Error::Range)?;
        let pend=physical.checked_add(bytes).ok_or(Error::Range)?;
        if end>1u64<<48||pend>self.limit{return Err(Error::Range);}
        if physical<self.base+TABLES as u64*PAGE&&self.base<pend{return Err(Error::Conflict);}
        Ok(())
    }
    fn insert(&mut self,iova:u64,physical:u64,access:Access)->Result<(),Error>{
        let indices=Self::indices(iova);
        let mut table=0;
        for &slot in &indices[..3]{
            let entry=self.tables[table][slot];
            if entry==0{
                if self.used==TABLES{return Err(Error::Capacity);}
                let new=self.used;self.used+=1;
                self.tables[table][slot]=self.ptr(new)|READ|WRITE;
                table=new;
            }else{table=self.child(entry)?;}
        }
        let leaf=&mut self.tables[table][indices[3]];
        if *leaf!=0{return Err(Error::Conflict);}
        *leaf=physical|match access{Access::DeviceRead=>READ,Access::DeviceWrite=>WRITE,Access::DeviceReadWrite=>READ|WRITE};
        Ok(())
    }
    /// Atomic offline edit. No live page table is touched.
    pub fn map(&mut self,iova:u64,physical:u64,bytes:u64,access:Access)->Result<(),Error>{
        self.bounds(iova,physical,bytes)?;
        let mut staged=self.clone();
        for off in (0..bytes).step_by(PAGE as usize){staged.insert(iova+off,physical+off,access)?;}
        *self=staged;Ok(())
    }
    fn leaf(&self,iova:u64)->Result<(usize,usize),Error>{
        if iova<PAGE||iova>=1u64<<48||iova%PAGE!=0{return Err(Error::Range);}
        let indices=Self::indices(iova);let mut table=0;
        for &slot in &indices[..3]{
            let entry=self.tables[table][slot];if entry==0{return Err(Error::Absent);}
            table=self.child(entry)?;
        }
        Ok((table,indices[3]))
    }
    pub fn translate(&self,iova:u64,write:bool)->Result<u64,Error>{
        let page=iova&!(PAGE-1);let (table,slot)=self.leaf(page)?;
        let entry=self.tables[table][slot];
        if entry&(if write{WRITE}else{READ})==0{return Err(Error::Absent);}
        Ok((entry&ADDRESS)|(iova&(PAGE-1)))
    }
    /// Offline removal only. Never recycles a page-table page and does not
    /// assert that a device or IOTLB has stopped using the old entry.
    pub fn unmap(&mut self,iova:u64,bytes:u64)->Result<(),Error>{
        if bytes==0||bytes%PAGE!=0||bytes/PAGE>128||iova.checked_add(bytes).is_none_or(|end|end>1u64<<48){return Err(Error::Range);}
        let mut staged=self.clone();
        for off in (0..bytes).step_by(PAGE as usize){
            let (table,slot)=staged.leaf(iova+off)?;
            if staged.tables[table][slot]==0{return Err(Error::Absent);}
            staged.tables[table][slot]=0;
        }
        *self=staged;Ok(())
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn vtd_permissions_and_boundary_walk(){
        let mut p=Image::new(0x100000,48).unwrap();
        assert_eq!(p.root(),0x100000);
        p.map(0x1ff000,0x400000,8192,Access::DeviceRead).unwrap();
        assert_eq!(p.translate(0x1ff123,false),Ok(0x400123));
        assert_eq!(p.translate(0x200000,false),Ok(0x401000));
        assert_eq!(p.translate(0x200000,true),Err(Error::Absent));
        assert_eq!(p.pages().len(),5);
        assert_eq!(p.pages()[0][0],0x101003);
        p.map(0x202000,0x500000,4096,Access::DeviceWrite).unwrap();
        assert_eq!(p.translate(0x202000,true),Ok(0x500000));
        assert_eq!(p.translate(0x202000,false),Err(Error::Absent));
        assert_eq!(p.unmap(0x1ff000,8192),Ok(()));
        assert_eq!(p.translate(0x1ff000,false),Err(Error::Absent));
        assert_eq!(p.pages().len(),5);
    }
    #[test]fn vtd_failed_edits_are_atomic(){
        let mut p=Image::new(0x100000,32).unwrap();
        p.map(0x2000,0x400000,4096,Access::DeviceReadWrite).unwrap();
        let before=p.clone();
        assert_eq!(p.map(0x1000,0x500000,8192,Access::DeviceRead),Err(Error::Conflict));
        assert_eq!(p.pages(),before.pages());
        assert_eq!(p.unmap(0x2000,8192),Err(Error::Absent));assert_eq!(p.pages(),before.pages());
        assert_eq!(p.map(0x3000,0x101000,4096,Access::DeviceRead),Err(Error::Conflict));
        assert_eq!(p.map(0x3000,0x1_0000_0000,4096,Access::DeviceRead),Err(Error::Range));
        assert_eq!(p.map(0x1_0000_0000_0000,0x400000,4096,Access::DeviceRead),Err(Error::Range));
        for i in 1..=4{p.map((i as u64)<<39,0x600000+i*4096,4096,Access::DeviceRead).unwrap();}
        let before=p.clone();
        assert_eq!(p.map(5u64<<39,0x700000,4096,Access::DeviceRead),Err(Error::Capacity));
        assert_eq!(p.pages(),before.pages());
    }
}
