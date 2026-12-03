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
    #[cfg(feature = "nvme-self-test")]
    write_config: extern "efiapi" fn(*mut Self, u32, u32, usize, *const c_void) -> Status,
}

#[derive(Default)]
pub struct Inventory {
    #[cfg(feature = "nvme-self-test")]
    pub qemu_nvme_bar: Option<usize>,
}

pub unsafe fn report(services: *const BootServices) -> Inventory {
    #[allow(unused_mut)]
    let mut inventory = Inventory::default();
    let mut count = 0;
    let mut handles = null_mut();
    // ByProtocol = 2.
    let status = unsafe {
        ((*services).locate_handle_buffer)(2, &PCI_IO, null_mut(), &mut count, &mut handles)
    };
    if status != 0 || handles.is_null() {
        serial::write(b"sysVoid: firmware PCI inventory unavailable\r\n");
        return inventory;
    }

    for index in 0..count {
        let handle = unsafe { handles.add(index).read() };
        if let Some(interface) = unsafe { uefi::protocol_on_handle(services, handle, &PCI_IO) } {
            unsafe { report_controller(interface.cast(), &mut inventory) };
        }
    }
    unsafe { ((*services).free_pool)(handles.cast()) };
    inventory
}

unsafe fn report_controller(pci: *mut PciIo, _inventory: &mut Inventory) {
    // Three 32-bit reads cover vendor/device IDs and the PCI class fields.
    let mut config = [0_u32; 3];
    let status =
        unsafe { ((*pci).read_config)(pci, 2, 0, config.len(), config.as_mut_ptr().cast()) };
    if status != 0 || config[0] as u16 == 0xffff {
        return;
    }
    let class = config[2] >> 16;
    #[cfg(feature = "nvme-self-test")]
    if class == 0x0108 && config[0] == 0x0010_1b36 && _inventory.qemu_nvme_bar.is_none() {
        _inventory.qemu_nvme_bar = unsafe { prepare_qemu_nvme(pci, config[1] as u16) };
    }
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

#[cfg(feature = "nvme-self-test")]
unsafe fn prepare_qemu_nvme(pci: *mut PciIo, command: u16) -> Option<usize> {
    let mut bars = [0_u32; 2];
    let status =
        unsafe { ((*pci).read_config)(pci, 2, 0x10, bars.len(), bars.as_mut_ptr().cast()) };
    if status != 0 || bars[0] & 0b111 != 0b100 {
        return None;
    }
    let base = (u64::from(bars[1]) << 32 | u64::from(bars[0] & !0xf)) as usize;
    if base == 0 {
        return None;
    }
    let enabled = command | 0x0006; // Memory space decoding and bus mastering.
    if enabled != command {
        let status =
            unsafe { ((*pci).write_config)(pci, 1, 4, 1, (&enabled as *const u16).cast()) };
        if status != 0 {
            return None;
        }
    }
    Some(base)
}
