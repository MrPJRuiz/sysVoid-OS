use core::ffi::c_void;
use core::ptr::{addr_of_mut, null_mut};

use crate::uefi::{BootServices, Guid, Status, protocol_on_handle};

const LOADED_IMAGE: Guid = Guid(
    0x5b1b31a1,
    0x9562,
    0x11d2,
    [0x8e, 0x3f, 0, 0xa0, 0xc9, 0x69, 0x72, 0x3b],
);
const SIMPLE_FS: Guid = Guid(
    0x964e5b22,
    0x6459,
    0x11d2,
    [0x8e, 0x39, 0, 0xa0, 0xc9, 0x69, 0x72, 0x3b],
);
const CAPACITY: usize = 64 * 1024;
const ASCII_PATH: &[u8] = b"\\EFI\\SYSVOID\\BOOTCHK.ELF\0";
const PATH: [u16; ASCII_PATH.len()] = {
    let mut utf16 = [0; ASCII_PATH.len()];
    let mut index = 0;
    while index < ASCII_PATH.len() {
        utf16[index] = ASCII_PATH[index] as u16;
        index += 1;
    }
    utf16
};

static mut EXECUTABLE: [u8; CAPACITY + 1] = [0; CAPACITY + 1];

#[repr(C)]
struct LoadedImage {
    revision: u32,
    parent_handle: *mut c_void,
    system_table: *const c_void,
    device_handle: *mut c_void,
}

#[repr(C)]
struct SimpleFileSystem {
    revision: u64,
    open_volume: extern "efiapi" fn(*mut Self, *mut *mut File) -> Status,
}

#[repr(C)]
struct File {
    revision: u64,
    open: extern "efiapi" fn(*mut Self, *mut *mut Self, *const u16, u64, u64) -> Status,
    close: extern "efiapi" fn(*mut Self) -> Status,
    delete: usize,
    read: extern "efiapi" fn(*mut Self, *mut usize, *mut u8) -> Status,
}

pub enum ReadError {
    NoBootVolume,
    Open(Status),
    Read(Status),
    TooLarge,
}

pub unsafe fn boot_device(image:*mut c_void,services:*const BootServices)->Option<*mut c_void>{
    let loaded=unsafe{protocol_on_handle(services,image,&LOADED_IMAGE)}?.cast::<LoadedImage>();
    let device=unsafe{(*loaded).device_handle};
    (!device.is_null()).then_some(device)
}

pub unsafe fn read_executable(
    image: *mut c_void,
    services: *const BootServices,
) -> Result<&'static [u8], ReadError> {
    let loaded = unsafe { protocol_on_handle(services, image, &LOADED_IMAGE) }
        .ok_or(ReadError::NoBootVolume)?
        .cast::<LoadedImage>();
    let device = unsafe { (*loaded).device_handle };
    let fs = unsafe { protocol_on_handle(services, device, &SIMPLE_FS) }
        .ok_or(ReadError::NoBootVolume)?
        .cast::<SimpleFileSystem>();

    let mut root = null_mut();
    let status = unsafe { ((*fs).open_volume)(fs, &mut root) };
    if status != 0 || root.is_null() {
        return Err(ReadError::Open(status));
    }

    let result = unsafe { read_from_root(root) };
    unsafe { ((*root).close)(root) };
    result
}

unsafe fn read_from_root(root: *mut File) -> Result<&'static [u8], ReadError> {
    let mut file = null_mut();
    let status = unsafe { ((*root).open)(root, &mut file, PATH.as_ptr(), 1, 0) };
    if status != 0 || file.is_null() {
        return Err(ReadError::Open(status));
    }

    let data = addr_of_mut!(EXECUTABLE).cast::<u8>();
    let mut size = 0;
    let result = loop {
        let available = CAPACITY + 1 - size;
        let mut count = available;
        let status = unsafe { ((*file).read)(file, &mut count, data.add(size)) };
        if status != 0 {
            break Err(ReadError::Read(status));
        }
        if count > available || count + size > CAPACITY {
            break Err(ReadError::TooLarge);
        }
        if count == 0 {
            break Ok(unsafe { core::slice::from_raw_parts(data, size) });
        }
        size += count;
    };
    unsafe { ((*file).close)(file) };
    result
}
