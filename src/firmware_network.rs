//! Explicitly enabled firmware-only DHCPv4 probe. UEFI 2.11 section 24.3.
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
    // Only stop a protocol we started ourselves. EFI_ALREADY_STARTED is not success.
    if unsafe { ((*p).start)(p,0) } != 0 {
        serial::write(b"SVDBG1 net=firmware-pxe-start-failed\r\n"); return;
    }
    let result=unsafe { ((*p).dhcp)(p,1) };
    let stopped=unsafe { ((*p).stop)(p) };
    if stopped != 0 {
        serial::write(b"SVDBG1 net=firmware-pxe-stop-failed\r\n");
        // Refuse to hand off ownership while firmware cleanup is uncertain.
        crate::halt();
    }
    if result == 0 {
        serial::write(b"SVDBG1 net=firmware-dhcp4-ok\r\n");
    } else {
        serial::write(b"SVDBG1 net=firmware-dhcp4-failed\r\n");
    }
}
