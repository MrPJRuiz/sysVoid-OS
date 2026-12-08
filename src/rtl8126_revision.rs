//! RTL8126A revision identification only. No device IO or firmware loader.
//! Hardware identifiers: Linux r8169 and BSD rge revision tables.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Silicon { A2,A3 }
impl Silicon {
    pub fn firmware_name(self)->&'static str{
        match self{Self::A2=>"rtl_nic/rtl8126a-2.fw",Self::A3=>"rtl_nic/rtl8126a-3.fw"}
    }
    pub fn marker(self)->&'static[u8]{
        match self{Self::A2=>b"SVDBG1 net=realtek-8126a2\r\n",Self::A3=>b"SVDBG1 net=realtek-8126a3\r\n"}
    }
}
/// Identify supported candidate silicon from the read-only TxConfig XID.
/// No inference about firmware availability, BAR ownership or DMA readiness.
pub fn identify(pci:u32,class:u16,tx_config:u32)->Option<Silicon>{
    if !matches!(pci,0x812610ec|0x500010ec)||class!=0x0200||tx_config==u32::MAX{return None}
    match (tx_config>>20)&0x7cf{0x649=>Some(Silicon::A2),0x64a=>Some(Silicon::A3),_=>None}
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn revisions(){
        for pci in [0x812610ec,0x500010ec]{
            assert_eq!(identify(pci,0x0200,0x64900000),Some(Silicon::A2));
            assert_eq!(identify(pci,0x0200,0x64a00000),Some(Silicon::A3));
            assert_eq!(identify(pci,0x0200,0x64901234),Some(Silicon::A2));
            assert_eq!(identify(pci,0x0200,0xffffffff),None);
            assert_eq!(identify(pci,0x0200,0x68800000),None);
            assert_eq!(identify(pci,0x0300,0x64900000),None);
        }
        assert_eq!(identify(0x100e8086,0x0200,0x64900000),None);
        assert_ne!(Silicon::A2.firmware_name(),Silicon::A3.firmware_name());
    }
}
