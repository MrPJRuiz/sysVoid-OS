use core::ffi::c_void;
use core::ptr::{addr_of_mut, null_mut};

pub type Status = usize;
const ERROR: Status = 1 << (usize::BITS - 1);
const INVALID_PARAMETER: Status = ERROR | 2;
const BUFFER_TOO_SMALL: Status = ERROR | 5;
const UNSUPPORTED: Status = ERROR | 3;

#[repr(C)]
pub struct Guid(pub u32, pub u16, pub u16, pub [u8; 8]);

#[repr(C)]
pub struct SystemTable {
    header: [u64; 3],
    firmware_vendor: *const u16,
    firmware_revision: u32,
    console_in_handle: *mut c_void,
    console_in: *mut c_void,
    pub console_out_handle: *mut c_void,
    console_out: *mut c_void,
    error_handle: *mut c_void,
    error_out: *mut c_void,
    runtime_services: *mut c_void,
    pub boot_services: *const BootServices,
    configuration_count:usize,
    configuration:*const ConfigurationTable,
}
#[repr(C)]
struct ConfigurationTable{guid:Guid,table:*const c_void}
const ACPI20:Guid=Guid(0x8868e871,0xe4f1,0x11d3,[0xbc,0x22,0x00,0x80,0xc7,0x3c,0x88,0x81]);
/// Copy the pointer value before ExitBootServices; no ACPI dereference here.
pub unsafe fn acpi_root(table:*const SystemTable)->Option<u64>{
    let count=unsafe{(*table).configuration_count};let entries=unsafe{(*table).configuration};
    if count>1024||entries.is_null(){return None;}
    let mut found=None;
    for i in 0..count{
        let e=unsafe{&*entries.add(i)};
        if e.guid.0==ACPI20.0&&e.guid.1==ACPI20.1&&e.guid.2==ACPI20.2&&e.guid.3==ACPI20.3{
            if e.table.is_null()||found.is_some(){return None;}
            found=Some(e.table as u64);
        }
    }
    found
}

type Protocol = extern "efiapi" fn(*mut c_void, *const Guid, *mut *mut c_void) -> Status;
type LocateProtocol = extern "efiapi" fn(*const Guid, *mut c_void, *mut *mut c_void) -> Status;
type GetMemoryMap =
    extern "efiapi" fn(*mut usize, *mut c_void, *mut usize, *mut usize, *mut u32) -> Status;

#[repr(C)]
pub struct BootServices {
    header: [u64; 3],
    before_get_memory_map: [usize; 4],
    get_memory_map: GetMemoryMap,
    allocate_pool: usize,
    pub free_pool: extern "efiapi" fn(*mut c_void) -> Status,
    before_handle_protocol: [usize; 9],
    handle_protocol: Protocol,
    before_exit_boot_services: [usize; 9],
    exit_boot_services: extern "efiapi" fn(*mut c_void, usize) -> Status,
    before_locate_handle_buffer: [usize; 9],
    pub locate_handle_buffer: extern "efiapi" fn(
        u32,
        *const Guid,
        *mut c_void,
        *mut usize,
        *mut *mut *mut c_void,
    ) -> Status,
    locate_protocol: LocateProtocol,
}

const _: () = {
    assert!(core::mem::offset_of!(SystemTable, boot_services) == 96);
    assert!(core::mem::offset_of!(SystemTable, configuration_count) == 104);
    assert!(core::mem::offset_of!(SystemTable, configuration) == 112);
    assert!(core::mem::offset_of!(BootServices, get_memory_map) == 56);
    assert!(core::mem::offset_of!(BootServices, free_pool) == 72);
    assert!(core::mem::offset_of!(BootServices, handle_protocol) == 152);
    assert!(core::mem::offset_of!(BootServices, exit_boot_services) == 232);
    assert!(core::mem::offset_of!(BootServices, locate_handle_buffer) == 312);
    assert!(core::mem::offset_of!(BootServices, locate_protocol) == 320);
};

pub unsafe fn find_protocol(
    table: *const SystemTable,
    services: *const BootServices,
    guid: &Guid,
) -> Option<*mut c_void> {
    if let Some(interface) =
        unsafe { protocol_on_handle(services, (*table).console_out_handle, guid) }
    {
        return Some(interface);
    }
    let mut interface = null_mut();
    let status = unsafe { ((*services).locate_protocol)(guid, null_mut(), &mut interface) };
    (status == 0 && !interface.is_null()).then_some(interface)
}

pub unsafe fn protocol_on_handle(
    services: *const BootServices,
    handle: *mut c_void,
    guid: &Guid,
) -> Option<*mut c_void> {
    let mut interface = null_mut();
    let status = unsafe { ((*services).handle_protocol)(handle, guid, &mut interface) };
    (status == 0 && !interface.is_null()).then_some(interface)
}

const MAP_CAPACITY: usize = 256 * 1024;
#[repr(C, align(8))]
struct MapBuffer([u8; MAP_CAPACITY]);

static mut MEMORY_MAP: MapBuffer = MapBuffer([0; MAP_CAPACITY]);

pub struct MemoryMap {
    bytes: &'static [u8],
    stride: usize,
}

impl MemoryMap {
    pub fn descriptors(&self) -> core::slice::ChunksExact<'static, u8> {self.bytes.chunks_exact(self.stride)}
    pub fn into_descriptors(self) -> core::slice::ChunksExact<'static, u8> {
        self.bytes.chunks_exact(self.stride)
    }
}

pub unsafe fn exit_boot_services(
    image: *mut c_void,
    services: *const BootServices,
) -> Result<MemoryMap, Status> {
    let mut attempted_exit = false;
    // Firmware may change the map during the first ExitBootServices call.
    loop {
        let mut size = MAP_CAPACITY;
        let mut key = 0;
        let mut descriptor_size = 0;
        let mut descriptor_version = 0;
        let status = unsafe {
            ((*services).get_memory_map)(
                &mut size,
                addr_of_mut!(MEMORY_MAP).cast(),
                &mut key,
                &mut descriptor_size,
                &mut descriptor_version,
            )
        };
        if status != 0 {
            if attempted_exit {
                // The firmware may already have partially shut down.
                crate::serial::write(b"sysVoid: memory map refresh failed\r\n");
                crate::halt();
            }
            if status == BUFFER_TOO_SMALL {
                crate::serial::write(b"sysVoid: memory map exceeds loader buffer\r\n");
            }
            return Err(status);
        }
        if descriptor_version != 1
            || descriptor_size < 40
            || size == 0
            || size > MAP_CAPACITY
            || !size.is_multiple_of(descriptor_size)
        {
            if attempted_exit {
                crate::serial::write(b"sysVoid: unsupported refreshed memory map\r\n");
                crate::halt();
            }
            return Err(UNSUPPORTED);
        }
        let status = unsafe { ((*services).exit_boot_services)(image, key) };
        if status == 0 {
            // Firmware has finished writing to this loader-owned buffer.
            let bytes =
                unsafe { core::slice::from_raw_parts(addr_of_mut!(MEMORY_MAP).cast::<u8>(), size) };
            return Ok(MemoryMap {
                bytes,
                stride: descriptor_size,
            });
        }
        if attempted_exit || status != INVALID_PARAMETER {
            crate::serial::write(b"sysVoid: ExitBootServices failed\r\n");
            crate::halt();
        }
        attempted_exit = true;
    }
}

// UEFI 2.11, sections 4.5 and 8.3.1. Read only before firmware handoff.
#[repr(C)]
#[derive(Default)]
struct FirmwareTime {
    year: u16,
    month: u8,
    day: u8,
    hour: u8,
    minute: u8,
    second: u8,
    pad1: u8,
    nanosecond: u32,
    timezone: i16,
    daylight: u8,
    pad2: u8,
}
#[repr(C)]
struct RuntimeTime {
    header: [u64; 3],
    get_time: extern "efiapi" fn(*mut FirmwareTime, *mut c_void) -> Status,
}
pub unsafe fn seed_clock(table: *const SystemTable) {
    let runtime = unsafe { (*table).runtime_services }.cast::<RuntimeTime>();
    if runtime.is_null() {
        return;
    }
    let mut time = FirmwareTime::default();
    if unsafe { ((*runtime).get_time)(&mut time, null_mut()) } == 0 {
        crate::wall_clock::seed(
            time.year,
            time.month,
            time.day,
            time.hour,
            time.minute,
            time.second,
        );
    }
}
const _: () = {
    assert!(core::mem::size_of::<FirmwareTime>() == 16);
    assert!(core::mem::offset_of!(RuntimeTime, get_time) == 24);
};
