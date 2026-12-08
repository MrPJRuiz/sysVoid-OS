//! RTL8126 descriptor base staging, with hardware access provided by a backend.
//! This is a mock-qualified building block, not an active physical driver.
//! References: RTL8169 register definitions and RTL8126 legacy ring layout.
#[path="rtl8126_ring.rs"] mod ring;
use ring::{Layout,dma::{Domain,Requester}};
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Error{Io,Identity,Busy,Mapping,Readback,Timeout}
pub trait Registers{
    fn requester(&self)->Requester;
    fn pci_command(&mut self)->Result<u16,Error>;
    fn read8(&mut self,offset:u16)->Result<u8,Error>;
    fn read32(&mut self,offset:u16)->Result<u32,Error>;
    fn write8(&mut self,offset:u16,value:u8)->Result<(),Error>;
    fn write32(&mut self,offset:u16,value:u32)->Result<(),Error>;
    fn delay_us(&mut self,us:u32)->Result<(),Error>;
}
const COMMAND:u16=0x37;
const ACTIVE:u8=0x0c;
const RESET:u8=0x10;
const TX_LO:u16=0x20;
const RX_LO:u16=0xe4;
fn inactive(io:&mut impl Registers)->Result<(),Error>{
    // Memory decoding must be enabled and bus mastering disabled.
    if io.pci_command()?&6!=2{return Err(Error::Busy)}
    let command=io.read8(COMMAND)?;
    if command==0xff||command&(ACTIVE|RESET)!=0{return Err(Error::Busy)}
    Ok(())
}
/// Reset a quiesced, exclusively owned controller without activating DMA.
/// Caller must have performed revision-specific stop and power preparation.
/// A timeout is terminal and requires independent device recovery.
pub fn reset_quiesced(io:&mut impl Registers)->Result<(),Error>{
    inactive(io)?;
    io.write8(COMMAND,RESET)?;
    for _ in 0..100{
        if io.pci_command()?&6!=2{return Err(Error::Busy)}
        let command=io.read8(COMMAND)?;
        if command==0xff{return Err(Error::Io)}
        if command&RESET==0{return inactive(io)}
        io.delay_us(100)?;
    }
    Err(Error::Timeout)
}
/// Stage high/low ring addresses only. No RX/TX enable or bus mastering.
/// Firmware, PHY and MAC setup are distinct prerequisites to activation.
pub fn stage(io:&mut impl Registers,domain:&Domain,layout:&Layout)->Result<(),Error>{
    if io.requester()!=domain.requester(){return Err(Error::Identity)}
    if !layout.admitted(domain){return Err(Error::Mapping)}
    inactive(io)?;
    let (tx,rx)=layout.ring_bases();
    for (offset,address) in [(TX_LO,tx),(RX_LO,rx)]{
        inactive(io)?;
        io.write32(offset+4,(address>>32)as u32)?;
        io.write32(offset,address as u32)?;
        if io.read32(offset+4)?!=(address>>32)as u32||io.read32(offset)?!=address as u32{return Err(Error::Readback)}
    }
    inactive(io)
}
#[cfg(test)]
mod tests{
    use super::*;
    use ring::dma::{Mapping,Access};
    const NIC:Requester=Requester{segment:0,bus:3,slot:0,function:0};
    struct Mock{requester:Requester,pci:u16,cmd:u8,stuck:bool,wrong:bool,ops:Vec<(u16,u32)>,delay:u32}
    impl Default for Mock{
        fn default()->Self{Self{requester:NIC,pci:2,cmd:0,stuck:false,wrong:false,ops:Vec::new(),delay:0}}
    }
    impl Registers for Mock{
        fn requester(&self)->Requester{self.requester}
        fn pci_command(&mut self)->Result<u16,Error>{Ok(self.pci)}
        fn read8(&mut self,_:u16)->Result<u8,Error>{Ok(self.cmd)}
        fn read32(&mut self,o:u16)->Result<u32,Error>{
            if self.wrong{return Ok(u32::MAX)}
            self.ops.iter().rev().find(|v|v.0==o).map(|v|v.1).ok_or(Error::Io)
        }
        fn write8(&mut self,o:u16,v:u8)->Result<(),Error>{self.ops.push((o,u32::from(v)));self.cmd=v;Ok(())}
        fn write32(&mut self,o:u16,v:u32)->Result<(),Error>{self.ops.push((o,v));Ok(())}
        fn delay_us(&mut self,u:u32)->Result<(),Error>{self.delay+=u;if !self.stuck{self.cmd=0}Ok(())}
    }
    fn mapped()->(Layout,Domain){
        let mut d=Domain::new(NIC).unwrap();
        let t=0x1_0000_0000;let r=t+4096;let tb=t+0x20000;let rb=t+0x40000;
        for(iova,phys,pages,access)in[(t,0x100000,1,Access::Both),(r,0x101000,1,Access::Both),(tb,0x200000,32,Access::Read),(rb,0x400000,32,Access::Write)]{
            d.add(Mapping{iova,phys,pages,access}).unwrap();
        }
        d.mapped(true,true,true).unwrap();
        (Layout::plan(t,r,tb,rb).unwrap(),d)
    }
    #[test]fn ordered(){
        let(l,d)=mapped();let mut m=Mock::default();stage(&mut m,&d,&l).unwrap();
        assert_eq!(m.ops,[(0x24,1),(0x20,0),(0xe8,1),(0xe4,4096)]);
        assert_eq!(m.pci,2);assert_eq!(m.cmd,0);
    }
    #[test]fn refused(){
        let(l,d)=mapped();let mut m=Mock{pci:6,..Mock::default()};
        assert_eq!(stage(&mut m,&d,&l),Err(Error::Busy));assert!(m.ops.is_empty());
        m.pci=2;m.requester.slot=1;assert_eq!(stage(&mut m,&d,&l),Err(Error::Identity));
        m.requester=NIC;m.cmd=ACTIVE;assert_eq!(stage(&mut m,&d,&l),Err(Error::Busy));assert!(m.ops.is_empty());
        m.cmd=0;m.wrong=true;assert_eq!(stage(&mut m,&d,&l),Err(Error::Readback));assert_eq!(m.ops.len(),2);
        let unready=Domain::new(NIC).unwrap();m.ops.clear();
        assert_eq!(stage(&mut m,&unready,&l),Err(Error::Mapping));assert!(m.ops.is_empty());
    }
    #[test]fn reset(){
        let mut m=Mock::default();reset_quiesced(&mut m).unwrap();assert_eq!(m.delay,100);
        let mut m=Mock{stuck:true,..Mock::default()};assert_eq!(reset_quiesced(&mut m),Err(Error::Timeout));assert_eq!(m.delay,10000);
        let mut m=Mock{pci:6,..Mock::default()};assert_eq!(reset_quiesced(&mut m),Err(Error::Busy));assert!(m.ops.is_empty());
    }
}
