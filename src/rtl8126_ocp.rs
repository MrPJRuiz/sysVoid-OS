//! RTL8126 OCP transaction layer. Backend owns an exclusive, mapped aperture
//! and must provide accurate delays. No physical backend is enabled here.
#[path="rtl8126_firmware.rs"] mod fw;
use fw::{Bank,Bus,Error};
const MAC_PORT:u16=0xb0;
const PHY_PORT:u16=0xb8;
const FLAG:u32=1<<31;
const PHY_DEFAULT:u16=0xa400;
pub trait Registers {
    fn read32(&mut self,offset:u16)->Result<u32,Error>;
    fn write32(&mut self,offset:u16,value:u32)->Result<(),Error>;
    fn delay_us(&mut self,us:u32)->Result<(),Error>;
}
pub struct Ocp<'a,R>{io:&'a mut R,base:u16,failed:bool}
impl<'a,R:Registers> Ocp<'a,R>{
    pub fn new(io:&'a mut R)->Self{Self{io,base:PHY_DEFAULT,failed:false}}
    fn address(&self,bank:Bank,reg:u16)->Result<u16,Error>{
        let delta=match bank{
            Bank::Mac=>u32::from(reg),
            Bank::Phy if self.base==PHY_DEFAULT=>u32::from(reg)*2,
            Bank::Phy=>u32::from(reg.checked_sub(16).ok_or(Error::Bounds)?)*2,
        };
        let address=u16::try_from(u32::from(self.base)+delta).map_err(|_|Error::Bounds)?;
        if address&1!=0{return Err(Error::Bounds)}
        Ok(address)
    }
    fn change_page(&mut self,bank:Bank,value:u16)->Result<(),Error>{
        self.base=if bank==Bank::Phy&&value==0{PHY_DEFAULT}else{
            u16::try_from(u32::from(value)*16).map_err(|_|Error::Bounds)?
        };Ok(())
    }
    fn transaction(&mut self,bank:Bank,reg:u16,write:Option<u16>)->Result<u16,Error>{
        if self.failed{return Err(Error::Io)}
        let addr=self.address(bank,reg)?;
        let port=if bank==Bank::Phy{PHY_PORT}else{MAC_PORT};
        let op=(u32::from(addr)<<15)|write.map_or(0,|v|FLAG|u32::from(v));
        self.io.write32(port,op)?;
        if bank==Bank::Mac{
            // Readback flushes the posted write, and supplies data for reads.
            return Ok(self.io.read32(port)? as u16)
        }
        for _ in 0..10{
            self.io.delay_us(25)?;
            let value=self.io.read32(port)?;
            if value==u32::MAX{return Err(Error::Io)}
            if (value&FLAG!=0)==write.is_none(){return Ok(value as u16)}
        }
        Err(Error::Io)
    }
    pub fn apply(&mut self,bytes:&[u8])->Result<(),Error>{
        if self.failed{return Err(Error::Io)}
        let image=fw::Image::parse(bytes)?;
        let result=image.execute(self);
        if result.is_err(){self.failed=true;}
        result
    }
}
impl<R:Registers> Bus for Ocp<'_,R>{
    fn read(&mut self,bank:Bank,reg:u16)->Result<u16,Error>{
        if self.failed{return Err(Error::Io)}
        if reg==31{return Ok(if bank==Bank::Phy&&self.base==PHY_DEFAULT{0}else{self.base>>4})}
        let r=self.transaction(bank,reg,None);if r.is_err(){self.failed=true}r
    }
    fn write(&mut self,bank:Bank,reg:u16,data:u16)->Result<(),Error>{
        if self.failed{return Err(Error::Io)}
        let r=if reg==31{self.change_page(bank,data)}else{self.transaction(bank,reg,Some(data)).map(|_|())};
        if r.is_err(){self.failed=true}r
    }
    fn delay_ms(&mut self,ms:u16)->Result<(),Error>{
        if self.failed{return Err(Error::Io)}
        let r=self.io.delay_us(u32::from(ms)*1000);if r.is_err(){self.failed=true}r
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[derive(Default)]
    struct Fake{writes:Vec<(u16,u32)>,last:u32,stuck:bool,delay:u32}
    impl Registers for Fake{
        fn write32(&mut self,p:u16,v:u32)->Result<(),Error>{self.writes.push((p,v));self.last=v;Ok(())}
        fn read32(&mut self,p:u16)->Result<u32,Error>{
            Ok(if p==MAC_PORT{0x1234}else if self.stuck{self.last}else{(self.last^FLAG)&FLAG|0x1234})
        }
        fn delay_us(&mut self,t:u32)->Result<(),Error>{self.delay+=t;Ok(())}
    }
    #[test]fn address_and_io(){
        let mut io=Fake::default();let mut bus=Ocp::new(&mut io);
        assert_eq!(bus.read(Bank::Phy,2),Ok(0x1234));
        bus.write(Bank::Phy,31,0xa42).unwrap();
        bus.write(Bank::Phy,16,0x55).unwrap();
        bus.write(Bank::Mac,31,0xe00).unwrap();
        assert_eq!(bus.read(Bank::Mac,2),Ok(0x1234));
        assert_eq!(io.writes,[(PHY_PORT,0xa404u32<<15),(PHY_PORT,FLAG|(0xa420u32<<15)|0x55),(MAC_PORT,0xe002u32<<15)]);
        assert_eq!(io.delay,50);
    }
    #[test]fn timeout_latches(){
        let mut io=Fake{stuck:true,..Fake::default()};
        let mut bus=Ocp::new(&mut io);
        assert_eq!(bus.read(Bank::Phy,2),Err(Error::Io));
        assert_eq!(bus.write(Bank::Mac,2,0),Err(Error::Io));
        assert_eq!(io.writes.len(),1);assert_eq!(io.delay,250);
    }
    #[test]fn invalid_register(){
        let mut io=Fake::default();let mut bus=Ocp::new(&mut io);
        assert_eq!(bus.read(Bank::Mac,3),Err(Error::Bounds));
        assert!(io.writes.is_empty());
    }
}
