//! Read-only network PCI identification. Never enables decoding or bus mastering.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Candidate {
    Realtek5g,
    IntelWifi7,
    OtherEthernet,
    OtherNetwork,
}
pub fn identify(id: u32, class: u16) -> Option<Candidate> {
    if class >> 8 != 2 { return None; }
    let vendor = id as u16;
    let device = (id >> 16) as u16;
    Some(match (vendor, device, class) {
        (0x10ec, 0x8126 | 0x5000, 0x0200) => Candidate::Realtek5g,
        (0x8086, 0x272b | 0x272d, 0x0280) => Candidate::IntelWifi7,
        (_, _, 0x0200) => Candidate::OtherEthernet,
        _ => Candidate::OtherNetwork,
    })
}
impl Candidate {
    pub fn marker(self) -> &'static [u8] {
        match self {
            Self::Realtek5g => b"SVDBG1 net=realtek5g-candidate\r\n",
            Self::IntelWifi7 => b"SVDBG1 net=intel-wifi7-candidate\r\n",
            Self::OtherEthernet => b"SVDBG1 net=other-ethernet\r\n",
            Self::OtherNetwork => b"SVDBG1 net=other-network\r\n",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn matching() {
        assert_eq!(identify(0x812610ec,0x0200),Some(Candidate::Realtek5g));
        assert_eq!(identify(0x500010ec,0x0200),Some(Candidate::Realtek5g));
        assert_eq!(identify(0x272b8086,0x0280),Some(Candidate::IntelWifi7));
        assert_eq!(identify(0x100e8086,0x0200),Some(Candidate::OtherEthernet));
        assert_eq!(identify(0x812610ec,0x0300),None);
        assert_eq!(identify(0x812610ec,0x0280),Some(Candidate::OtherNetwork));
    }
}
