//! Read-only installed-root probe. Match an NVMe ESP and root partition
//! by their exact firmware parent path before reading any blocks.
//! No firmware pointer survives ExitBootServices; no disk writes.
use core::ffi::c_void;
use core::ptr::null_mut;
use crate::{uefi::{self,BootServices,Guid,Status},serial,gpt,ext4};
const DP:Guid=Guid(0x09576e91,0x6d3f,0x11d2,[0x8e,0x39,0,0xa0,0xc9,0x69,0x72,0x3b]);
const BLOCK:Guid=Guid(0x964e5b21,0x6459,0x11d2,[0x8e,0x39,0,0xa0,0xc9,0x69,0x72,0x3b]);
const CAP:usize=512;
#[derive(Clone,Copy)]
struct Part<'a>{parent:&'a[u8],number:u32,first:u64,count:u64,guid:[u8;16]}
fn partition(b:&[u8])->Option<Part<'_>>{
    let mut at=0;let mut nvme=false;
    while at+4<=b.len(){
        let n=u16::from_le_bytes([b[at+2],b[at+3]])as usize;
        if n<4||at+n>b.len(){return None}
        let node=&b[at..at+n];
        if node[..2]==[3,0x17]&&n==16{nvme=true}
        if node[..2]==[4,1]{
            if !nvme||n!=42||b.get(at+n..)!=Some(&[0x7f,0xff,4,0][..])||node[40..42]!=[2,2]{return None}
            let p=Part{parent:&b[..at],number:u32::from_le_bytes(node[4..8].try_into().ok()?),
                first:u64::from_le_bytes(node[8..16].try_into().ok()?),count:u64::from_le_bytes(node[16..24].try_into().ok()?),guid:node[24..40].try_into().ok()?};
            if p.guid==[0;16]||p.first<34||p.count==0||p.first.checked_add(p.count).is_none(){return None}
            return Some(p)
        }
        if node[0]==0x7f{return None}
        at+=n;
    }
    None
}
fn matches(esp:Part<'_>,root:Part<'_>)->bool{
    esp.number==1&&esp.first==2048&&esp.count==131072&&root.number==2&&
        esp.parent==root.parent&&esp.guid!=root.guid&&root.first==esp.first+esp.count&&root.count>=65536
}
unsafe fn path(s:*const BootServices,h:*mut c_void,out:&mut[u8;CAP])->Option<usize>{
    let p=unsafe{uefi::protocol_on_handle(s,h,&DP)}?.cast::<u8>();
    let mut at=0;
    loop{
        if at+4>CAP{return None}
        let mut head=[0;4];unsafe{core::ptr::copy_nonoverlapping(p.add(at),head.as_mut_ptr(),4)}
        let n=u16::from_le_bytes([head[2],head[3]])as usize;
        if n<4||at+n>CAP{return None}
        unsafe{core::ptr::copy_nonoverlapping(p.add(at),out[at..at+n].as_mut_ptr(),n)}
        at+=n;
        if head[0]==0x7f{return (head==[0x7f,0xff,4,0]).then_some(at)}
    }
}
#[repr(C)]
struct Media{id:u32,removable:u8,present:u8,logical:u8,read_only:u8,cache:u8,block_size:u32,alignment:u32,last:u64}
#[repr(C)]
struct BlockIo{revision:u64,media:*const Media,reset:usize,read:extern "efiapi" fn(*mut Self,u32,u64,usize,*mut u8)->Status}
const _:()={assert!(core::mem::offset_of!(Media,block_size)==12);assert!(core::mem::offset_of!(Media,last)==24);assert!(core::mem::offset_of!(BlockIo,read)==24);};
#[repr(align(4096))]
struct Aligned([u8;512]);
unsafe fn check(io:*mut BlockIo,count:u64)->Option<()>{
    let media=unsafe{(*io).media.as_ref()}?;
    if media.present!=1||media.logical!=1||media.removable!=0||media.block_size!=512||
       media.last.checked_add(1)!=Some(count)||media.alignment>4096||
       (media.alignment>1&&!media.alignment.is_power_of_two()){return None}
    let id=media.id;
    let mut buffer=Aligned([0;512]);let mut reads=0;
    let mut output=[0u8;64];
    let len=ext4::read_root_file(gpt::Partition{first:0,last:count-1},b"system/config/install.txt",&mut output,|lba,b|{
        reads+=1;
        if reads>512||lba>=count{return Err(&b"installed root read limit"[..])}
        if unsafe{((*io).read)(io,id,lba,512,buffer.0.as_mut_ptr())}!=0{return Err(&b"installed root firmware read failure"[..])}
        b.copy_from_slice(&buffer.0);Ok(())
    }).ok()?;
    (output[..len]==*b"sysVoid installation preview\n").then_some(())
}
pub unsafe fn probe(image:*mut c_void,s:*const BootServices){
    let Some(device)=(unsafe{crate::boot_file::boot_device(image,s)})else{return};
    let mut boot=[0;CAP];let Some(n)=(unsafe{path(s,device,&mut boot)})else{return};
    let Some(esp)=partition(&boot[..n])else{return};
    if esp.number!=1||esp.first!=2048||esp.count!=131072{return}
    let mut count=0;let mut handles:*mut *mut c_void=null_mut();
    if unsafe{((*s).locate_handle_buffer)(2,&BLOCK,null_mut(),&mut count,&mut handles)}!=0||handles.is_null(){return}
    let mut found=None;let mut ambiguous=false;
    if count<=256{
        for i in 0..count{
            let h=unsafe{handles.add(i).read()};
            let mut bytes=[0;CAP];let Some(n)=(unsafe{path(s,h,&mut bytes)})else{continue};
            let Some(p)=partition(&bytes[..n])else{continue};
            if !matches(esp,p){continue}
            if found.is_some(){ambiguous=true;break}
            found=Some((h,p.count));
        }
    }
    unsafe{((*s).free_pool)(handles.cast())};
    if ambiguous{return}
    if let Some((h,n))=found{
        if let Some(io)=unsafe{uefi::protocol_on_handle(s,h,&BLOCK)}{
            if unsafe{check(io.cast(),n)}.is_some(){
                serial::write(b"SVDBG1 storage=installed-root-verified\r\n");return
            }
        }
    }
    serial::write(b"SVDBG1 storage=installed-root-unverified\r\n");
}
