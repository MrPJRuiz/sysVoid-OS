# Platform choices

Versions checked December 3, 2026. The build pins the newest stable Rust release available at the time. We use stable releases for the prototype and can assess newer revisions as they ship.

| Technology | Version | Role |
| --- | --- | --- |
| [Rust](https://blog.rust-lang.org/2026/11/27/Rust-1.100.1/) | 1.100.1, edition 2024 | Pinned toolchain with built-in [x86-64 UEFI cross-compilation](https://doc.rust-lang.org/rustc/platform-support/unknown-uefi.html). |
| [Zig](https://ziglang.org/download/) | 0.17.1 | Evaluated as a freestanding alternative. Rust's stable UEFI target and explicit unsafe firmware boundary fit this first implementation. |
| [UEFI](https://uefi.org/specifications) | 2.11 | Firmware ABI, memory map, and [Graphics Output Protocol](https://uefi.org/specs/UEFI/2.11/12_Protocols_Console_Support.html#graphics-output-protocol). |
| [QEMU](https://www.qemu.org/download/) | 11.1.4 stable | x86-64 Q35 emulation. The 11.2 series was still in release candidate on the source page. |
| [EDK II](https://github.com/tianocore/edk2/releases/tag/edk2-stable202611) | stable202611 | Reference OVMF firmware for the VM. |
| [Vulkan](https://registry.khronos.org/vulkan/specs/latest/html/vkspec.html) | 1.4 series | Candidate API for future accelerated graphics after the necessary GPU drivers exist. |

## CPU and graphics

The first supported architecture is x86-64 with 64-bit UEFI firmware. Both Intel and AMD CPUs are in scope. The first image keeps the baseline x86-64 instruction set so later CPU feature requirements can be driven by measured needs. The layout is UEFI-only and has no 32-bit boot path.

For early display output, sysVoid keeps the firmware's active linear GOP mode if it is at least 1920 × 1080, or selects a compatible mode meeting that minimum and saves its address, dimensions, row pitch, and pixel format before handing control to the kernel. The CPU writes the boot graphic after firmware services exit. A GOP mode exposed by the firmware can be backed by integrated or discrete graphics. The prototype handles the standard 32-bit RGB and BGR formats. Without a usable mode, it continues to the kernel with serial diagnostics where a COM1 UART is available.

| Hardware | Initial display requirement | Native driver research |
| --- | --- | --- |
| Intel integrated graphics | Firmware exposes the selected output through linear GOP | Reference [Intel Xe](https://docs.kernel.org/gpu/xe/) and [i915](https://docs.kernel.org/gpu/i915.html) for device and display architecture. |
| AMD integrated Radeon graphics and discrete Radeon cards | Same GOP requirement | Use [AMDGPU documentation](https://docs.kernel.org/gpu/amdgpu/index.html) as a reference. Qualify integrated and discrete devices separately. |
| NVIDIA discrete cards | Same GOP requirement | Evaluate the [open GPU kernel modules](https://github.com/NVIDIA/open-gpu-kernel-modules) and GSP firmware interfaces. Check firmware availability and redistribution per supported device. |

The upstream Linux kernel modules depend on interfaces sysVoid does not have. Native support needs PCI enumeration, resource mapping, DMA and IOMMU management, interrupts, firmware loading, display mode-setting, and GPU memory and command submission. Develop the shared device infrastructure before selecting one reference PCI device per GPU family. Qualify hybrid graphics separately for output routing and adapter selection.

The hardware matrix should record PCI IDs, firmware revision, physical display output, basic boot, native mode-setting, and acceleration separately. The QEMU 11.1.4 smoke test with OVMF stable202611 verified the firmware handoff and the 1920 × 1080 emulated boot graphic. Hardware validation is pending for every physical GPU family. The prototype boots with Secure Boot disabled. Signing and the Secure Boot release chain are future work.

## Physical memory bring-up

The kernel retains the final UEFI memory map and its descriptor stride after a successful firmware handoff. The bootstrap frame allocator uses writable conventional memory above the first MiB and explicitly excludes the framebuffer. Loader code and data, including the memory-map buffer, and all firmware-owned ranges remain reserved. The allocator uses inherited identity mappings to write and read back every word of an allocated 4 KiB frame. Page-table ownership, reclaiming firmware boot-service memory, and freeing frames are later milestones.

## CPU exception diagnostics

After the UEFI handoff, the kernel installs an x86-64 interrupt descriptor table for CPU exception vectors 0–31. The fatal handler reports the vector, error code, and faulting instruction pointer over COM1. Page faults also report the address from CR2. It then halts the processor. This bootstrap still uses the inherited code segment and stack. Dedicated exception stacks, external interrupts, and fault recovery remain future work.

An opt-in test build executes an invalid instruction after the normal boot checks. From the repository root, using the same OVMF paths as the standard smoke test:

```sh
cargo build --release --locked --offline --features exception-self-test --target-dir target/exception-self-test
python3 scripts/smoke_boot.py /path/to/OVMF_CODE_4M.fd /path/to/OVMF_VARS_4M.fd \
    --image target/exception-self-test/x86_64-unknown-uefi/release/sysvoid.efi --expect-fault
```

The test expects a vector 6 diagnostic with a nonzero instruction pointer. Regular builds omit the deliberate fault.
