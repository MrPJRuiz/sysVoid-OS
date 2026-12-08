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
const ROUTER:[u8;6]=[0x52,0x54,0,0x53,0x56,0x02];
const GUEST_IP:[u8;16]=[0xfe,0x80,0,0,0,0,0,0,0,0,0,0,0,0,0,1];
const ROUTER_IP:[u8;16]=[0xfe,0x80,0,0,0,0,0,0,0,0,0,0,0,0,0,2];
fn byte(a:u64)->u8{unsafe{without_provenance_mut::<u8>(a as usize).read_volatile()}}
fn transmit(base:usize,tx:&mut Frame,buf:&mut Frame,index:usize,frame:&[u8])->Result<(),&'static[u8]>{
    if index>=N-1||!(60..=1514).contains(&frame.len()){return Err(b"NIC fixture: TX bounds\r\n")}
    buf.copy_bytes(frame);
    tx.write_word(index*2,buf.address());
    tx.write_word(index*2+1,frame.len() as u64|(0x0bu64<<24));
    fence(Ordering::SeqCst);write(base,0x3818,(index+1)as u32);
    if !wait(||byte(tx.address()+index as u64*16+12)&1!=0){return Err(b"NIC fixture: TX timeout\r\n")}
    fence(Ordering::SeqCst);Ok(())
}
fn receive(base:usize,rx:&Frame,buffers:&[Option<Frame>;N],cursor:&mut usize,mut accept:impl FnMut(&[u8])->bool)->Result<(),&'static[u8]>{
    // Bounded one-shot ring: never return a consumed descriptor to the device.
    for _ in 0..100_000_000usize{
        let _=read(base,8);
        while *cursor<N-1{
            let i=*cursor;let d=rx.address()+i as u64*16;
            if byte(d+12)&1==0{break}
            fence(Ordering::SeqCst);*cursor+=1;
            if byte(d+12)&3!=3||byte(d+13)!=0{continue}
            let len=usize::from(unsafe{without_provenance_mut::<u16>((d+8)as usize).read_volatile()});
            if !(54..=2048).contains(&len){continue}
            let mut bytes=[0u8;2048];let a=buffers[i].as_ref().unwrap().address();
            for(j,v)in bytes[..len].iter_mut().enumerate(){*v=byte(a+j as u64)}
            if accept(&bytes[..len]){return Ok(())}
        }
        if *cursor>=N-1{return Err(b"NIC fixture: RX ring exhausted\r\n")}
        core::hint::spin_loop();
    }
    Err(b"NIC fixture: RX timeout\r\n")
}
fn exchange(base:usize,tx:&mut Frame,mut txbuf:Frame,rx:&Frame,buffers:&[Option<Frame>;N])->Result<(),&'static[u8]>{
    let mut ip=[0u8;56];
    let n=crate::net_ipv6::router_solicitation([0;16],MAC,&mut ip).map_err(|_|&b"NIC fixture: RS encode failed\r\n"[..])?;
    let mut frame=[0u8;70];
    frame[..6].copy_from_slice(&[0x33,0x33,0,0,0,2]);frame[6..12].copy_from_slice(&MAC);frame[12..14].copy_from_slice(&[0x86,0xdd]);frame[14..14+n].copy_from_slice(&ip[..n]);
    transmit(base,tx,&mut txbuf,0,&frame[..14+n])?;
    serial::write(b"sysVoid: native QEMU NIC TX descriptor completed\r\n");
    let mut cursor=0;
    let ra_result=receive(base,rx,buffers,&mut cursor,|b|{
        if b[..6]!=[0x33,0x33,0,0,0,1]||b[6..12]!=ROUTER||b[12..14]!=[0x86,0xdd]{return false}
        crate::net_ipv6::parse(&b[14..]).is_ok_and(|p|p.src==ROUTER_IP&&crate::net_ipv6::advertisement(&p).is_ok())
    });
    #[cfg(feature="qemu-net-ipv4-self-test")]
    {
        if ra_result!=Err(&b"NIC fixture: RX timeout\r\n"[..]){return Err(b"NIC fixture: expected isolated IPv6 discovery timeout\r\n")}
        let policy=crate::net_policy::Policy{enabled:true,ipv6_ready:false,ipv4_ready:true};
        if policy.first()!=crate::net_policy::State::Try(crate::net_policy::Family::V4){return Err(b"NIC fixture: fallback policy refused\r\n")}
        serial::write(b"sysVoid: native QEMU NIC IPv6 discovery timed out; IPv4 fallback selected\r\n");
        return ipv4_fallback(base,tx,&mut txbuf,rx,buffers,&mut cursor);
    }
    #[cfg(not(feature="qemu-net-ipv4-self-test"))]
    ra_result?;
    serial::write(b"sysVoid: native QEMU NIC IPv6 router advertisement received\r\n");
    // Discover the peer's link-layer address through an actual NS/NA exchange.
    // The fixture uses static addresses and a bounded polling window, not SLAAC.
    let ns=crate::net_nd::resolve(GUEST_IP,ROUTER_IP,MAC)
        .map_err(|_|&b"NIC fixture: neighbor solicitation failed\r\n"[..])?;
    let mut neighbor=[0u8;86];
    let dest=crate::net_ipv6::multicast_mac(crate::net_ipv6::solicited_node(ROUTER_IP))
        .ok_or(&b"NIC fixture: multicast mapping failed\r\n"[..])?;
    neighbor[..6].copy_from_slice(&dest);neighbor[6..12].copy_from_slice(&MAC);neighbor[12..14].copy_from_slice(&[0x86,0xdd]);neighbor[14..].copy_from_slice(&ns);
    transmit(base,tx,&mut txbuf,1,&neighbor)?;
    let mut resolved=None;
    receive(base,rx,buffers,&mut cursor,|b|{
        if b[..6]!=MAC||b[12..14]!=[0x86,0xdd]{return false}
        let Ok(p)=crate::net_ipv6::parse(&b[14..])else{return false};
        let pending=crate::net_nd::Pending{local:GUEST_IP,target:ROUTER_IP,expires:1};
        resolved=pending.accept(&p,b[6..12].try_into().unwrap(),0).ok();resolved.is_some()
    })?;
    let resolved=resolved.ok_or(&b"NIC fixture: neighbor missing\r\n"[..])?;
    serial::write(b"sysVoid: native QEMU NIC IPv6 neighbor resolution verified\r\n");
    // Static fixture addresses and fixed DNS tuple:
    // isolated peer only. Do not use these as production address or entropy policy.
    let mut dns=[0u8;512];
    let n=crate::net_dns::query("jarvis.example",0x5356,crate::net_dns::Family::V6,&mut dns)
        .map_err(|_|&b"NIC fixture: DNS encode failed\r\n"[..])?;
    let mut datagram=[0u8;574];
    datagram[..6].copy_from_slice(&resolved);datagram[6..12].copy_from_slice(&MAC);datagram[12..14].copy_from_slice(&[0x86,0xdd]);
    let size=crate::net_ipv6::encode_udp(GUEST_IP,ROUTER_IP,53056,53,&dns[..n],&mut datagram[14..])
        .map_err(|_|&b"NIC fixture: UDP encode failed\r\n"[..])?;
    transmit(base,tx,&mut txbuf,2,&datagram[..14+size])?;
    receive(base,rx,buffers,&mut cursor,|b|{
        if b[..6]!=MAC||b[6..12]!=resolved||b[12..14]!=[0x86,0xdd]{return false}
        let Ok(p)=crate::net_ipv6::parse(&b[14..])else{return false};
        if p.src!=ROUTER_IP||p.dst!=GUEST_IP||p.payload.len()<8||p.payload[..4]!=[0,53,0xcf,0x40]{return false}
        let Ok(d)=crate::net_ipv6::udp_payload(&p)else{return false};
        let Ok(a)=crate::net_dns::response(d,0x5356,"jarvis.example",crate::net_dns::Family::V6)else{return false};
        let expected=[0x20,1,0x0d,0xb8,0x53,0x56,0,0,0,0,0,0,0,0,0,2];
        a.entries[0].is_some_and(|r|r.address==crate::net_dns::Address::V6(expected))
    })?;
    serial::write(b"sysVoid: native QEMU NIC IPv6 UDP DNS AAAA exchange verified\r\n");
    // Exact, isolated active-open test with a known peer. No TLS or stream service.
    let mut open=crate::net_tcp::Open::start(53057,443,0x53560001)
        .map_err(|_|&b"NIC fixture: TCP open failed\r\n"[..])?;
    let syn=open.syn().map_err(|_|&b"NIC fixture: TCP SYN failed\r\n"[..])?;
    let mut tcp=[0u8;128];
    tcp[..6].copy_from_slice(&resolved);tcp[6..12].copy_from_slice(&MAC);tcp[12..14].copy_from_slice(&[0x86,0xdd]);
    let n=crate::net_tcp::encode(GUEST_IP,ROUTER_IP,&syn,&mut tcp[14..])
        .map_err(|_|&b"NIC fixture: TCP encode failed\r\n"[..])?;
    transmit(base,tx,&mut txbuf,3,&tcp[..14+n])?;
    let mut ack=None;
    receive(base,rx,buffers,&mut cursor,|b|{
        if b[..6]!=MAC||b[6..12]!=resolved||b[12..14]!=[0x86,0xdd]{return false}
        let Ok(p)=crate::net_ipv6::parse(&b[14..])else{return false};
        if p.src!=ROUTER_IP||p.dst!=GUEST_IP{return false}
        let Ok(s)=crate::net_tcp::decode(&p)else{return false};
        if s.seq!=0x53560002{return false}
        ack=open.accept(&s).ok();ack.is_some()
    })?;
    let ack=ack.ok_or(&b"NIC fixture: TCP SYN ACK missing\r\n"[..])?;
    let n=crate::net_tcp::encode(GUEST_IP,ROUTER_IP,&ack,&mut tcp[14..])
        .map_err(|_|&b"NIC fixture: TCP ACK encode failed\r\n"[..])?;
    transmit(base,tx,&mut txbuf,4,&tcp[..14+n])?;
    serial::write(b"sysVoid: native QEMU NIC IPv6 TCP active-open handshake sent\r\n");
    let request=open.send(b"SYSVOID-PING").map_err(|_|&b"NIC fixture: TCP send failed\r\n"[..])?;
    let n=crate::net_tcp::encode(GUEST_IP,ROUTER_IP,&request,&mut tcp[14..])
        .map_err(|_|&b"NIC fixture: TCP data encode failed\r\n"[..])?;
    transmit(base,tx,&mut txbuf,5,&tcp[..14+n])?;
    let mut data_ack=None;
    receive(base,rx,buffers,&mut cursor,|b|{
        if b[..6]!=MAC||b[6..12]!=resolved||b[12..14]!=[0x86,0xdd]{return false}
        let Ok(p)=crate::net_ipv6::parse(&b[14..])else{return false};
        if p.src!=ROUTER_IP||p.dst!=GUEST_IP{return false}
        let Ok(s)=crate::net_tcp::decode(&p)else{return false};
        if s.data!=b"SYSVOID-PONG"{return false}
        data_ack=open.receive_data(&s).ok();data_ack.is_some()
    })?;
    let ack=data_ack.ok_or(&b"NIC fixture: TCP response missing\r\n"[..])?;
    let n=crate::net_tcp::encode(GUEST_IP,ROUTER_IP,&ack,&mut tcp[14..])
        .map_err(|_|&b"NIC fixture: TCP response ACK encode failed\r\n"[..])?;
    transmit(base,tx,&mut txbuf,6,&tcp[..14+n])?;
    serial::write(b"sysVoid: native QEMU NIC IPv6 TCP payload roundtrip verified\r\n");
    Ok(())
}

#[cfg(feature="qemu-net-ipv4-self-test")]
fn ipv4_fallback(base:usize,tx:&mut Frame,txbuf:&mut Frame,rx:&Frame,buffers:&[Option<Frame>;N],cursor:&mut usize)->Result<(),&'static[u8]>{
    use crate::{net_dhcp4 as dhcp,net_wire as wire};
    let mut client=dhcp::Client::new(MAC,0x53560042).map_err(|_|&b"NIC fixture: DHCP client failed\r\n"[..])?;
    let mut message=[0u8;300];let mut frame=[0u8;342];
    for step in 1..=2{
        let n=client.outgoing(&mut message).map_err(|_|&b"NIC fixture: DHCP encode failed\r\n"[..])?;
        frame[..6].fill(255);frame[6..12].copy_from_slice(&MAC);frame[12..14].copy_from_slice(&[8,0]);
        let n=wire::encode_udp([0;4],[255;4],68,67,&message[..n],&mut frame[14..]).map_err(|_|&b"NIC fixture: DHCP UDP failed\r\n"[..])?;
        transmit(base,tx,txbuf,step,&frame[..14+n])?;
        receive(base,rx,buffers,cursor,|b|{
            let Ok(e)=wire::ethernet(b)else{return false};
            if e.kind!=0x0800||e.src!=ROUTER||(e.dst!=MAC&&e.dst!=[255;6]){return false}
            let Ok(p)=wire::ipv4(e.payload)else{return false};
            if p.src!=[192,0,2,1]||p.dst!=[255;4]{return false}
            let Ok(u)=wire::udp(&p)else{return false};
            u.src==67&&u.dst==68&&client.incoming(u.payload).is_ok()
        })?;
    }
    if !matches!(client.state,dhcp::State::Tentative(l) if l.address==[192,0,2,20]&&l.server==[192,0,2,1]){
        return Err(b"NIC fixture: DHCP lease mismatch\r\n")
    }
    serial::write(b"sysVoid: native QEMU NIC IPv4 DHCP tentative lease verified\r\n");
    Ok(())
}
