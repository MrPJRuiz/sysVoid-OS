//! Explicitly enabled firmware-only IPv6-first DHCP probe. UEFI 2.11 section 24.3.
//! No pointer or lease survives ExitBootServices. No remote code or boot image is fetched.
use core::ffi::c_void;
use core::ptr::null_mut;
use crate::{serial, uefi::{self, BootServices, Guid, Status}};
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
    // Select exactly one interface. Do not start an arbitrary interface on multi-NIC hosts.
    if count != 1 {
        unsafe { ((*services).free_pool)(handles.cast()) };
        serial::write(b"SVDBG1 net=firmware-pxe-ambiguous\r\n"); return;
    }
    let handle=unsafe { handles.read() };
    unsafe { ((*services).free_pool)(handles.cast()) };
    let Some(interface)= (unsafe { uefi::protocol_on_handle(services,handle,&PXE) }) else {
        serial::write(b"SVDBG1 net=firmware-pxe-unavailable\r\n"); return;
    };
    let p=interface.cast::<Pxe>();
    if unsafe { (*p).revision } < 0x10000 {
        serial::write(b"SVDBG1 net=firmware-pxe-unavailable\r\n"); return;
    }
    serial::write(b"SVDBG1 net=firmware-pxe-starting\r\n");
    if unsafe { attempt(p, true) } == Outcome::Fallback {
        unsafe { attempt(p, false) };
    }
}

#[derive(PartialEq,Eq)]
enum Outcome { Done, Fallback }
unsafe fn attempt(p: *mut Pxe, ipv6: bool) -> Outcome {
    const UNSUPPORTED: Status = (1 << (usize::BITS - 1)) | 3;
    let started = unsafe { ((*p).start)(p, u8::from(ipv6)) };
    if started != 0 {
        if ipv6 && started == UNSUPPORTED {
            serial::write(b"SVDBG1 net=firmware-ipv6-unsupported\r\n");
            return Outcome::Fallback;
        }
        serial::write(b"SVDBG1 net=firmware-pxe-start-failed\r\n");
        return Outcome::Done;
    }
    let result = unsafe { ((*p).dhcp)(p,1) };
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
