#![no_std]
#![no_main]

#[cfg(not(all(target_arch = "x86_64", target_os = "uefi")))]
compile_error!("sysVoid currently requires the x86_64-unknown-uefi target");

mod framebuffer;
mod serial;
mod splash;
mod uefi;

use core::arch::asm;
use core::ffi::c_void;
use core::panic::PanicInfo;

use uefi::{Status, SystemTable};

#[unsafe(no_mangle)]
extern "efiapi" fn efi_main(image: *mut c_void, table: *const SystemTable) -> Status {
    serial::init();
    serial::write(b"sysVoid: x86-64 UEFI loader\r\n");

    // UEFI provides a valid system table and image handle at entry.
    let services = unsafe { (*table).boot_services };
    let framebuffer = unsafe { framebuffer::Framebuffer::discover(table, services) };

    match unsafe { uefi::exit_boot_services(image, services) } {
        Ok(()) => kernel_main(framebuffer),
        Err(error) => {
            serial::write(b"sysVoid: firmware handoff failed\r\n");
            error
        }
    }
}

fn kernel_main(framebuffer: Option<framebuffer::Framebuffer>) -> ! {
    // No interrupt handlers are installed yet.
    unsafe { asm!("cli", options(nomem, nostack)) };
    serial::write(b"sysVoid: kernel entered after ExitBootServices\r\n");
    if let Some(framebuffer) = framebuffer {
        framebuffer.paint();
        serial::write(b"sysVoid: painted GOP framebuffer\r\n");
    } else {
        serial::write(b"sysVoid: no supported GOP framebuffer at 1920x1080 or higher\r\n");
    }
    halt()
}

#[panic_handler]
fn panic(_: &PanicInfo<'_>) -> ! {
    serial::write(b"sysVoid: panic\r\n");
    halt()
}

fn halt() -> ! {
    loop {
        unsafe { asm!("cli", "hlt", options(nomem, nostack)) };
    }
}
