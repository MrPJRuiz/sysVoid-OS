//! Shared native-driver DMA bookkeeping. Pure software contract only.
//! It cannot program an IOMMU, pin pages, grant access or enable bus mastering.
//! The future trusted IOMMU backend must own the domain, page pins and fence.
use crate::graphics_inventory::Address;
const PAGE:u64=4096;
const SLOTS:usize=32;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Access{DeviceRead,DeviceWrite,DeviceReadWrite}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Range,Conflict,Full,Stale,State,Owner,Exhausted}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Token{slot:u8,generation:u64,owner:Address}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Mapping{pub iova:u64,pub physical:u64,pub bytes:u64,pub access:Access}
impl Mapping{
    fn end(base:u64,len:u64)->Option<u64>{
        if base<PAGE||base%PAGE!=0||len==0||len%PAGE!=0{return None;}
        base.checked_add(len)
    }
    fn valid(self,limit:u64)->bool{
        Self::end(self.iova,self.bytes).is_some_and(|end|end<=limit)&&Self::end(self.physical,self.bytes).is_some()
    }
    fn overlaps(self,other:Self)->bool{
        // Validated mappings only: checked endpoints are guaranteed.
        let overlap=|a:u64,b:u64|a<b+other.bytes&&b<a+self.bytes;
        overlap(self.iova,other.iova)||overlap(self.physical,other.physical)
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum State{Prepared,Live,Retiring}
#[derive(Clone,Copy)]
struct Entry{mapping:Mapping,generation:u64,state:State}
pub struct Ledger{owner:Address,limit:u64,next:u64,entries:[Option<Entry>;SLOTS]}
impl Ledger{
    pub fn new(owner:Address,address_bits:u8)->Result<Self,Error>{
        if !(32..=52).contains(&address_bits){return Err(Error::Range);}
        Ok(Self{owner,limit:1u64<<address_bits,next:1,entries:[None;SLOTS]})
    }
    /// Reserve a candidate mapping while the backend prepares page tables.
    /// Overlap is refused even for a mapping awaiting invalidation.
    pub fn prepare(&mut self,mapping:Mapping)->Result<Token,Error>{
        if !mapping.valid(self.limit){return Err(Error::Range);}
        if self.entries.iter().flatten().any(|e|e.mapping.overlaps(mapping)){return Err(Error::Conflict);}
        let slot=self.entries.iter().position(Option::is_none).ok_or(Error::Full)?;
        let generation=self.next;self.next=self.next.checked_add(1).ok_or(Error::Exhausted)?;
        self.entries[slot]=Some(Entry{mapping,generation,state:State::Prepared});
        Ok(Token{slot:slot as u8,generation,owner:self.owner})
    }
    fn entry(&mut self,token:Token)->Result<&mut Entry,Error>{
        if token.owner!=self.owner{return Err(Error::Owner);}
        self.entries.get_mut(usize::from(token.slot)).and_then(Option::as_mut).filter(|e|e.generation==token.generation).ok_or(Error::Stale)
    }
    /// Software state transition only. Caller will need a separately
    /// verified backend completion before it may call this in a real driver.
    pub fn record_publish(&mut self,token:Token)->Result<(),Error>{
        let entry=self.entry(token)?;if entry.state!=State::Prepared{return Err(Error::State);}
        entry.state=State::Live;Ok(())
    }
    pub fn abort_prepare(&mut self,token:Token)->Result<Mapping,Error>{
        let entry=self.entry(token)?;if entry.state!=State::Prepared{return Err(Error::State);}
        let mapping=entry.mapping;self.entries[usize::from(token.slot)]=None;Ok(mapping)
    }
    pub fn begin_retire(&mut self,token:Token)->Result<(),Error>{
        let entry=self.entry(token)?;if entry.state!=State::Live{return Err(Error::State);}
        entry.state=State::Retiring;Ok(())
    }
    /// Record completion after the future backend has removed the mapping,
    /// drained DMA and received the IOTLB invalidation fence. This ledger
    /// does NOT itself prove any of those conditions or free a physical page.
    pub fn record_invalidation(&mut self,token:Token)->Result<Mapping,Error>{
        let entry=self.entry(token)?;if entry.state!=State::Retiring{return Err(Error::State);}
        let mapping=entry.mapping;self.entries[usize::from(token.slot)]=None;Ok(mapping)
    }
    pub fn empty(&self)->bool{self.entries.iter().all(Option::is_none)}
}
#[cfg(test)]
mod tests{
    use super::*;
    fn owner(bus:u8)->Address{Address::checked(0,bus.into(),0,0).unwrap()}
    fn map(iova:u64,physical:u64,bytes:u64)->Mapping{Mapping{iova,physical,bytes,access:Access::DeviceReadWrite}}
    #[test]fn retirement_blocks_reuse_and_stale_tokens(){
        let mut d=Ledger::new(owner(1),48).unwrap();
        let m=map(0x1000,0x200000,8192);
        let a=d.prepare(m).unwrap();assert!(!d.empty());
        assert_eq!(d.prepare(map(0x2000,0x400000,4096)),Err(Error::Conflict));
        assert_eq!(d.prepare(map(0x8000,0x201000,4096)),Err(Error::Conflict));
        assert_eq!(d.record_invalidation(a),Err(Error::State));
        assert_eq!(d.record_publish(a),Ok(()));assert_eq!(d.abort_prepare(a),Err(Error::State));
        assert_eq!(d.begin_retire(a),Ok(()));assert_eq!(d.prepare(m),Err(Error::Conflict));
        assert_eq!(d.record_invalidation(a),Ok(m));assert!(d.empty());
        let b=d.prepare(m).unwrap();assert_ne!(a,b);
        assert_eq!(d.record_publish(a),Err(Error::Stale));assert_eq!(d.abort_prepare(b),Ok(m));
    }
    #[test]fn range_limits_and_domain_ownership(){
        let mut a=Ledger::new(owner(1),32).unwrap();let mut b=Ledger::new(owner(2),32).unwrap();
        assert!(Ledger::new(owner(1),64).is_err());
        for m in [map(0,0x2000,4096),map(0x1001,0x2000,4096),map(0x1000,0x2001,4096),map(0x1000,0x2000,0),map(0xfffff000,0x2000,8192),map(0x1000,0xfffffffffffff000,4096)]{
            assert_eq!(a.prepare(m),Err(Error::Range));
        }
        let m=map(0x1000,0x2000,4096);
        let t=a.prepare(m).unwrap();let u=b.prepare(m).unwrap();
        assert_eq!(a.record_publish(u),Err(Error::Owner));assert_eq!(b.record_publish(t),Err(Error::Owner));
        for i in 1..SLOTS as u64{a.prepare(map(0x1000+i*4096,0x2000+i*4096,4096)).unwrap();}
        assert_eq!(a.prepare(map(0x100000,0x200000,4096)),Err(Error::Full));
        assert_eq!(a.abort_prepare(t),Ok(m));
    }
}
