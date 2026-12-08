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
    before_memory_access: [usize; 2],
    read_memory: extern "efiapi" fn(*mut Self,u32,u8,u64,usize,*mut c_void)->Status,
    before_pci_access: [usize; 3],
    read_config: extern "efiapi" fn(*mut Self, u32, u32, usize, *mut c_void) -> Status,
    write_config: extern "efiapi" fn(*mut Self, u32, u32, usize, *const c_void) -> Status,
    after_config: [usize; 6],
    get_location:
        extern "efiapi" fn(*mut Self, *mut usize, *mut usize, *mut usize, *mut usize) -> Status,
    attributes: usize,
    get_bar_attributes: extern "efiapi" fn(*mut Self,u8,*mut u64,*mut *mut c_void)->Status,
}

const _: () = {
    assert!(core::mem::offset_of!(PciIo, read_memory) == 16);
    assert!(core::mem::offset_of!(PciIo, read_config) == 48);
    assert!(core::mem::offset_of!(PciIo, get_location) == 112);
    assert!(core::mem::offset_of!(PciIo, get_bar_attributes) == 128);
};

#[derive(Default)]
pub struct Inventory {
    #[cfg(all(feature="qemu-net-self-test",not(feature="exception-self-test")))]
    pub qemu_net: Option<crate::qemu_net::Endpoint>,
    #[cfg(all(feature = "virtio-gpu-self-test",not(feature = "exception-self-test")))]
    pub virtio_gpu:Option<crate::virtio_gpu_pci::Endpoint>,
    #[cfg(all(feature = "win32-render-self-test",not(feature = "exception-self-test")))]
    pub graphics:crate::graphics_inventory::Catalog,
    #[cfg(feature = "nvme-self-test")]
    pub qemu_nvme_bar: Option<usize>,
    #[cfg(all(feature = "usb-input-self-test", not(feature = "exception-self-test")))]
    pub qemu_xhci_bar: Option<(usize, u32)>,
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
        #[cfg(all(feature = "win32-render-self-test",not(feature = "exception-self-test")))]
        inventory.graphics.mark_incomplete();
        serial::write(b"sysVoid: firmware PCI inventory unavailable\r\n");
        return inventory;
    }

    for index in 0..count {
        let handle = unsafe { handles.add(index).read() };
        if let Some(interface) = unsafe { uefi::protocol_on_handle(services, handle, &PCI_IO) } {
            unsafe { report_controller(services,interface.cast(), &mut inventory) };
        }
    }
    unsafe { ((*services).free_pool)(handles.cast()) };
    inventory
}

unsafe fn report_controller(services:*const BootServices,pci: *mut PciIo, _inventory: &mut Inventory) {
    // Three 32-bit reads cover vendor/device IDs and the PCI class fields.
    let mut config = [0_u32; 3];
    let status =
        unsafe { ((*pci).read_config)(pci, 2, 0, config.len(), config.as_mut_ptr().cast()) };
    if status != 0 || config[0] as u16 == 0xffff {
        return;
    }
    let class = config[2] >> 16;
    if let Some(candidate) = crate::network_inventory::identify(config[0], class as u16) {
        serial::write(candidate.marker());
        let (mut segment,mut bus,mut device,mut function)=(0,0,0,0);
        if unsafe { ((*pci).get_location)(pci,&mut segment,&mut bus,&mut device,&mut function) } == 0
            && segment<=65535 && bus<256 && device<32 && function<8 {
            serial::write(b"sysVoid: PCI network location segment/bus/device/function=");
            for part in [segment,bus,device,function] {
                serial::write_hex(part as u64);
                serial::write(b" ");
            }
            serial::write(b"\r\n");
        }
        // Read only; never size a BAR by writing all ones on a live device.
        let mut subsystem = 0u32;
        let mut bar = [0u32; 6];
        serial::write(b"sysVoid: PCI network revision=");
        serial::write_hex(u64::from(config[2] & 255));
        if unsafe { ((*pci).read_config)(pci, 2, 0x2c, 1, (&mut subsystem as *mut u32).cast()) } == 0 {
            serial::write(b" subsystem=");
            serial::write_hex(u64::from(subsystem));
        }
        serial::write(b"\r\n");
        if unsafe { ((*pci).read_config)(pci, 2, 0x10, bar.len(), bar.as_mut_ptr().cast()) } == 0 {
            serial::write(b"sysVoid: PCI network BAR registers (unvalidated)=");
            for value in bar {
                serial::write_hex(u64::from(value));
                serial::write(b" ");
            }
            serial::write(b"\r\n");
            if let Some(decoded)=crate::net_pci::bars(bar) {
                let first_mem=decoded.iter().position(|entry|matches!(entry,crate::net_pci::Bar::Memory{base,..} if *base!=0));
                for (index,entry) in decoded.into_iter().enumerate() {
                    if !matches!(entry,crate::net_pci::Bar::Memory{base,..} if base!=0){continue}
                    let mut resources=null_mut();
                    let status=unsafe{((*pci).get_bar_attributes)(pci,index as u8,null_mut(),&mut resources)};
                    if status!=0||resources.is_null(){continue}
                    // Trusted UEFI protocol returns a QWORD resource followed by End Tag.
                    // Reject unexpected headers before reading the full descriptor.
                    let ptr=resources.cast::<u8>();
                    let header=unsafe{core::slice::from_raw_parts(ptr,3)};
                    if header==[0x8a,43,0] {
                        let raw=unsafe{core::slice::from_raw_parts(ptr,48)};
                        if let Some(aperture)=crate::net_pci::aperture(entry,raw){
                            // Only inspect the documented read-only silicon ID bits of
                            // TxConfig through firmware on an already decoded candidate.
                            // Do not enable memory decoding or change device state.
                            if candidate==crate::network_inventory::Candidate::Realtek5g
                                && first_mem==Some(index) && aperture.length>=0x44
                                && config[1]&2!=0 {
                                let mut tx_config=0u32;
                                if unsafe{((*pci).read_memory)(pci,2,index as u8,0x40,1,(&mut tx_config as *mut u32).cast())}==0
                                    && tx_config!=u32::MAX {
                                    serial::write(b"sysVoid: Realtek candidate silicon XID=");
                                    serial::write_hex(u64::from((tx_config>>20)&0x7cf));
                                    serial::write(b"\r\n");
                                    if let Some(rev)=crate::rtl8126_revision::identify(config[0],class as u16,tx_config){
                                        serial::write(rev.marker());
                                        if aperture.length>=0x6d{
                                            let mut status=0xffu8;
                                            if unsafe{((*pci).read_memory)(pci,0,index as u8,0x6c,1,(&mut status as *mut u8).cast())}!=0{status=0xff;}
                                            serial::write(crate::rtl8126_revision::link_marker(status));
                                        }
                                        serial::write(b"sysVoid: expected Realtek firmware asset (not loaded): ");
                                        serial::write(rev.firmware_name().as_bytes());
                                        serial::write(b"\r\n");
                                    }
                                }
                            }
                            #[cfg(all(feature="qemu-net-self-test",not(feature="exception-self-test")))]
                            if config[0]==0x100e8086 && subsystem==0x11001af4 && class==0x0200
                                && (segment,bus,device,function)==(0,0,2,0) && index==0
                                && aperture.length==0x20000 {
                                _inventory.qemu_net=Some(crate::qemu_net::Endpoint{base:aperture.base});
                            }
                            serial::write(b"sysVoid: firmware NIC aperture index/base/length=");
                            for value in [index as u64,aperture.base,aperture.length]{
                                serial::write_hex(value);serial::write(b" ");
                            }
                            serial::write(b"\r\n");
                        }
                    }
                    unsafe{((*services).free_pool)(resources)};
                }
            }
        }
    }
    #[cfg(all(feature = "win32-render-self-test",not(feature = "exception-self-test")))]
    if (0x0300..=0x03ff).contains(&class){
        let (mut segment,mut bus,mut device,mut function)=(0,0,0,0);
        if unsafe{((*pci).get_location)(pci,&mut segment,&mut bus,&mut device,&mut function)}==0{
            if let Some(adapter)=crate::graphics_inventory::Address::checked(segment,bus,device,function)
                .and_then(|address|crate::graphics_inventory::Adapter::from_config(address,config)){
                _inventory.graphics.record(adapter);
            }else{_inventory.graphics.mark_incomplete();}
        }else{_inventory.graphics.mark_incomplete();}
    }
    #[cfg(all(feature = "virtio-gpu-self-test",not(feature = "exception-self-test")))]
    if config[0]==0x10501af4&&class>>8==3&&_inventory.virtio_gpu.is_none(){
        let mut bytes=[0u8;256];
        if unsafe{((*pci).read_config)(pci,0,0,bytes.len(),bytes.as_mut_ptr().cast())}==0{
            let (mut segment,mut bus,mut device,mut function)=(0,0,0,0);
            if unsafe{((*pci).get_location)(pci,&mut segment,&mut bus,&mut device,&mut function)}==0{
                if let Some(endpoint)=crate::virtio_gpu_pci::parse(&bytes)
                    .and_then(|t|crate::virtio_gpu_pci::Endpoint::new(t,segment,bus,device,function)){
                    // Keep DMA disabled until the kernel has reset this guarded device.
                    let command=((config[1]as u16)|2)&!4;
                    if unsafe{((*pci).write_config)(pci,1,4,1,(&command as *const u16).cast())}==0{
                        _inventory.virtio_gpu=Some(endpoint);
                    }
                }
            }
        }
    }
    #[cfg(feature = "nvme-self-test")]
    if class == 0x0108 && config[0] == 0x0010_1b36 && _inventory.qemu_nvme_bar.is_none() {
        _inventory.qemu_nvme_bar = unsafe { prepare_qemu_nvme(pci, config[1] as u16) };
    }
    #[cfg(all(feature = "usb-input-self-test", not(feature = "exception-self-test")))]
    if class == 0x0c03
        && (config[2] >> 8) & 255 == 0x30
        && config[0] == 0x000d1b36
        && _inventory.qemu_xhci_bar.is_none()
    {
        let (mut segment, mut bus, mut device, mut function) = (0, 0, 0, 0);
        if unsafe { ((*pci).get_location)(pci, &mut segment, &mut bus, &mut device, &mut function) }
            == 0
            && segment == 0
            && bus < 256
            && device < 32
            && function < 8
        {
            _inventory.qemu_xhci_bar =
                unsafe { prepare_qemu_nvme(pci, config[1] as u16) }.map(|base| {
                    (
                        base,
                        0x80000000
                            | ((bus as u32) << 16)
                            | ((device as u32) << 11)
                            | ((function as u32) << 8),
                    )
                });
        }
    }
    let message: &[u8] = match class {
        0x0300..=0x03ff => b"sysVoid: PCI display vendor=",
        0x0100..=0x01ff => b"sysVoid: PCI storage vendor=",
        0x0c03 => b"sysVoid: PCI USB vendor=",
        0x0200..=0x02ff => b"sysVoid: PCI network vendor=",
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
