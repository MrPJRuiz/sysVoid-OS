//! Guarded QEMU-only virtio GPU 2D control queue qualification.
//! Never passes application addresses to a device. No IOMMU / hardware trust claim.
use crate::{memory::{Frame,FrameAllocator},virtio_gpu_pci::{Endpoint,Transport}};
use core::{ptr::{without_provenance,without_provenance_mut},sync::atomic::{fence,Ordering}};
type Result<T>=core::result::Result<T,&'static [u8]>;
const POLL:usize=12_000_000;
const Q:u16=8;
fn read<T:Copy>(a:usize)->T{unsafe{without_provenance::<T>(a).read_volatile()}}
fn write<T>(a:usize,v:T){unsafe{without_provenance_mut::<T>(a).write_volatile(v)}}
fn page(frames:&mut FrameAllocator)->Result<Frame>{
    let mut p=frames.allocate().ok_or(&b"virtio DMA page unavailable"[..])?;p.clear();Ok(p)
}
fn reset(c:usize)->bool{
    write(c+20,0u8);
    for _ in 0..POLL{if read::<u8>(c+20)==0{return true;}core::hint::spin_loop();}
    false
}
struct Queue{desc:Frame,avail:Frame,used:Frame,io:Frame,index:u16,notify:usize}
impl Queue{
    fn new(frames:&mut FrameAllocator,t:Transport)->Result<Self>{
        let c=t.common.base;
        if !reset(c){return Err(b"virtio GPU reset timed out");}
        write(c+20,1u8);write(c+20,3u8);
        write(c,1u32);
        if read::<u32>(c+4)&1==0{return Err(b"virtio modern feature absent");}
        write(c+8,0u32);write(c+12,0u32);write(c+8,1u32);write(c+12,1u32);
        write(c+20,11u8);
        if read::<u8>(c+20)&8==0{return Err(b"virtio feature negotiation refused");}
        if read::<u16>(c+18)<1{return Err(b"virtio GPU control queue absent");}
        write(c+22,0u16);
        if read::<u16>(c+24)<Q||read::<u16>(c+28)!=0{return Err(b"virtio queue unavailable");}
        let notify=t.doorbell(read::<u16>(c+30)).ok_or(&b"virtio doorbell outside capability"[..])?;
        let queue=Self{desc:page(frames)?,avail:page(frames)?,used:page(frames)?,io:page(frames)?,index:0,notify};
        write(c+24,Q);write(c+16,0xffffu16);write(c+26,0xffffu16);
        for (offset,address) in [(32,queue.desc.address()),(40,queue.avail.address()),(48,queue.used.address())]{
            write(c+offset,address as u32);write(c+offset+4,(address>>32)as u32);
        }
        write(queue.avail.address()as usize,1u16); // suppress used notifications
        fence(Ordering::SeqCst);
        write(c+28,1u16);write(c+20,15u8);
        if read::<u8>(c+20)&15!=15||read::<u16>(c+28)!=1{return Err(b"virtio GPU queue enable refused");}
        Ok(queue)
    }
    fn submit(&mut self,command:&[u8],response_len:usize,expected:u32,fence_id:u64)->Result<[u8;408]>{
        if command.len()>256||!(24..=408).contains(&response_len){return Err(b"virtio command bounds");}
        let d=self.desc.address()as usize;let a=self.avail.address()as usize;let u=self.used.address()as usize;let p=self.io.address()as usize;
        self.io.clear();self.io.copy_bytes(command);
        // Two fixed descriptors: kernel-owned request, kernel-owned response.
        write(d,p as u64);write(d+8,command.len()as u32);write(d+12,1u16);write(d+14,1u16);
        write(d+16,(p+512)as u64);write(d+24,response_len as u32);write(d+28,2u16);write(d+30,0u16);
        write(a+4+2*usize::from(self.index%Q),0u16);
        fence(Ordering::SeqCst);
        let next=self.index.wrapping_add(1);write(a+2,next);
        fence(Ordering::SeqCst);write(self.notify,0u16);
        for _ in 0..POLL{
            let completed=read::<u16>(u+2);
            if completed!=self.index{
                fence(Ordering::SeqCst);
                let at=u+4+8*usize::from(self.index%Q);
                if completed!=next||read::<u32>(at)!=0||read::<u32>(at+4)as usize!=response_len{return Err(b"virtio GPU completion invalid");}
                self.index=next;
                let mut raw=[0;408];for (i,b) in raw[..response_len].iter_mut().enumerate(){*b=read(p+512+i);}
                if u32::from_le_bytes(raw[..4].try_into().unwrap())!=expected
                    ||u32::from_le_bytes(raw[4..8].try_into().unwrap())&1==0
                    ||u64::from_le_bytes(raw[8..16].try_into().unwrap())!=fence_id{return Err(b"virtio GPU response or fence invalid");}
                return Ok(raw);
            }
            core::hint::spin_loop();
        }
        Err(b"virtio GPU control queue timeout")
    }
}
fn command(op:u32,id:u64)->[u8;56]{
    let mut b=[0;56];b[..4].copy_from_slice(&op.to_le_bytes());b[4..8].copy_from_slice(&1u32.to_le_bytes());b[8..16].copy_from_slice(&id.to_le_bytes());b
}
fn word(b:&mut[u8],at:usize,value:u32){b[at..at+4].copy_from_slice(&value.to_le_bytes());}
fn run(frames:&mut FrameAllocator,t:Transport)->Result<()>{
    let mut q=Queue::new(frames,t)?;
    let pixels=crate::software_gpu::qualification().map_err(|_| &b"GPU software reference refused"[..])?;
    let mut backing=page(frames)?;
    let mut raw=[0;4096];
    // B8G8R8X8_UNORM: convert the reference engine's COLORREF to BGRA bytes.
    for (i,&c) in pixels.iter().enumerate(){raw[i*4..i*4+4].copy_from_slice(&[(c>>16)as u8,(c>>8)as u8,c as u8,255]);}
    backing.copy_bytes(&raw);
    let info=q.submit(&command(0x100,1)[..24],408,0x1101,1)?;
    for i in 0..16{
        let at=24+24*i;let enabled=u32::from_le_bytes(info[at+16..at+20].try_into().unwrap());
        if enabled>1{return Err(b"virtio display response flags invalid");}
    }
    // Create a private 32x32 host 2D resource, attach one owned backing page,
    // transfer it to the host, detach and unref. No scanout is changed.
    let mut b=command(0x101,2);word(&mut b,24,1);word(&mut b,28,2);word(&mut b,32,32);word(&mut b,36,32);
    q.submit(&b[..40],24,0x1100,2)?;
    let mut b=command(0x106,3);word(&mut b,24,1);word(&mut b,28,1);
    b[32..40].copy_from_slice(&backing.address().to_le_bytes());word(&mut b,40,4096);
    q.submit(&b[..48],24,0x1100,3)?;
    let mut b=command(0x105,4);word(&mut b,32,32);word(&mut b,36,32);word(&mut b,48,1);
    q.submit(&b,24,0x1100,4)?;
    let mut b=command(0x107,5);word(&mut b,24,1);q.submit(&b[..32],24,0x1100,5)?;
    let mut b=command(0x102,6);word(&mut b,24,1);q.submit(&b[..32],24,0x1100,6)?;
    // Do not recycle DMA memory until the device reset is observed.
    if !reset(t.common.base){return Err(b"virtio GPU quiescence failed");}
    Ok(())
}
fn pci_select(address:u32){
    // Guarded segment-zero QEMU function, firmware BDF verified above.
    unsafe{core::arch::asm!("out dx,eax",in("dx")0xcf8u16,in("eax")address,options(nomem,nostack,preserves_flags));}
}
fn pci_id(address:u32)->u32{
    pci_select(address);let value:u32;
    unsafe{core::arch::asm!("in eax,dx",in("dx")0xcfcu16,out("eax")value,options(nomem,nostack,preserves_flags));}
    value
}
fn bus_master(address:u32,enabled:bool)->bool{
    if pci_id(address)!=0x10501af4{return false;}
    pci_select(address|4);let before:u16;
    unsafe{core::arch::asm!("in ax,dx",in("dx")0xcfcu16,out("ax")before,options(nomem,nostack,preserves_flags));}
    if before&2==0{return false;}
    let after=if enabled{before|4}else{before&!4};
    unsafe{core::arch::asm!("out dx,ax",in("dx")0xcfcu16,in("ax")after,options(nomem,nostack,preserves_flags));}
    let observed:u16;
    unsafe{core::arch::asm!("in ax,dx",in("dx")0xcfcu16,out("ax")observed,options(nomem,nostack,preserves_flags));}
    observed==after
}
pub fn qualify(frames:&mut FrameAllocator,endpoint:Endpoint)->Result<()>{
    let t=endpoint.transport;let address=endpoint.config_address;
    if !bus_master(address,false)||!reset(t.common.base){return Err(b"virtio GPU initial isolation/reset refused");}
    if !bus_master(address,true){return Err(b"virtio GPU bus mastering refused");}
    let checkpoint=frames.checkpoint();
    let result=run(frames,t);
    // Attempt both independently; never recycle DMA pages unless the device
    // confirmed reset and PCI bus-master enable was cleared and read back.
    let quiesced=reset(t.common.base);
    let disabled=bus_master(address,false);
    if !quiesced||!disabled{return Err(b"virtio GPU quiescence failed; DMA pages retained");}
    unsafe{frames.rewind(checkpoint);}
    result
}
