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

After the UEFI handoff, the kernel installs an x86-64 interrupt descriptor table for CPU exception vectors 0–31. The fatal handler reports the vector, error code, and faulting instruction pointer over COM1. Page faults also report the address from CR2. It then halts the processor. Initial exception handling uses the inherited code segment and stack. Before entering ring 3, sysVoid installs its own segment table and a dedicated ring-0 transition stack. Per-exception stacks and fault recovery remain future work.

An opt-in test build executes an invalid instruction after the normal boot checks. From the repository root, using the same OVMF paths as the standard smoke test:

```sh
cargo build --release --locked --offline --features exception-self-test --target-dir target/exception-self-test
uv run --no-project python scripts/smoke_boot.py /path/to/OVMF_CODE_4M.fd /path/to/OVMF_VARS_4M.fd \
    --image target/exception-self-test/x86_64-unknown-uefi/release/sysvoid.efi --expect-fault
```

The test expects a vector 6 diagnostic with a nonzero instruction pointer. Regular builds omit the deliberate fault.

## Timer and userspace scheduling

The bootstrap verifies three periodic local APIC interrupts, then uses one-shot interrupts to preempt userspace tasks. It disarms the timer while the scheduler runs. It supports the xAPIC MMIO and x2APIC MSR interfaces when firmware leaves the local APIC enabled. The timer rate is uncalibrated.

The kernel creates a separate four-level page-table root for each task. It inherits the lower-level firmware mappings for kernel execution with their top-level user permission cleared. The loader maps ELF segments with their requested read, write, and execute permissions, then supplies an unmapped guard page and a writable non-executable stack. The prototype requires NX and an unused PML4 slot 255 in the inherited four-level root. It uses the firmware identity mappings for page-table access.

The [boot-check program](../apps/boot-check/main.s) is built separately with the pinned Rust toolchain's `x86_64-unknown-none` target. The UEFI loader reads up to 64 KiB from `\EFI\SYSVOID\BOOTCHK.ELF` on the same volume as the EFI image and closes both file handles before obtaining the final memory map. The kernel parses the bytes after the handoff.

The ELF loader accepts static little-endian x86-64 `ET_EXEC` images linked into the boot program's fixed 2 MiB user range at `0x7f8000000000`. Each loadable segment must be page-aligned in the file and in memory, stay inside the program range, and occupy distinct pages. Writable-executable segments, invalid bounds, and entries outside a file-backed executable segment are rejected. The loader clears each allocated page before copying file-backed bytes, including for BSS-only pages.

The bootstrap runs two boot-check tasks in round-robin order. The `int 0x80` interface takes a call number in RAX and one argument in RDI. Call 2 increments its argument and resumes the same task. Call 3 saves the task and yields with RAX set to zero on resume. Call 1 exits with the supplied status. The kernel restores its original page-table root after each yield or exit.

Each context saves the general-purpose registers, the IRETQ frame, and the FXSAVE state. The smoke test checks that both tasks yield and exit with the expected statuses of 42 and 7. Both tasks check their private data, stack, general-purpose registers, and XMM0 after resuming. The kernel then reclaims both address spaces together and checks that the frame allocator can reuse the first page-table frame.

The scheduler is single-CPU. It enables timer interrupts in ring 3 after a successful APIC probe and switches tasks on the resulting interrupt. On systems where the probe fails, tasks run cooperatively. Scheduling arbitrary programs, per-task fault recovery, and extended state beyond FXSAVE are later work.

The preemption test keeps task 1 busy in ring 3 without making a system call. It verifies a timer interrupt lets task 2 run before task 1 reaches its first yield, then checks both exit statuses:

```sh
cargo build --release --locked --offline --features preemption-self-test --target-dir target/preemption-self-test
uv run --no-project python scripts/smoke_boot.py /path/to/OVMF_CODE_4M.fd /path/to/OVMF_VARS_4M.fd \
    --image target/preemption-self-test/x86_64-unknown-uefi/release/sysvoid.efi --expect-preemption
```

Build the standalone ELF using the README command before running the isolation test. It uses the same launch path, then tries a ring-3 read from a supervisor-only mapping. The smoke test checks that the CPU reported a page-protection fault with the user bit set:

```sh
cargo build --release --locked --offline --features user-isolation-self-test --target-dir target/user-isolation-self-test
uv run --no-project python scripts/smoke_boot.py /path/to/OVMF_CODE_4M.fd /path/to/OVMF_VARS_4M.fd \
    --image target/user-isolation-self-test/x86_64-unknown-uefi/release/sysvoid.efi --expect-isolation-fault
```

The smoke harness also accepts `--expect-missing-elf` to omit the file, and `--expect-rejected-elf --program PATH` to stage an invalid test image. Both expect normal kernel boot diagnostics and the splash, followed by a loader diagnostic before any userspace page-table switch.


### Checked user-buffer transfers

`UserPages::copy_from_user` and `copy_to_user` preflight a complete transfer of at most 4 KiB before touching user data. The shared `user_buffer` resolver walks all four levels of the selected task's pinned, kernel-owned page tables. It requires present/user mappings at every level and writable mappings at every level for a destination. It rejects huge-page branches, null table/data frames, arithmetic overflow, guard/unmapped pages, and addresses outside the task's lower-canonical aperture. A zero-length copy touches no pointer or table. These checks follow the paging permission model in the [Intel architecture manuals](https://www.intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html).

A transfer crossing two pages receives a complete physical-span plan before copying begins. The wrappers use the allocator's existing physical identity mappings; they do not dereference a submitted user pointer directly. Task page tables and data frames must remain pinned and unmodified during the copy. The current single-core task lifecycle provides that ownership; future SMP, unmapping, or demand paging needs explicit pinning and synchronization. This is not a general validator for corrupted kernel page tables or an exception-recovery mechanism for faulty physical RAM.

```sh
uv run --no-project python scripts/check_buffers.py
```

The host suite checks permission failures at every level, unaligned spans, unmapped second pages, size/address boundaries, unsupported huge pages, leaf PAT/NX bits, and empty transfers. Before either ring-3 task runs, the kernel tests copying its private stack, refusal to write its code page, rejection of supervisor aliases and guard/out-of-range pointers without changing outputs, and isolation of the two tasks' stack contents. The boot harness requires the success marker for normal and isolation/preemption tests.

These helpers now form the memory-copy boundary for the [development file-call service](file-syscalls.md). The gated native test invokes that service from ring 3 using trusted fixture identities. Persistent account authentication, a production mount service, and a stable application ABI remain pending.
