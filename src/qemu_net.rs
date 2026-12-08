//! QEMU-only Intel 82540EM fixture. Not a physical NIC driver.
//! Explicit test feature, TCG CPUID, exact fixture PCI identity and MAC.
use core::{arch::{asm,x86_64::__cpuid},ptr::without_provenance_mut,sync::atomic::{fence,Ordering}};
use crate::{memory::{FrameAllocator,Frame},serial};
const CFG:u32=0x80001000; // fixture bus 0, slot 2, function 0
const MAC:[u8;6]=[0x52,0x54,0,0x53,0x56,0x01];
const N:usize=8;
const LIMIT:usize=5_000_000;
#[derive(Clone,Copy)]
pub struct Endpoint {pub base:u64}
fn out32(port:u16,value:u32){unsafe{asm!("out dx,eax",in("dx")port,in("eax")value,options(nostack,preserves_flags))}}
fn in32(port:u16)->u32{let v;unsafe{asm!("in eax,dx",in("dx")port,out("eax")v,options(nostack,preserves_flags))}v}
fn cfg(off:u32)->u32{out32(0xcf8,CFG|off);in32(0xcfc)}
fn command(v:u16){out32(0xcf8,CFG|4);unsafe{asm!("out dx,ax",in("dx")0xcfcu16,in("ax")v,options(nostack,preserves_flags))}}
fn read(base:usize,off:usize)->u32{unsafe{without_provenance_mut::<u32>(base+off).read_volatile()}}
fn write(base:usize,off:usize,v:u32){unsafe{without_provenance_mut::<u32>(base+off).write_volatile(v)}}
fn page(frames:&mut FrameAllocator)->Result<Frame,&'static[u8]>{let mut f=frames.allocate().ok_or(&b"NIC fixture: out of frames\r\n"[..])?;f.clear();Ok(f)}
fn wait(mut predicate:impl FnMut()->bool)->bool{for _ in 0..LIMIT{if predicate(){return true}core::hint::spin_loop()}false}
fn fixture()->bool{
    let h=__cpuid(1);if h.ecx&(1<<31)==0{return false}
    let v=__cpuid(0x40000000);
    [v.ebx.to_le_bytes(),v.ecx.to_le_bytes(),v.edx.to_le_bytes()]==[*b"TCGT",*b"CGTC",*b"GTCG"]
}
pub fn run(frames:&mut FrameAllocator,endpoint:Option<Endpoint>)->Result<(),&'static[u8]>{
    let base=endpoint.ok_or(&b"NIC fixture: missing firmware aperture\r\n"[..])?.base;
    if !fixture()||cfg(0)!=0x100e8086||cfg(0x2c)!=0x11001af4||cfg(0x10)&!15!=base as u32||base==0||base>=0x1_0000_0000{return Err(b"NIC fixture: identity refused\r\n")}
    let base=base as usize;
    let original=cfg(4) as u16;
    // Quiesce inherited bus mastering before reset, then verify.
    command((original|2)&!4);
    if cfg(4)&7 != u32::from((original|2)&3){return Err(b"NIC fixture: PCI disable failed\r\n")}
    write(base,0xd8,u32::MAX);
    write(base,0,read(base,0)|(1<<26));
    if !wait(||read(base,0)&(1<<26)==0){return Err(b"NIC fixture: reset timed out\r\n")}
    let lo=read(base,0x5400);let hi=read(base,0x5404);
    let bytes=lo.to_le_bytes();let upper=hi.to_le_bytes();
    if [bytes[0],bytes[1],bytes[2],bytes[3],upper[0],upper[1]]!=MAC{return Err(b"NIC fixture: MAC refused\r\n")}
    let mut rx=page(frames)?;let mut tx=page(frames)?;let txbuf=page(frames)?;
    let mut buffers:[Option<Frame>;N]=core::array::from_fn(|_|None);
    for (i,slot) in buffers.iter_mut().enumerate(){let b=page(frames)?;rx.write_word(i*2,b.address());*slot=Some(b);}
    tx.write_word(0,txbuf.address());
    let addr=|offset:usize,phys:u64|{write(base,offset,phys as u32);write(base,offset+4,(phys>>32) as u32);};
    write(base,0xd8,u32::MAX);let _=read(base,0xc0);
    addr(0x2800,rx.address());write(base,0x2808,128);write(base,0x2810,0);write(base,0x2818,0);
    addr(0x3800,tx.address());write(base,0x3808,128);write(base,0x3810,0);write(base,0x3818,0);
    write(base,0x5400,u32::from_le_bytes(MAC[..4].try_into().unwrap()));
    write(base,0x5404,0x80000000|u32::from(u16::from_le_bytes(MAC[4..].try_into().unwrap())));
    write(base,0,read(base,0)|(1<<6));
    // Enable TX/RX only after all DMA buffers are owned and initialized.
    command((original|6)&!1|0x400);
    if cfg(4)&6!=6{command(original&!4);return Err(b"NIC fixture: bus master enable failed\r\n")}
    write(base,0x410,0x0060200a);
    write(base,0x400,(1<<1)|(1<<3)|(0x10<<4)|(0x40<<12));
    write(base,0x100,(1<<1)|(1<<15)|(1<<26)|(1<<4)); // EN, BAM, SECRC, MPE; 2048-byte buffers
    write(base,0x2818,(N-1) as u32);
    let result=exchange(base,&mut tx,txbuf,&rx,&buffers);
    // Stop and reset before returning. Never recycle fixture pages while DMA may be active.
    write(base,0x100,0);write(base,0x400,0);write(base,0xd8,u32::MAX);
    command((original|2)&!4);
    if cfg(4)&4!=0{crate::halt()}
    write(base,0,read(base,0)|(1<<26));
    if !wait(||read(base,0)&(1<<26)==0){crate::halt()}
    command(original&!4);
    result
}
fn exchange(base:usize,tx:&mut Frame,mut txbuf:Frame,rx:&Frame,buffers:&[Option<Frame>;N])->Result<(),&'static[u8]>{
    // Isolated QEMU peer: one IPv6 router solicitation, independently checked RA.
    let mut ip=[0u8;56];
    let n=crate::net_ipv6::router_solicitation([0;16],MAC,&mut ip).map_err(|_|&b"NIC fixture: RS encode failed\r\n"[..])?;
    let mut frame=[0u8;70];
    frame[..6].copy_from_slice(&[0x33,0x33,0,0,0,2]);frame[6..12].copy_from_slice(&MAC);frame[12..14].copy_from_slice(&[0x86,0xdd]);frame[14..14+n].copy_from_slice(&ip[..n]);
    txbuf.copy_bytes(&frame[..14+n]);
    // legacy TX descriptor: length, EOP|IFCS|RS; status initially zero
    tx.write_word(1,(14+n) as u64 | (0x0bu64<<24));
    fence(Ordering::SeqCst);write(base,0x3818,1);
    let status=|a:u64|unsafe{without_provenance_mut::<u8>(a as usize).read_volatile()};
    if !wait(||status(tx.address()+12)&1!=0){return Err(b"NIC fixture: TX timeout\r\n")}
    serial::write(b"sysVoid: native QEMU NIC TX descriptor completed\r\n");
    // QEMU e1000 can defer RX queue delivery for 1 virtual second after RCTL.
    // Poll a real MMIO register as well as DMA memory to yield to device emulation.
    for _ in 0..100_000_000usize {
        let _=read(base,8);
        for (i,b) in buffers.iter().enumerate(){
            let d=rx.address()+i as u64*16;
            if status(d+12)&3!=3||status(d+13)!=0{continue}
            fence(Ordering::SeqCst);
            let len=usize::from(unsafe{without_provenance_mut::<u16>((d+8) as usize).read_volatile()});
            if !(54..=2048).contains(&len){continue}
            let mut bytes=[0u8;2048];let a=b.as_ref().unwrap().address();
            for (j,v) in bytes[..len].iter_mut().enumerate(){*v=status(a+j as u64)}
            if bytes[12..14]!=[0x86,0xdd]{continue}
            if let Ok(p)=crate::net_ipv6::parse(&bytes[14..len]){
                if p.src==[0xfe,0x80,0,0,0,0,0,0,0,0,0,0,0,0,0,2] && crate::net_ipv6::advertisement(&p).is_ok(){
                    serial::write(b"sysVoid: native QEMU NIC IPv6 router advertisement received\r\n");
                    return Ok(())
                }
            }
        }
        core::hint::spin_loop();
    }
    Err(b"NIC fixture: RX router advertisement timeout\r\n")
}
