#![no_std]
#![no_main]

#[cfg(not(all(target_arch = "x86_64", target_os = "uefi")))]
compile_error!("sysVoid currently requires the x86_64-unknown-uefi target");

#[cfg(feature = "ext4-mutation")]
#[cfg_attr(feature = "exception-self-test", allow(dead_code))]
mod access;
#[cfg(all(
    feature = "desktop-session-self-test",
    not(feature = "exception-self-test")
))]
mod account_admin;
#[cfg(all(feature = "accounts-self-test", not(feature = "exception-self-test")))]
mod account_boot;
#[cfg(feature = "ext4-mutation")]
#[allow(dead_code)]
mod account_entropy;
#[cfg(any(feature = "account-ui-self-test", feature = "win32-input-self-test"))]
#[cfg_attr(feature = "exception-self-test", allow(dead_code))]
mod account_form;
#[cfg(all(
    feature = "desktop-session-self-test",
    not(feature = "exception-self-test")
))]
mod account_lock;
#[cfg(all(feature = "account-ui-self-test", not(feature = "exception-self-test")))]
mod account_picker;
#[cfg(feature = "account-ui-self-test")]
#[cfg_attr(feature = "exception-self-test", allow(dead_code))]
mod account_screen;
#[cfg(all(
    feature = "desktop-session-self-test",
    not(feature = "exception-self-test")
))]
mod account_settings;
#[cfg(all(feature = "account-ui-self-test", not(feature = "exception-self-test")))]
mod account_ui_boot;
#[cfg(feature = "ext4-mutation")]
#[allow(dead_code)]
mod accounts;
#[cfg(feature = "ext4-mutation-self-test")]
mod block_cache;
#[cfg(not(feature = "exception-self-test"))]
mod boot_file;
#[cfg(all(
    feature = "desktop-session-self-test",
    not(feature = "exception-self-test")
))]
mod desktop;
#[cfg(not(feature = "exception-self-test"))]
mod elf;
mod exceptions;
#[cfg(all(
    feature = "desktop-session-self-test",
    not(feature = "exception-self-test")
))]
mod explorer;
#[cfg(any(feature = "nvme-self-test",feature="installed-root-probe"))]
mod ext4;
#[cfg(feature = "nvme-self-test")]
mod fat32;
#[cfg(not(feature = "exception-self-test"))]
#[cfg_attr(
    not(feature = "file-syscall-self-test"),
    allow(dead_code, unused_imports)
)]
mod file_calls;
mod framebuffer;
#[cfg(any(feature = "nvme-self-test",feature="installed-root-probe"))]
mod gpt;
#[cfg(all(feature="installed-root-probe",not(feature="exception-self-test"),not(feature="ext4-journal-self-test")))]
mod installed_root;
mod hardware;
mod network_inventory;
mod net_pci;
mod iommu_inventory;
mod iommu_boot;
mod rtl8126_revision;
#[cfg(all(feature="qemu-net-self-test",not(feature="exception-self-test")))]
mod qemu_net;
#[cfg(all(feature="qemu-net-ipv4-self-test",not(feature="exception-self-test")))]
mod net_wire;
#[cfg(all(feature="qemu-net-ipv4-self-test",not(feature="exception-self-test")))]
mod net_dhcp4;
#[cfg(all(feature="qemu-net-ipv4-self-test",not(feature="exception-self-test")))]
mod net_policy;
#[cfg(all(feature="qemu-net-self-test",not(feature="exception-self-test")))]
mod net_ipv6;
#[cfg(all(feature="qemu-net-self-test",not(feature="exception-self-test")))]
mod net_nd;
#[cfg(all(feature="qemu-net-self-test",not(feature="exception-self-test")))]
mod net_dns;
#[cfg(all(feature="qemu-net-self-test",not(feature="exception-self-test")))]
mod net_tcp;
#[cfg(feature = "firmware-network-probe")]
mod firmware_network;
#[cfg(any(feature = "ext4-journal-self-test", feature = "ext4-mutation"))]
mod jbd2;
mod kernel_stack;
#[cfg(any(all(feature = "account-ui-self-test", not(feature = "usb-input-self-test")), feature = "win32-input-self-test"))]
#[cfg_attr(feature = "exception-self-test", allow(dead_code, unused_imports))]
mod keyboard;
#[cfg(all(feature = "win32-mouse-self-test", not(feature = "exception-self-test")))]
mod ps2_mouse;
#[cfg(all(
    feature = "desktop-session-self-test",
    not(feature = "exception-self-test")
))]
mod launcher;
#[cfg(not(feature = "exception-self-test"))]
mod load_layout;
mod memory;
#[cfg(feature="win32-d3d12-object-self-test")]
mod frame_span;
#[cfg(feature = "nvme-self-test")]
mod nvme;
#[cfg(not(feature = "exception-self-test"))]
mod paging;
#[cfg(all(feature = "account-ui-self-test", not(feature = "exception-self-test")))]
mod password_memory;
#[cfg(feature = "pe-self-test")]
mod pe;
#[cfg(feature = "pe-self-test")]
mod pe_boot;
#[cfg(feature = "pe-exports-self-test")]
mod pe_exports;
#[cfg(feature = "pe-imports-self-test")]
mod pe_imports;
#[cfg(all(
    feature = "pe-execution-self-test",
    not(feature = "exception-self-test")
))]
mod pe_process;
#[cfg(feature = "pe-pair-execution-self-test")]
mod pe_binding;
#[cfg(feature = "pe-pair-execution-self-test")]
mod pe_pair_process;
#[cfg(all(feature = "win32-multi-self-test", not(feature = "exception-self-test")))]
mod pe_multi_process;
#[cfg(all(
    feature = "pe-execution-self-test",
    not(feature = "exception-self-test")
))]
mod pe_reloc;
#[cfg(all(feature = "usb-input-self-test", not(feature = "exception-self-test")))]
mod pointer;
mod serial;
mod splash;
#[cfg(feature = "ext4-mutation")]
mod storage_setup;
mod timer;
mod uefi;
#[cfg(all(feature = "account-ui-self-test", not(feature = "exception-self-test")))]
mod ui;
#[cfg(all(any(feature = "account-ui-self-test", feature = "win32-input-self-test",feature = "virtio-scanout-self-test"), not(feature = "exception-self-test")))]
mod ui_clock;
#[cfg(all(feature = "usb-input-self-test", not(feature = "exception-self-test")))]
mod usb;
#[cfg(not(feature = "exception-self-test"))]
mod user_buffer;
#[cfg(not(feature = "exception-self-test"))]
mod userspace;
mod wall_clock;
#[cfg(all(feature = "win32-env-self-test", not(feature = "exception-self-test")))]
mod win32_env;
#[cfg(all(feature = "win32-files-self-test", not(feature = "exception-self-test")))]
mod win32_files;
#[cfg(all(feature = "win32-spawn-self-test", not(feature = "exception-self-test")))]
mod win32_spawn;
#[cfg(all(feature = "win32-install-self-test", not(feature = "exception-self-test")))]
mod win32_install;
#[cfg(all(feature = "win32-dynamic-self-test", not(feature = "exception-self-test")))]
mod win32_dynamic;
#[cfg(all(feature = "win32-user32-self-test", not(feature = "exception-self-test")))]
mod win32_user32;
#[cfg(all(feature = "win32-gdi32-self-test", not(feature = "exception-self-test")))]
mod win32_gdi32;
#[cfg(all(feature = "win32-dxgi-self-test", not(feature = "exception-self-test")))]
mod win32_dxgi;
#[cfg(all(any(feature="win32-d3d12-object-self-test",feature="dxil-stage-self-test"),not(feature="exception-self-test")))]
mod win32_d3d12_objects;
#[cfg(any(feature="win32-d3d12-object-self-test",feature="dxil-stage-self-test"))]
mod shader_container;
#[cfg(any(feature="win32-d3d12-object-self-test",feature="dxil-stage-self-test"))]
mod shader_signature;
#[cfg(any(feature="win32-d3d12-object-self-test",feature="dxil-stage-self-test"))]
mod shader_bitstream;
#[cfg(any(feature="win32-d3d12-object-self-test",feature="dxil-stage-self-test"))]
mod shader_types;
#[cfg(feature="win32-d3d12-object-self-test")]
mod shader_arithmetic;
#[cfg(feature="win32-d3d12-object-self-test")]
mod shader_stage;
#[cfg(feature="dxil-stage-self-test")]
mod shader_metadata;
#[cfg(feature="dxil-stage-self-test")]
mod shader_module_values;
#[cfg(all(any(feature = "win32-render-self-test",feature="win32-d3d12-object-self-test",feature="dxil-stage-self-test"), not(feature = "exception-self-test")))]
mod software_gpu;
#[cfg(all(feature = "win32-render-self-test", not(feature = "exception-self-test")))]
mod software_gpu_calls;
#[cfg(all(feature = "win32-render-self-test", not(feature = "exception-self-test")))]
mod graphics_inventory;
#[cfg(all(feature = "virtio-gpu-self-test",not(feature = "exception-self-test")))]
mod virtio_gpu_pci;
#[cfg(all(feature = "virtio-gpu-self-test",not(feature = "exception-self-test")))]
mod virtio_gpu;
#[cfg(all(feature = "win32-present-self-test", not(feature = "exception-self-test")))]
mod pe_gui_process;
#[cfg(all(feature = "win32-desktop-self-test", not(feature = "exception-self-test")))]
mod desktop_apps;
#[cfg(all(feature = "win32-desktop-self-test", not(feature = "exception-self-test")))]
mod desktop_package;
#[cfg(all(feature = "win32-compositor-self-test", not(feature = "exception-self-test")))]
mod win32_compositor;
#[cfg(all(any(feature = "win32-registry-self-test", feature = "registry-editor-preview"), not(feature = "exception-self-test")))]
mod win32_registry;
#[cfg(all(feature = "registry-editor-preview", not(feature = "exception-self-test")))]
mod registry_panel;
#[cfg(all(feature = "win32-registry-self-test", not(feature = "exception-self-test")))]
mod win32_registry_calls;
#[cfg(all(any(feature = "win32-registry-disk-self-test", feature = "registry-editor-preview"), not(feature = "exception-self-test")))]
mod win32_registry_storage;

use core::arch::asm;
use core::ffi::c_void;
use core::panic::PanicInfo;

use uefi::{Status, SystemTable};

#[unsafe(no_mangle)]
extern "efiapi" fn efi_main(image: *mut c_void, table: *const SystemTable) -> Status {
    serial::init();
    serial::write(b"SVDBG1 boot=begin\r\n");
    serial::write(concat!("SVDBG1 version=", env!("CARGO_PKG_VERSION"), "\r\n").as_bytes());
    if let Some(build) = option_env!("SYSVOID_BUILD_SHA") {
        if build.len() == 40 && build.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
            serial::write(b"SVDBG1 build="); serial::write(build.as_bytes()); serial::write(b"\r\n");
        }
    }
    serial::write(b"sysVoid: x86-64 UEFI loader\r\n");

    // UEFI provides a valid system table and image handle at entry.
    unsafe { uefi::seed_clock(table) };
    let services = unsafe { (*table).boot_services };
    let acpi_root=unsafe{uefi::acpi_root(table)};
    let _inventory = unsafe { hardware::report(services) };
    #[cfg(feature = "firmware-network-probe")]
    unsafe { firmware_network::probe(services) };
    #[cfg(all(feature="installed-root-probe",not(feature="exception-self-test"),not(feature="ext4-journal-self-test")))]
    unsafe { installed_root::probe(image,services) };
    let framebuffer = unsafe { framebuffer::Framebuffer::discover(table, services) };

    #[cfg(not(feature = "exception-self-test"))]
    let executable = unsafe { boot_file::read_executable(image, services) };

    match unsafe { uefi::exit_boot_services(image, services) } {
        Ok(memory_map) => {
            let mut context = KernelContext {
                memory_map,
                acpi_root,
                framebuffer,
                #[cfg(all(feature="qemu-net-self-test",not(feature="exception-self-test")))]
                qemu_net: _inventory.qemu_net,
                #[cfg(all(feature = "win32-render-self-test",not(feature = "exception-self-test")))]
                graphics: _inventory.graphics,
                #[cfg(all(feature = "virtio-gpu-self-test",not(feature = "exception-self-test")))]
                virtio_gpu: _inventory.virtio_gpu,
                #[cfg(feature = "nvme-self-test")]
                nvme_bar: _inventory.qemu_nvme_bar,
                #[cfg(all(feature = "usb-input-self-test", not(feature = "exception-self-test")))]
                xhci_bar: _inventory.qemu_xhci_bar,
                #[cfg(not(feature = "exception-self-test"))]
                executable,
            };
            unsafe { kernel_stack::enter(core::ptr::addr_of_mut!(context).cast(), kernel_entry) }
        }
        Err(error) => {
            serial::write(b"sysVoid: firmware handoff failed\r\n");
    serial::write(b"SVDBG1 boot=handoff-failed\r\n");
            error
        }
    }
}

struct KernelContext {
    memory_map: uefi::MemoryMap,
    acpi_root:Option<u64>,
    framebuffer: Option<framebuffer::Framebuffer>,
    #[cfg(all(feature="qemu-net-self-test",not(feature="exception-self-test")))]
    qemu_net: Option<qemu_net::Endpoint>,
    #[cfg(all(feature = "win32-render-self-test",not(feature = "exception-self-test")))]
    graphics: graphics_inventory::Catalog,
    #[cfg(all(feature = "virtio-gpu-self-test",not(feature = "exception-self-test")))]
    virtio_gpu:Option<virtio_gpu_pci::Endpoint>,
    #[cfg(feature = "nvme-self-test")]
    nvme_bar: Option<usize>,
    #[cfg(all(feature = "usb-input-self-test", not(feature = "exception-self-test")))]
    xhci_bar: Option<(usize, u32)>,
    #[cfg(not(feature = "exception-self-test"))]
    executable: Result<&'static [u8], boot_file::ReadError>,
}

unsafe extern "sysv64" fn kernel_entry(context: *mut c_void) -> ! {
    let context = unsafe { context.cast::<KernelContext>().read() };
    kernel_main(
        context.memory_map,
        context.acpi_root,
        context.framebuffer,
        #[cfg(all(feature="qemu-net-self-test",not(feature="exception-self-test")))]
        context.qemu_net,
        #[cfg(all(feature = "win32-render-self-test",not(feature = "exception-self-test")))]
        context.graphics,
        #[cfg(all(feature = "virtio-gpu-self-test",not(feature = "exception-self-test")))]
        context.virtio_gpu,
        #[cfg(feature = "nvme-self-test")]
        context.nvme_bar,
        #[cfg(all(feature = "usb-input-self-test", not(feature = "exception-self-test")))]
        context.xhci_bar,
        #[cfg(not(feature = "exception-self-test"))]
        context.executable,
    )
}

fn kernel_main(
    memory_map: uefi::MemoryMap,
    acpi_root:Option<u64>,
    #[allow(unused_mut)] mut framebuffer: Option<framebuffer::Framebuffer>,
    #[cfg(all(feature="qemu-net-self-test",not(feature="exception-self-test")))]
    qemu_net: Option<qemu_net::Endpoint>,
    #[cfg(all(feature = "win32-render-self-test",not(feature = "exception-self-test")))]
    graphics: graphics_inventory::Catalog,
    #[cfg(all(feature = "virtio-gpu-self-test",not(feature = "exception-self-test")))]
    virtio_gpu:Option<virtio_gpu_pci::Endpoint>,
    #[cfg(feature = "nvme-self-test")] nvme_bar: Option<usize>,
    #[cfg(all(feature = "usb-input-self-test", not(feature = "exception-self-test")))]
    xhci_bar: Option<(usize, u32)>,
    #[cfg(not(feature = "exception-self-test"))] executable: Result<&[u8], boot_file::ReadError>,
) -> ! {
    // External interrupts stay disabled during bootstrap.
    unsafe { asm!("cli", options(nomem, nostack)) };
    serial::write(b"sysVoid: kernel entered after ExitBootServices\r\n");
    serial::write(b"SVDBG1 kernel=entered\r\n");
    exceptions::install();
    serial::write(b"sysVoid: CPU exception table installed\r\n");
    iommu_boot::report(acpi_root,&memory_map);
    let reserved_display = framebuffer
        .as_ref()
        .map(framebuffer::Framebuffer::physical_range);
    let mut frames = memory::FrameAllocator::new(memory_map, reserved_display);
    let Some(mut page) = frames.allocate() else {
        serial::write(b"sysVoid: no writable conventional memory frame\r\n");
        halt();
    };
    if !page.write_and_verify() {
        serial::write(b"sysVoid: physical frame readback failed\r\n");
        halt();
    }
    serial::write(b"sysVoid: verified 4096-byte physical frame\r\n");
    serial::write(b"SVDBG1 memory=verified\r\n");
    #[cfg(all(feature="wide-user-self-test",feature="win32-memory-self-test"))]
    compile_error!("wide user aperture is not yet qualified with legacy Win32 fixture addresses");
    #[cfg(all(feature="wide-user-self-test",not(feature="exception-self-test")))]
    {
        if paging::verify_wide(&mut frames).is_none(){
            serial::write(b"sysVoid: wide user aperture test failed\r\n");
            halt();
        }
        serial::write(b"sysVoid: sparse 512 MiB user aperture cross-leaf isolation verified\r\n");
    }
    #[cfg(feature = "pe-self-test")]
    pe_boot::verify();
    if let Some(ref framebuffer) = framebuffer {
        framebuffer.paint();
        serial::write(b"sysVoid: painted GOP framebuffer\r\n");
    serial::write(b"SVDBG1 display=gop\r\n");
    } else {
        serial::write(b"sysVoid: no supported GOP framebuffer at 1920x1080 or higher\r\n");
    serial::write(b"SVDBG1 display=unavailable\r\n");
    }
    #[cfg(all(
        feature = "nvme-self-test",
        any(
            not(feature = "file-syscall-self-test"),
            feature = "exception-self-test"
        )
    ))]
    nvme::verify_read(&mut frames, nvme_bar);
    if !kernel_stack::verify() {
        serial::write(b"sysVoid: bootstrap stack guard failed\r\n");
        halt();
    }
    serial::write(b"sysVoid: owned kernel stack and boundary canary verified\r\n");
    serial::write(b"SVDBG1 stack=verified\r\n");
    #[cfg(all(feature="dxil-stage-self-test",not(feature="exception-self-test")))]
    {
        let vs=include_bytes!(env!("SYSVOID_DXIL_VERTEX_FIXTURE"));
        let ps=include_bytes!(env!("SYSVOID_DXIL_PIXEL_FIXTURE"));
        let overflow=include_bytes!(env!("SYSVOID_DXIL_OVERFLOW_FIXTURE"));
        if software_gpu::dxil_draw::qualification(vs,ps,overflow).is_err()||!kernel_stack::verify(){
            serial::write(b"sysVoid: standard DXIL software draw failed\r\n");halt();
        }
        if !win32_d3d12_objects::dxil_guest_qualification(vs,ps,overflow)||!kernel_stack::verify(){
            serial::write(b"sysVoid: standard DXIL recorded RGBA command qualification failed\r\n");halt();
        }
        serial::write(b"sysVoid: standard DXIL recorded RGBA command ownership and rollback verified\r\n");
        serial::write(b"sysVoid: standard DXIL software triangle pixel oracle and transaction rollback verified\r\n");
    }
    #[cfg(all(feature="qemu-net-self-test",not(feature="exception-self-test")))]
    {
        if let Err(e)=qemu_net::run(&mut frames,qemu_net){serial::write(e);halt();}
        serial::write(b"sysVoid: native QEMU NIC stopped and DMA disabled\r\n");
    }
    let timer_verified = timer::verify_interrupts();
    if timer_verified {
        serial::write(b"sysVoid: verified three local APIC timer interrupts\r\n");
    serial::write(b"SVDBG1 timer=verified\r\n");
    } else {
        serial::write(b"sysVoid: local APIC timer probe unavailable\r\n");
    serial::write(b"SVDBG1 timer=unavailable\r\n");
    }
    #[cfg(all(feature="virtio-texture-self-test",not(feature="exception-self-test")))]
    let mut texture_frame=[[0u32;1024];3];
    #[cfg(all(
        feature = "pe-execution-self-test",
        not(feature = "exception-self-test")
    ))]
    if let Err(error) = userspace::verify_pe_execution(&mut frames, timer_verified,
        #[cfg(feature="virtio-texture-self-test")]
        &mut texture_frame,
    ) {
        serial::write(error);
        halt();
    }
    #[cfg(all(feature = "win32-d3d12-object-self-test", not(feature = "exception-self-test")))]
    let mut programmed_frame=[0u32;1024];
    #[cfg(all(feature = "win32-d3d12-object-self-test", not(feature = "exception-self-test")))]
    {
        if !kernel_stack::verify() {
            serial::write(b"sysVoid: post-PE graphics stack guard failed\r\n");
            halt();
        }
        serial::write(b"sysVoid: post-PE graphics stack guard verified\r\n");
        if !shader_container::qualification(){serial::write(b"sysVoid: shader structural inspection failed\r\n");halt();}
        serial::write(b"sysVoid: bounded DirectX shader container structure and malformed range rejection verified\r\n");
        if !shader_signature::qualification(){serial::write(b"sysVoid: shader signature qualification failed\r\n");halt();}
        serial::write(b"sysVoid: bounded SM6 signature rows and private float4 linkage verified\r\n");
        if !shader_bitstream::qualification(){serial::write(b"sysVoid: LLVM bitstream structural decoding failed\r\n");halt();}
        serial::write(b"sysVoid: bounded LLVM bitstream record decoding and malformed block rejection verified\r\n");
        if !shader_stage::qualification(){serial::write(b"sysVoid: private float4 shader stage qualification failed\r\n");halt();}
        serial::write(b"sysVoid: private float4 shader stage input output and RGBA8 conversion verified\r\n");
        if software_gpu::shader_draw::qualification().is_err(){serial::write(b"sysVoid: programmed software triangle qualification failed\r\n");halt();}
        serial::write(b"sysVoid: programmed software triangle pixel readback and transactional shader failure verified\r\n");
        if !win32_d3d12_objects::programmed_target_qualification(){serial::write(b"sysVoid: programmed D3D12 target qualification failed\r\n");halt();}
        serial::write(b"sysVoid: private programmed D3D12 RGBA8 backing and stale target rejection verified\r\n");
        if !win32_d3d12_objects::programmed_commands_qualification(&mut programmed_frame){serial::write(b"sysVoid: programmed command list qualification failed\r\n");halt();}
        serial::write(b"sysVoid: private programmed pipeline lifetime command rollback and frame capture verified\r\n");
    }
    #[cfg(all(feature = "win32-render-self-test", not(feature = "exception-self-test")))]
    {
        use graphics_inventory::{Driver,Family};
        if !graphics.complete()||!graphics.iter().any(|a|a.family()==Family::QemuDisplay)
            ||graphics.iter().any(|a|a.driver()!=Driver::Unbound)
            ||graphics.software_driver()!=Driver::SoftwareReference{
            serial::write(b"sysVoid: graphics hardware inventory qualification refused\r\n");halt();
        }
        serial::write(b"sysVoid: read-only PCI graphics catalog survived firmware handoff; physical acceleration remains unbound\r\n");
        // Multi-adapter OVMF configurations may provide no usable linear
        // GOP. The transport fixture is deliberately independent of firmware
        // display ownership; the separate reference fixture still requires GOP.
        let pixels=match software_gpu::qualification(){
            Ok(pixels)=>pixels,
            Err(_)=>{serial::write(b"sysVoid: software graphics reference qualification failed\r\n");halt();}
        };
        #[cfg(not(feature = "virtio-gpu-self-test"))]
        {
            if !framebuffer.as_mut().is_some_and(|display|display.present_reference(&pixels)){
                serial::write(b"sysVoid: software graphics reference GOP failed\r\n");halt();
            }
            serial::write(b"sysVoid: protected software graphics resources barriers triangle shader copy and fence verified on GOP\r\n");
        }
        #[cfg(feature = "virtio-gpu-self-test")]
        {
            if pixels[0]!=0x201008{halt();}
            serial::write(b"sysVoid: protected software graphics reference pixels verified before virtual GPU transfer\r\n");
        }
        #[cfg(feature = "virtio-gpu-self-test")]
        {
            let result=virtio_gpu.ok_or(&b"virtio GPU transport unavailable"[..]).and_then(|t|virtio_gpu::qualify(&mut frames,t,
                #[cfg(feature="virtio-texture-self-test")]
                &texture_frame,
                #[cfg(feature="virtio-d3d12-present-self-test")]
                &programmed_frame,
            ));
            if let Err(e)=result{serial::write(e);serial::write(b"\r\n");halt();}
            serial::write(b"sysVoid: virtio GPU modern PCI queue fenced 2D resource transfer and reset verified\r\n");
        }
    }
    #[cfg(all(feature = "win32-present-self-test", not(feature = "win32-desktop-self-test"), not(feature = "exception-self-test")))]
    {
        let result=framebuffer.as_mut().ok_or(&b"GOP unavailable for presentation test"[..])
            .and_then(|display|{
                userspace::verify_win32_present(&mut frames,timer_verified,display)?;
                #[cfg(feature = "win32-compositor-self-test")]
                userspace::verify_win32_compositor(&mut frames,timer_verified,display)?;
                Ok(())
            });
        if let Err(error)=result{serial::write(error);halt();}
    }
    #[cfg(feature = "exception-self-test")]
    unsafe {
        asm!("ud2", options(noreturn))
    };

    #[cfg(not(feature = "exception-self-test"))]
    match executable {
        Ok(image) => {
            serial::write(b"SVDBG1 userspace=launch\r\n");
            #[cfg(feature = "file-syscall-self-test")]
            {
                #[cfg(feature = "usb-input-self-test")]
                let input = match xhci_bar.and_then(|bar| {
                    match usb::Controller::new(&mut frames, bar.0, bar.1) {
                        Ok(c) => Some(c),
                        Err(e) => {
                            serial::write(b"sysVoid: native USB init failed: ");
                            serial::write(e);
                            serial::write(b"\r\n");
                            None
                        }
                    }
                }) {
                    Some(c) => Some(c),
                    None => None,
                };
                nvme::verify_files(
                    &mut frames,
                    nvme_bar,
                    image,
                    timer_verified,
                    framebuffer,
                    #[cfg(feature = "usb-input-self-test")]
                    input,
                );
                #[cfg(feature = "win32-disk-self-test")]
                userspace::run(&mut frames, image, timer_verified);
                #[cfg(not(feature = "win32-disk-self-test"))]
                halt();
            }
            #[cfg(not(feature = "file-syscall-self-test"))]
            userspace::run(&mut frames, image, timer_verified)
        }
        Err(error) => {
            use boot_file::ReadError;
            serial::write(b"SVDBG1 userspace=unavailable\r\n");
            serial::write(b"sysVoid: could not read boot executable");
            match error {
                ReadError::NoBootVolume => serial::write(b" (boot volume unavailable)"),
                ReadError::Open(status) | ReadError::Read(status) => {
                    serial::write(b" (UEFI status ");
                    serial::write_hex(status as u64);
                    serial::write(b")");
                }
                ReadError::TooLarge => serial::write(b" (larger than 64 KiB)"),
            }
            serial::write(b"\r\n");
            halt();
        }
    }
}

#[panic_handler]
fn panic(_: &PanicInfo<'_>) -> ! {
    serial::write(b"sysVoid: panic\r\n");
    serial::write(b"SVDBG1 panic=observed\r\n");
    halt()
}

fn halt() -> ! {
    loop {
        unsafe { asm!("cli", "hlt", options(nomem, nostack)) };
    }
}
