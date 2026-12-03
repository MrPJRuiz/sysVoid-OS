use core::ffi::c_void;
use core::ptr::null_mut;

use crate::{
    serial,
    uefi::{self, BootServices, Guid, Status},
};

const PCI_IO: Guid = Guid(
    0x4cf5b200,
    0x68b8,
    0x4ca5,
    [0x9e, 0xec, 0xb2, 0x3e, 0x3f, 0x50, 0x02, 0x9a],
);

#[repr(C)]
struct PciIo {
    before_pci_access: [usize; 6],
    read_config: extern "efiapi" fn(*mut Self, u32, u32, usize, *mut c_void) -> Status,
}

pub unsafe fn report(services: *const BootServices) {
    let mut count = 0;
    let mut handles = null_mut();
    // ByProtocol = 2.
    let status = unsafe {
        ((*services).locate_handle_buffer)(2, &PCI_IO, null_mut(), &mut count, &mut handles)
    };
    if status != 0 || handles.is_null() {
        serial::write(b"sysVoid: firmware PCI inventory unavailable\r\n");
        return;
    }

    for index in 0..count {
        let handle = unsafe { handles.add(index).read() };
        if let Some(interface) = unsafe { uefi::protocol_on_handle(services, handle, &PCI_IO) } {
            unsafe { report_controller(interface.cast()) };
        }
    }
    unsafe { ((*services).free_pool)(handles.cast()) };
}

unsafe fn report_controller(pci: *mut PciIo) {
    // Three 32-bit reads cover vendor/device IDs and the PCI class fields.
    let mut config = [0_u32; 3];
    let status =
        unsafe { ((*pci).read_config)(pci, 2, 0, config.len(), config.as_mut_ptr().cast()) };
    if status != 0 || config[0] as u16 == 0xffff {
        return;
    }
    let class = config[2] >> 16;
    let message: &[u8] = match class {
        0x0300..=0x03ff => b"sysVoid: PCI display vendor=",
        0x0100..=0x01ff => b"sysVoid: PCI storage vendor=",
        0x0c03 => b"sysVoid: PCI USB vendor=",
        _ => return,
    };
    serial::write(message);
    serial::write_hex(u64::from(config[0] as u16));
    serial::write(b" device=");
    serial::write_hex(u64::from(config[0] >> 16));
    serial::write(b" class=");
    serial::write_hex(u64::from(class));
    serial::write(b"\r\n");
}
