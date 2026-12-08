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
        let low=if cfg!(feature="virtio-3d-capset-self-test"){
            write(c,0u32);
            if read::<u32>(c+4)&1==0{return Err(b"virtio GPU VIRGL feature absent");}
            if t.device.is_none(){return Err(b"virtio GPU device configuration absent");}
            1u32
        }else{0};
        write(c+8,0u32);write(c+12,low);write(c+8,1u32);write(c+12,1u32);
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
// Original fixed-function render/readback probe. All IDs, resource geometry
// and command packets are supervisor-generated; no user command submission.
// Protocol: virtio GPU control commands and public VirGL command word layout.
#[cfg(feature="virtio-3d-render-self-test")]
fn render_3d(q:&mut Queue,frames:&mut FrameAllocator)->Result<()>{
    const CTX:u32=1;const RES:u32=1;const SURF:u32=2;
    const SIDE:u32=16;const BYTES:usize=(SIDE*SIDE*4)as usize;
    const FORMAT:u32=67; // RGBA8 UNORM
    let backing=page(frames)?;
    let addr=backing.address()as usize;
    let mut ctx=[0u8;96];ctx[..24].copy_from_slice(&command(0x200,200)[..24]);
    word(&mut ctx,16,CTX);word(&mut ctx,24,7);ctx[32..39].copy_from_slice(b"sysVoid");
    crate::serial::write(b"sysVoid: creating virtio 3D context\r\n");
    q.submit(&ctx,24,0x1100,200)?;
    let mut res=[0u8;72];res[..24].copy_from_slice(&command(0x204,201)[..24]);
    for (i,v) in [RES,2,FORMAT,2,SIDE,SIDE,1,1,0,0,0,0].into_iter().enumerate(){word(&mut res,24+i*4,v);}
    q.submit(&res,24,0x1100,201)?;
    let mut attach=command(0x106,202);word(&mut attach,24,RES);word(&mut attach,28,1);
    attach[32..40].copy_from_slice(&backing.address().to_le_bytes());word(&mut attach,40,4096);
    q.submit(&attach[..48],24,0x1100,202)?;
    let mut ctx_res=command(0x202,203);word(&mut ctx_res,16,CTX);word(&mut ctx_res,24,RES);
    q.submit(&ctx_res[..32],24,0x1100,203)?;
    let packet=|q:&mut Queue,id:u64,words:&[u32]|->Result<()>{
        if words.is_empty()||words.len()>48{return Err(b"virgl probe command budget");}
        let mut b=[0u8;224];b[..24].copy_from_slice(&command(0x207,id)[..24]);
        word(&mut b,16,CTX);word(&mut b,24,(words.len()*4)as u32);
        for (i,&v) in words.iter().enumerate(){word(&mut b,32+4*i,v);}
        q.submit(&b[..32+4*words.len()],24,0x1100,id)?;Ok(())
    };
    // Surface object and framebuffer binding. Command headers encode
    // 8-bit command, 8-bit object type and 16-bit payload length.
    packet(q,204,&[(5<<16)|(8<<8)|1,SURF,RES,FORMAT,0,0,(3<<16)|5,1,0,SURF])?;
    // Two independent colors prevent a zero or stale readback from passing.
    for (i,(rgba,expected)) in [([1.0f32,0.0,0.0,1.0],[255u8,0,0,255]),([0.0,1.0,0.0,1.0],[0,255,0,255])].into_iter().enumerate(){
        for j in 0..4096{write(addr+j,0xa5u8);}
        fence(Ordering::SeqCst);
        let id=205+2*i as u64;
        packet(q,id,&[(8<<16)|7,4,rgba[0].to_bits(),rgba[1].to_bits(),rgba[2].to_bits(),rgba[3].to_bits(),0,0,0])?;
        let mut transfer=[0u8;72];transfer[..24].copy_from_slice(&command(0x206,id+1)[..24]);
        word(&mut transfer,16,CTX);
        for (at,v) in [(36,SIDE),(40,SIDE),(44,1),(56,RES),(64,SIDE*4),(68,SIDE*SIDE*4)]{word(&mut transfer,at,v);}
        q.submit(&transfer,24,0x1100,id+1)?;
        fence(Ordering::SeqCst);
        for j in 0..BYTES{if read::<u8>(addr+j)!=expected[j%4]{return Err(b"virgl renderer pixel oracle mismatch");}}
        for j in BYTES..4096{if read::<u8>(addr+j)!=0xa5{return Err(b"virgl readback guard overwritten");}}
    }
    // A second independent device resource starts blue. Copy a non-square
    // interior region from the last green render into its offset rectangle.
    // No CPU writes to either texture are used to create the expected pixels.
    const DST:u32=3;const DST_SURF:u32=4;
    let dst_backing=page(frames)?;let dst_addr=dst_backing.address()as usize;
    word(&mut res,24,DST);res[8..16].copy_from_slice(&220u64.to_le_bytes());
    q.submit(&res,24,0x1100,220)?;
    word(&mut attach,24,DST);attach[8..16].copy_from_slice(&221u64.to_le_bytes());
    attach[32..40].copy_from_slice(&dst_backing.address().to_le_bytes());
    q.submit(&attach[..48],24,0x1100,221)?;
    word(&mut ctx_res,24,DST);ctx_res[8..16].copy_from_slice(&222u64.to_le_bytes());
    q.submit(&ctx_res[..32],24,0x1100,222)?;
    packet(q,223,&[(5<<16)|(8<<8)|1,DST_SURF,DST,FORMAT,0,0,(3<<16)|5,1,0,DST_SURF])?;
    packet(q,224,&[(8<<16)|7,4,0,0,1.0f32.to_bits(),1.0f32.to_bits(),0,0,0])?;
    // VirGL RESOURCE_COPY_REGION, 13 payload words. Separate source and
    // destination levels, origins, and extent; all values are kernel-owned.
    packet(q,225,&[(13<<16)|17,DST,0,3,5,0,RES,0,1,2,0,7,4,1])?;
    for j in 0..4096{write(dst_addr+j,0xa5u8);write(addr+j,0xa5u8);}
    fence(Ordering::SeqCst);
    for (id,resource,base) in [(226u64,DST,dst_addr),(227,RES,addr)]{
        let mut transfer=[0u8;72];transfer[..24].copy_from_slice(&command(0x206,id)[..24]);
        word(&mut transfer,16,CTX);
        for (at,v) in [(36,SIDE),(40,SIDE),(44,1),(56,resource),(64,SIDE*4),(68,SIDE*SIDE*4)]{word(&mut transfer,at,v);}
        q.submit(&transfer,24,0x1100,id)?;
        fence(Ordering::SeqCst);
        for y in 0..SIDE as usize{for x in 0..SIDE as usize{
            let color=if resource==RES||((3..10).contains(&x)&&(5..9).contains(&y)){[0,255,0,255]}else{[0,0,255,255]};
            let at=base+4*(y*SIDE as usize+x);
            for (i,v) in color.into_iter().enumerate(){if read::<u8>(at+i)!=v{return Err(b"virgl region copy pixel mismatch");}}
        }}
        for j in BYTES..4096{if read::<u8>(base+j)!=0xa5{return Err(b"virgl region copy guard overwritten");}}
    }
    // Execute an original programmable draw in the same guarded context.
    // Use a centered 8x8 quad (two triangles) to distinguish rasterization
    // from a framebuffer clear, and arithmetic in the fragment program.
    const VB:u32=5;const VE:u32=6;const VS:u32=7;const FS:u32=8;
    const BLEND:u32=9;const RASTER:u32=10;const DSA:u32=11;
    let mut vertex_resource=[0u8;72];
    vertex_resource[..24].copy_from_slice(&command(0x204,240)[..24]);
    for (i,v) in [VB,0,64,16,96,1,1,1,0,0,0,0].into_iter().enumerate(){word(&mut vertex_resource,24+4*i,v);}
    q.submit(&vertex_resource,24,0x1100,240)?;
    let mut b=command(0x202,241);word(&mut b,16,CTX);word(&mut b,24,VB);q.submit(&b[..32],24,0x1100,241)?;
    let mut vertices=[0u32;36];
    vertices[..12].copy_from_slice(&[(35<<16)|9,VB,0,0,96,0,0,0,0,96,1,1]);
    for (i,(x,y)) in [(-0.5f32,-0.5f32),(0.5,-0.5),(0.5,0.5),(-0.5,-0.5),(0.5,0.5),(-0.5,0.5)].into_iter().enumerate(){
        vertices[12+i*4..16+i*4].copy_from_slice(&[x.to_bits(),y.to_bits(),0,1.0f32.to_bits()]);
    }
    packet(q,242,&vertices)?;
    packet(q,243,&[(5<<16)|(5<<8)|1,VE,0,0,0,31,(1<<16)|(5<<8)|2,VE,(3<<16)|6,16,0,VB])?;
    let shader=|q:&mut Queue,id:u64,handle:u32,stage:u32,text:&[u8]|->Result<()>{
        if text.is_empty()||text.len()>164||text.last()!=Some(&0){return Err(b"virtio shader text budget");}
        let n=(text.len()+3)/4;
        let mut words=[0u32;48];
        words[..6].copy_from_slice(&[(((5+n)as u32)<<16)|(4<<8)|1,handle,stage,text.len()as u32,300,0]);
        for (i,&byte) in text.iter().enumerate(){words[6+i/4]|=u32::from(byte)<<(8*(i%4));}
        packet(q,id,&words[..6+n])
    };
    shader(q,244,VS,0,b"VERT\nDCL IN[0]\nDCL OUT[0], POSITION\n0: MOV OUT[0], IN[0]\n1: END\n\0")?;
    shader(q,245,FS,1,b"FRAG\nDCL OUT[0], COLOR\nIMM[0] FLT32 {0.25, 0.0, 0.5, 0.5}\n0: ADD OUT[0], IMM[0], IMM[0]\n1: END\n\0")?;
    packet(q,246,&[(2<<16)|31,VS,0,(2<<16)|31,FS,1])?;
    let mut blend=[0u32;14];blend[0]=(11<<16)|(1<<8)|1;blend[1]=BLEND;blend[4]=15<<27;blend[12]=(1<<16)|(1<<8)|2;blend[13]=BLEND;
    packet(q,247,&blend)?;
    packet(q,248,&[(9<<16)|(2<<8)|1,RASTER,(1<<29)|(1<<30)|2,1.0f32.to_bits(),0,0,1.0f32.to_bits(),0,0,0,(1<<16)|(2<<8)|2,RASTER])?;
    packet(q,249,&[(5<<16)|(3<<8)|1,DSA,0,0,0,0,(1<<16)|(3<<8)|2,DSA])?;
    packet(q,250,&[(7<<16)|4,0,8.0f32.to_bits(),8.0f32.to_bits(),0.5f32.to_bits(),8.0f32.to_bits(),8.0f32.to_bits(),0.5f32.to_bits()])?;
    packet(q,251,&[(8<<16)|7,4,0,0,0,1.0f32.to_bits(),0,0,0])?;
    packet(q,252,&[(12<<16)|8,0,6,4,0,1,0,0,0,0,0,5,0])?;
    for j in 0..4096{write(dst_addr+j,0xa5u8);}
    fence(Ordering::SeqCst);
    let mut transfer=[0u8;72];transfer[..24].copy_from_slice(&command(0x206,253)[..24]);word(&mut transfer,16,CTX);
    for (at,v) in [(36,SIDE),(40,SIDE),(44,1),(56,DST),(64,SIDE*4),(68,SIDE*SIDE*4)]{word(&mut transfer,at,v);}
    q.submit(&transfer,24,0x1100,253)?;
    fence(Ordering::SeqCst);
    for y in 0..16{for x in 0..16{
        let expected=if (4..12).contains(&x)&&(4..12).contains(&y){[128,0,255,255]}else{[0,0,0,255]};
        for (i,v) in expected.into_iter().enumerate(){if read::<u8>(dst_addr+4*(y*16+x)+i)!=v{return Err(b"virtio programmable draw pixel mismatch");}}
    }}
    for j in BYTES..4096{if read::<u8>(dst_addr+j)!=0xa5{return Err(b"virtio programmable draw guard overwritten");}}
    #[cfg(feature="virtio-dxil-draw-self-test")]
    {
        use crate::{shader_container::Container,shader_signature::StageSignatures,shader_metadata,shader_module_values};
        let vs=Container::parse(include_bytes!(env!("SYSVOID_VIRTIO_DXIL_VS"))).map_err(|_|&b"virtio DXIL vertex container refused"[..])?;
        let ps=Container::parse(include_bytes!(env!("SYSVOID_VIRTIO_DXIL_PS"))).map_err(|_|&b"virtio DXIL pixel container refused"[..])?;
        let v=StageSignatures::inspect(&vs).map_err(|_|&b"virtio DXIL vertex signature refused"[..])?;
        let p=StageSignatures::inspect(&ps).map_err(|_|&b"virtio DXIL pixel signature refused"[..])?;
        StageSignatures::link_simple(&v,&p).map_err(|_|&b"virtio DXIL linkage refused"[..])?;
        let upload=|q:&mut Queue,c:&Container<'_>,sig:&StageSignatures<'_>,handle:u32,stage:u32,id:u64|->Result<()>{
            let [input]=sig.input.elements()else{return Err(b"virtio DXIL input count refused");};
            if input.register!=0||(stage==1&&input.system!=1){return Err(b"virtio DXIL input semantic refused");}
            let program=c.program().map_err(|_|&b"virtio DXIL program refused"[..])?;
            crate::serial::write(b"sysVoid: inspect virtio DXIL metadata\r\n");
            let meta=shader_metadata::inspect(program.payload,program.stage).map_err(|_|&b"virtio DXIL metadata refused"[..])?;
            crate::serial::write(b"sysVoid: compile virtio DXIL instructions\r\n");
            let ir=shader_module_values::compile_stage_io(program.payload,&meta,program.major,program.minor,sig).map_err(|_|&b"virtio DXIL operations refused"[..])?;
            let mut text=[0u8;4096];
            if !crate::kernel_stack::verify(){return Err(b"virtio DXIL stack guard failed");}
            let len=ir.emit_tgsi(program.stage,&mut text).map_err(|_|&b"virtio DXIL TGSI lowering refused"[..])?;
            crate::serial::write(b"sysVoid: upload lowered virtio shader\r\n");
            // Continuations have aligned offsets; only the final chunk can
            // have padding. Header length includes the terminal NUL.
            for (part,chunk) in text[..len].chunks(160).enumerate(){
                let n=(chunk.len()+3)/4;let mut words=[0u32;48];
                let off=if part==0{len as u32}else{0x80000000|((part*160)as u32)};
                words[..6].copy_from_slice(&[(((5+n)as u32)<<16)|(4<<8)|1,handle,stage,off,2048,0]);
                for (i,&byte) in chunk.iter().enumerate(){words[6+i/4]|=u32::from(byte)<<(8*(i%4));}
                packet(q,id+part as u64,&words[..6+n])?;
            }
            Ok(())
        };
        crate::serial::write(b"sysVoid: translating original DXC shader pair for virtio GPU\r\n");
        upload(q,&vs,&v,12,0,300)?;upload(q,&ps,&p,13,1,340)?;
        if !crate::kernel_stack::verify(){return Err(b"virtio DXIL final stack guard failed");}
        crate::serial::write(b"sysVoid: submit translated DXIL draw\r\n");
        packet(q,380,&[(2<<16)|31,12,0,(2<<16)|31,13,1])?;
        packet(q,381,&[(8<<16)|7,4,0,0,0,1.0f32.to_bits(),0,0,0])?;
        packet(q,382,&[(12<<16)|8,0,6,4,0,1,0,0,0,0,0,5,0])?;
        for j in 0..4096{write(dst_addr+j,0xa5u8);}
        fence(Ordering::SeqCst);
        transfer[8..16].copy_from_slice(&383u64.to_le_bytes());
        q.submit(&transfer,24,0x1100,383)?;
        fence(Ordering::SeqCst);
        for y in 0..16{for x in 0..16{
            let expected=if (4..12).contains(&x)&&(4..12).contains(&y){[(((2*x+1)*255+16)/32)as u8,255,128,255]}else{[0,0,0,255]};
            for (i,v) in expected.into_iter().enumerate(){if read::<u8>(dst_addr+4*(y*16+x)+i)!=v{return Err(b"virtio translated DXIL pixel mismatch");}}
        }}
        for j in BYTES..4096{if read::<u8>(dst_addr+j)!=0xa5{return Err(b"virtio translated DXIL DMA guard overwritten");}}
        crate::serial::write(b"sysVoid: original DXC vertex fragment shader translation and virtual device pixel oracle verified\r\n");
    }
    // Context teardown owns all shader and state objects; unbind the vertex
    // resource before removing it. Existing outer reset handles failures.
    packet(q,400,&[(3<<16)|6,0,0,0,(2<<16)|31,0,0,(2<<16)|31,0,1])?;
    let mut b=command(0x203,401);word(&mut b,16,CTX);word(&mut b,24,VB);q.submit(&b[..32],24,0x1100,401)?;
    let mut b=command(0x102,402);word(&mut b,24,VB);q.submit(&b[..32],24,0x1100,402)?;
    crate::serial::write(b"sysVoid: virtio programmable vertex fragment draw and guarded readback verified\r\n");
    packet(q,403,&[(2<<16)|5,0,0,(1<<16)|(8<<8)|3,DST_SURF])?;
    let mut b=command(0x203,404);word(&mut b,16,CTX);word(&mut b,24,DST);q.submit(&b[..32],24,0x1100,404)?;
    let mut b=command(0x107,405);word(&mut b,24,DST);q.submit(&b[..32],24,0x1100,405)?;
    let mut b=command(0x102,406);word(&mut b,24,DST);q.submit(&b[..32],24,0x1100,406)?;
    crate::serial::write(b"sysVoid: virtio 3D independent region copy source destination and guards verified\r\n");
    packet(q,407,&[(1<<16)|(8<<8)|3,SURF])?;
    let mut b=command(0x203,408);word(&mut b,16,CTX);word(&mut b,24,RES);q.submit(&b[..32],24,0x1100,408)?;
    let mut b=command(0x107,409);word(&mut b,24,RES);q.submit(&b[..32],24,0x1100,409)?;
    let mut b=command(0x102,410);word(&mut b,24,RES);q.submit(&b[..32],24,0x1100,410)?;
    let mut b=command(0x201,411);word(&mut b,16,CTX);q.submit(&b[..24],24,0x1100,411)?;
    crate::serial::write(b"sysVoid: virtio 3D renderer clear and independent guarded readback verified\r\n");
    Ok(())
}
#[cfg(feature="virtio-3d-capset-self-test")]
fn probe_3d(q:&mut Queue,t:Transport,frames:&mut FrameAllocator)->Result<()>{
    use crate::virtio_gpu_pci::Capset;
    let device=t.device.ok_or(&b"virtio GPU device config missing"[..])?;
    let mut count=None;
    // PCI configuration generation brackets each read.
    for _ in 0..16{
        let before=read::<u8>(t.common.base+21);
        fence(Ordering::SeqCst);
        let n=read::<u32>(device.base+12);
        fence(Ordering::SeqCst);
        if before==read::<u8>(t.common.base+21){count=Some(n);break;}
    }
    let count=count.filter(|n|(1..=8).contains(n)).ok_or(&b"virtio GPU capset count refused"[..])?;
    let mut seen=0u32;let mut virgl=false;
    for i in 0..count{
        let id=100+u64::from(i);
        let mut b=command(0x108,id);word(&mut b,24,i);
        crate::serial::write(b"sysVoid: querying virtio 3D capset\r\n");
        let raw=q.submit(&b[..32],40,0x1102,id)?;
        let cap=Capset::parse(&raw[24..40]).ok_or(&b"virtio GPU capset response refused"[..])?;
        let bit=1u32<<cap.id;if seen&bit!=0{return Err(b"virtio GPU duplicate capset");}seen|=bit;
        virgl|=cap.virgl();
    }
    if !virgl{return Err(b"virtio GPU VIRGL capset absent");}
    // Discovery only: no context creation, shader submission, or GPU
    // execution claim. The outer owner still resets and clears bus master.
    crate::serial::write(b"sysVoid: virtio GPU VIRGL capset metadata verified\r\n");
    #[cfg(feature="virtio-3d-render-self-test")]
    render_3d(q,frames)?;
    #[cfg(not(feature="virtio-3d-render-self-test"))]
    let _=frames;
    Ok(())
}
#[cfg(feature = "virtio-scanout-self-test")]
fn wait_for_capture()->Result<()>{
    // Dedicated test-only second UART. The host acknowledges only after
    // independently verifying the selected virtio display's screenshot.
    const PORT:u16=0x2f8;
    fn output(port:u16,value:u8){
        unsafe{core::arch::asm!("out dx,al",in("dx")port,in("al")value,options(nomem,nostack,preserves_flags));}
    }
    fn input(port:u16)->u8{
        let value:u8;
        unsafe{core::arch::asm!("in al,dx",in("dx")port,out("al")value,options(nomem,nostack,preserves_flags));}
        value
    }
    output(PORT+1,0);output(PORT+3,0x80);output(PORT,1);output(PORT+1,0);
    output(PORT+3,3);output(PORT+2,0xc7);output(PORT+4,3);
    if input(PORT+5)==0xff{return Err(b"virtio screenshot acknowledgment UART absent");}
    let clock=crate::ui_clock::Clock::new()?;
    crate::serial::write(b"sysVoid: virtio GPU scanout ready for independent capture\r\n");
    loop{
        if clock.milliseconds()?>20000{return Err(b"virtio GPU screenshot acknowledgment timed out");}
        let status=input(PORT+5);
        if status==0xff||status&0x1e!=0{return Err(b"virtio screenshot UART error");}
        if status&1!=0{
            if input(PORT)==b'K'{return Ok(());}
            return Err(b"virtio screenshot acknowledgment invalid");
        }
        core::hint::spin_loop();
    }
}
fn run(frames:&mut FrameAllocator,t:Transport,
    #[cfg(feature="virtio-texture-self-test")] guest_frame:&[[u32;1024];3],
    #[cfg(feature="virtio-d3d12-present-self-test")] programmed_frame:&[u32;1024],
)->Result<()>{
    #[cfg(feature="virtio-3d-capset-self-test")]
    crate::serial::write(b"sysVoid: starting virtio 3D queue negotiation\r\n");
    let mut q=Queue::new(frames,t)?;
    #[cfg(feature="virtio-3d-capset-self-test")]
    {crate::serial::write(b"sysVoid: virtio 3D queue enabled\r\n");return probe_3d(&mut q,t,frames);}
    #[cfg(not(feature="virtio-texture-self-test"))]
    let pixels=if cfg!(feature="virtio-depth-self-test"){crate::software_gpu::qualification_depth()}else{crate::software_gpu::qualification()}
        .map_err(|_| &b"GPU software reference refused"[..])?;
    #[cfg(feature="virtio-texture-self-test")]
    let pixels={
        // Compare against a separate native reference but transfer the guest's
        // published copy, not the newly generated reference.
        let expected=if cfg!(feature="virtio-d3d12-present-self-test"){
            Ok(core::array::from_fn(|i|{let x=i%32;let y=i/32;if x>=4&&y>=4&&x+y<=27{0x123456}else{0}}))
        }else if cfg!(feature="virtio-clipping-self-test"){crate::software_gpu::qualification_clipping()}else if cfg!(feature="virtio-perspective-self-test"){crate::software_gpu::qualification_perspective()}else{crate::software_gpu::qualification_pipeline()}.map_err(|_| &b"GPU texture reference refused"[..])?;
        if guest_frame[0]!=expected{return Err(b"GPU published PE frame differs from native reference");}
        if cfg!(feature="virtio-d3d12-present-self-test"){
            crate::serial::write(b"sysVoid: transferring captured D3D12 draw frame to virtual GPU\r\n");
        }else{
            crate::serial::write(b"sysVoid: transferring captured PE texture frame to virtual GPU\r\n");
        }
        guest_frame[0]
    };
    // The transport probe uses one 32x32 page. The scanout probe uses
    // four independently allocated pages, each containing 16 rows.
    const SIDE:usize=if cfg!(feature="virtio-scanout-self-test"){64}else{32};
    const PAGES:usize=SIDE*SIDE*4/4096;
    let mut backing:[Option<Frame>;4]=core::array::from_fn(|_|None);
    for (n,slot) in backing[..PAGES].iter_mut().enumerate(){
        let mut p=page(frames)?;
        let mut raw=[0;4096];
        for i in 0..1024{
            let index=n*1024+i;
            let x=index%SIDE;let y=index/SIDE;
            let c=pixels[(y*32/SIDE)*32+x*32/SIDE];
            // B8G8R8X8_UNORM: convert the reference engine COLORREF.
            raw[i*4..i*4+4].copy_from_slice(&[(c>>16)as u8,(c>>8)as u8,c as u8,255]);
        }
        p.copy_bytes(&raw);*slot=Some(p);
    }
    let info=q.submit(&command(0x100,1)[..24],408,0x1101,1)?;
    for i in 0..16{
        let at=24+24*i;let enabled=u32::from_le_bytes(info[at+16..at+20].try_into().unwrap());
        if enabled>1{return Err(b"virtio display response flags invalid");}
    }
    let mut b=command(0x101,2);word(&mut b,24,1);word(&mut b,28,2);word(&mut b,32,SIDE as u32);word(&mut b,36,SIDE as u32);
    q.submit(&b[..40],24,0x1100,2)?;
    let mut attach=[0;96];attach[..24].copy_from_slice(&command(0x106,3)[..24]);
    word(&mut attach,24,1);word(&mut attach,28,PAGES as u32);
    for (i,p) in backing[..PAGES].iter().enumerate(){
        let at=32+16*i;
        attach[at..at+8].copy_from_slice(&p.as_ref().unwrap().address().to_le_bytes());
        word(&mut attach,at+8,4096);
    }
    q.submit(&attach[..32+16*PAGES],24,0x1100,3)?;
    let mut b=command(0x105,4);word(&mut b,32,SIDE as u32);word(&mut b,36,SIDE as u32);word(&mut b,48,1);
    q.submit(&b,24,0x1100,4)?;
    #[cfg(feature = "virtio-scanout-self-test")]
    {
        let mut b=command(0x103,5);
        word(&mut b,32,SIDE as u32);word(&mut b,36,SIDE as u32);
        // scanout_id 0, resource_id 1.
        word(&mut b,44,1);
        q.submit(&b[..48],24,0x1100,5)?;
        let mut b=command(0x104,6);
        word(&mut b,32,SIDE as u32);word(&mut b,36,SIDE as u32);word(&mut b,40,1);
        q.submit(&b[..48],24,0x1100,6)?;
        wait_for_capture()?;
        #[cfg(feature="virtio-d3d12-frames-self-test")]
        {
            let second=&guest_frame[1];
            for y in 0..32{for x in 0..32{
                let expected=if x>=8&&y>=8&&x+y<=31{0x65ab21}else{0};
                if second[y*32+x]!=expected{return Err(b"second D3D12 frame reference mismatch");}
            }}
            // Transfer completed and screenshot acknowledged; update the same
            // owned DMA backing only now. Keep the scanout attached.
            for (n,p) in backing[..PAGES].iter_mut().enumerate(){
                let mut raw=[0;4096];
                for i in 0..1024{
                    let index=n*1024+i;let x=index%SIDE;let y=index/SIDE;
                    let c=second[(y*32/SIDE)*32+x*32/SIDE];
                    raw[i*4..i*4+4].copy_from_slice(&[(c>>16)as u8,(c>>8)as u8,c as u8,255]);
                }
                p.as_mut().unwrap().copy_bytes(&raw);
            }
            let mut b=command(0x105,7);word(&mut b,32,SIDE as u32);word(&mut b,36,SIDE as u32);word(&mut b,48,1);
            q.submit(&b,24,0x1100,7)?;
            let mut b=command(0x104,8);word(&mut b,32,SIDE as u32);word(&mut b,36,SIDE as u32);word(&mut b,40,1);
            q.submit(&b[..48],24,0x1100,8)?;
            crate::serial::write(b"sysVoid: second captured D3D12 frame transferred without scanout reset\r\n");
            wait_for_capture()?;
        }
        #[cfg(feature="virtio-d3d12-present-self-test")]
        {
            // Compare the captured output, including alpha, before transferring
            // it to the already-attached, independently verified scanout.
            for y in 0..32{for x in 0..32{
                let expected=if x>=4&&y>=4&&x+y<=27{
                    let r=((x+8)*255+16)/32;let g=((y+4)*255+16)/32;
                    r.min(255)as u32|((g.min(255)as u32)<<8)|(128<<16)|(64<<24)
                }else{0x40201008};
                if programmed_frame[y*32+x]!=expected{return Err(b"programmed frame differs from reference");}
            }}
            for (n,p) in backing[..PAGES].iter_mut().enumerate(){
                let mut raw=[0;4096];
                for i in 0..1024{
                    let index=n*1024+i;let x=index%SIDE;let y=index/SIDE;
                    let c=programmed_frame[(y*32/SIDE)*32+x*32/SIDE];
                    raw[i*4..i*4+4].copy_from_slice(&[(c>>16)as u8,(c>>8)as u8,c as u8,255]);
                }
                p.as_mut().unwrap().copy_bytes(&raw);
            }
            let mut b=command(0x105,9);word(&mut b,32,SIDE as u32);word(&mut b,36,SIDE as u32);word(&mut b,48,1);
            q.submit(&b,24,0x1100,9)?;
            let mut b=command(0x104,10);word(&mut b,32,SIDE as u32);word(&mut b,36,SIDE as u32);word(&mut b,40,1);
            q.submit(&b[..48],24,0x1100,10)?;
            crate::serial::write(b"sysVoid: captured programmable shader frame transferred without scanout reset\r\n");
            wait_for_capture()?;
        }
        #[cfg(feature="virtio-d3d12-present-self-test")]
        {
            // The final image comes from the completed user-mode PE draw,
            // not the supervisor-generated qualification image above.
            let frame=&guest_frame[2];
            for y in 0..32{for x in 0..32{
                let expected=if x>=4&&y>=4&&x+y<=27{
                    let r=((x+8)*255+16)/32;let g=((y+4)*255+16)/32;
                    r as u32|((g as u32)<<8)|(128<<16)|(64<<24)
                }else{0};
                if frame[y*32+x]!=expected{return Err(b"PE programmed scanout source mismatch");}
            }}
            for (n,p) in backing[..PAGES].iter_mut().enumerate(){
                let mut raw=[0;4096];
                for i in 0..1024{
                    let index=n*1024+i;let x=index%SIDE;let y=index/SIDE;
                    let c=frame[(y*32/SIDE)*32+x*32/SIDE];
                    raw[i*4..i*4+4].copy_from_slice(&[(c>>16)as u8,(c>>8)as u8,c as u8,255]);
                }
                p.as_mut().unwrap().copy_bytes(&raw);
            }
            let mut b=command(0x105,11);word(&mut b,32,SIDE as u32);word(&mut b,36,SIDE as u32);word(&mut b,48,1);
            q.submit(&b,24,0x1100,11)?;
            let mut b=command(0x104,12);word(&mut b,32,SIDE as u32);word(&mut b,36,SIDE as u32);word(&mut b,40,1);
            q.submit(&b[..48],24,0x1100,12)?;
            crate::serial::write(b"sysVoid: captured PE programmed shader frame transferred without scanout reset\r\n");
            wait_for_capture()?;
        }
        // Disable the scanout before backing detachment.
        q.submit(&command(0x103,13)[..48],24,0x1100,13)?;
        crate::serial::write(b"sysVoid: virtio GPU scanout capture acknowledged and output disabled\r\n");
    }
    let mut b=command(0x107,14);word(&mut b,24,1);q.submit(&b[..32],24,0x1100,14)?;
    let mut b=command(0x102,15);word(&mut b,24,1);q.submit(&b[..32],24,0x1100,15)?;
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
pub fn qualify(frames:&mut FrameAllocator,endpoint:Endpoint,
    #[cfg(feature="virtio-texture-self-test")] guest_frame:&[[u32;1024];3],
    #[cfg(feature="virtio-d3d12-present-self-test")] programmed_frame:&[u32;1024],
)->Result<()>{
    let t=endpoint.transport;let address=endpoint.config_address;
    if !bus_master(address,false)||!reset(t.common.base){return Err(b"virtio GPU initial isolation/reset refused");}
    if !bus_master(address,true){return Err(b"virtio GPU bus mastering refused");}
    let checkpoint=frames.checkpoint();
    let result=run(frames,t,
        #[cfg(feature="virtio-texture-self-test")]
        guest_frame,
        #[cfg(feature="virtio-d3d12-present-self-test")]
        programmed_frame,
    );
    // Attempt both independently; never recycle DMA pages unless the device
    // confirmed reset and PCI bus-master enable was cleared and read back.
    let quiesced=reset(t.common.base);
    let disabled=bus_master(address,false);
    if !quiesced||!disabled{return Err(b"virtio GPU quiescence failed; DMA pages retained");}
    unsafe{frames.rewind(checkpoint);}
    result
}
