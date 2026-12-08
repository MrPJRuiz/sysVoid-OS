//! Explicitly enabled firmware-only IPv6-first DHCP probe. UEFI 2.11 section 24.3.
//! No pointer or lease survives ExitBootServices. No remote code or boot image is fetched.
use core::ffi::c_void;
use core::ptr::null_mut;
use crate::{serial, uefi::{self, BootServices, Guid, Status}};
#[path="net_pxe_path.rs"] mod paths;
use paths::{Family,MAX_PATH};
const DEVICE_PATH: Guid = Guid(0x09576e91,0x6d3f,0x11d2,[0x8e,0x39,0,0xa0,0xc9,0x69,0x72,0x3b]);
const PXE: Guid = Guid(0x03c4e603,0xac28,0x11d3,[0x9a,0x2d,0,0x90,0x27,0x3f,0xc1,0x4d]);
#[repr(C)]
struct Pxe {
    revision: u64,
    start: extern "efiapi" fn(*mut Self,u8)->Status,
    stop: extern "efiapi" fn(*mut Self)->Status,
    dhcp: extern "efiapi" fn(*mut Self,u8)->Status,
}
const _: () = { assert!(core::mem::offset_of!(Pxe,dhcp)==24); };

pub unsafe fn probe(services: *const BootServices) {
    let mut count=0usize;
    let mut handles: *mut *mut c_void = null_mut();
    let status=unsafe { ((*services).locate_handle_buffer)(2,&PXE,null_mut(),&mut count,&mut handles) };
    if status != 0 || handles.is_null() {
        serial::write(b"SVDBG1 net=firmware-pxe-unavailable\r\n"); return;
    }
    // Separate IPv4/IPv6 PXE child handles can belong to the same NIC.
    // Pair only byte-identical parent device paths; refuse multiple NICs.
    let mut v4: *mut Pxe = null_mut();
    let mut v6: *mut Pxe = null_mut();
    let mut parent=[0u8;MAX_PATH];
    let mut parent_len=0usize;
    let mut valid=count>0&&count<=16;
    if valid {
        for i in 0..count {
            let handle=unsafe { handles.add(i).read() };
            let mut bytes=[0u8;MAX_PATH];
            let Some(len)=(unsafe { copy_path(services,handle,&mut bytes) }) else {valid=false;break};
            let Some(path)=paths::parse(&bytes[..len]) else{valid=false;break};
            if parent_len==0 {
                parent_len=path.parent.len();
                parent[..parent_len].copy_from_slice(path.parent);
            } else if parent[..parent_len]!=*path.parent {valid=false;break}
            let Some(interface)=(unsafe { uefi::protocol_on_handle(services,handle,&PXE) }) else{valid=false;break};
            let p=interface.cast::<Pxe>();
            if unsafe { (*p).revision }<0x10000 {valid=false;break}
            let slot=match path.family { Family::V4=>&mut v4,Family::V6=>&mut v6 };
            if !slot.is_null(){valid=false;break}
            *slot=p;
        }
    }
    unsafe { ((*services).free_pool)(handles.cast()) };
    if !valid {
        serial::write(b"SVDBG1 net=firmware-pxe-ambiguous\r\n");return
    }
    serial::write(b"SVDBG1 net=firmware-pxe-starting\r\n");
    let fallback=if v6.is_null(){
        serial::write(b"SVDBG1 net=firmware-ipv6-unsupported\r\n");true
    }else{(unsafe{attempt(v6,true)})==Outcome::Fallback};
    if fallback&&!v4.is_null(){unsafe{attempt(v4,false)};}
}

// Firmware owns this trusted protocol allocation. Copy one bounded node at a
// time; its end marker defines the length. Never retain firmware pointers.
unsafe fn copy_path(services:*const BootServices,handle:*mut c_void,out:&mut [u8;MAX_PATH])->Option<usize>{
    let ptr=unsafe{uefi::protocol_on_handle(services,handle,&DEVICE_PATH)}?.cast::<u8>();
    let mut at=0usize;
    loop{
        if at+4>out.len(){return None}
        let mut header=[0u8;4];
        unsafe{core::ptr::copy_nonoverlapping(ptr.add(at),header.as_mut_ptr(),4)};
        let n=usize::from(u16::from_le_bytes([header[2],header[3]]));
        if n<4||at+n>out.len(){return None}
        unsafe{core::ptr::copy_nonoverlapping(ptr.add(at),out[at..at+n].as_mut_ptr(),n)};
        at+=n;
        if header[0]==0x7f{return (header==[0x7f,0xff,4,0]).then_some(at)}
    }
}

#[derive(PartialEq,Eq)]
enum Outcome { Done, Fallback }
unsafe fn attempt(p: *mut Pxe, ipv6: bool) -> Outcome {
    const UNSUPPORTED: Status = (1 << (usize::BITS - 1)) | 3;
    let started = unsafe { ((*p).start)(p, u8::from(ipv6)) };
    if started != 0 {
        serial::write(b"sysVoid: firmware PXE start status=");
        serial::write_hex(started as u64);serial::write(b"\r\n");
        if ipv6 && started == UNSUPPORTED {
            serial::write(b"SVDBG1 net=firmware-ipv6-unsupported\r\n");
            return Outcome::Fallback;
        }
        serial::write(b"SVDBG1 net=firmware-pxe-start-failed\r\n");
        return Outcome::Done;
    }
    // PXE DHCP is not general DHCP. Log exact status without exposing addresses.
    let result = unsafe { ((*p).dhcp)(p,1) };
    serial::write(b"\r\nsysVoid: firmware PXE DHCP status=");
    serial::write_hex(result as u64);
    serial::write(b"\r\n");
    let stopped = unsafe { ((*p).stop)(p) };
    if stopped != 0 {
        serial::write(b"SVDBG1 net=firmware-pxe-stop-failed\r\n");
        crate::halt();
    }
    match (ipv6, result == 0) {
        (true,true) => serial::write(b"SVDBG1 net=firmware-dhcp6-ok\r\n"),
        (true,false) => {
            serial::write(b"SVDBG1 net=firmware-dhcp6-failed\r\n");
            return Outcome::Fallback;
        }
        (false,true) => serial::write(b"SVDBG1 net=firmware-dhcp4-ok\r\n"),
        (false,false) => serial::write(b"SVDBG1 net=firmware-dhcp4-failed\r\n"),
    }
    Outcome::Done
}
