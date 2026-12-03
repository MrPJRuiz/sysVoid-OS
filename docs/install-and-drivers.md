# Installation, local accounts, and drivers

The bootable ISO is a live developer preview. It boots the kernel and the two-task ELF smoke program without an installed system. The boot path opens its executable read-only and leaves host disks untouched. The ISO has an x86-64 UEFI boot entry and an embedded GPT EFI System Partition. Secure Boot signing and physical hardware qualification are pending.

## Installer and local sign-in

1. Implement native block I/O and a filesystem with tested reads, writes, and recovery. Use VM disk images to test interrupted writes and reboot before hardware installation.
2. Add a graphical first-run installer that lists disks by model, capacity, and identifier, shows the proposed partition changes, and requires explicit confirmation before writing to the selected disk.
3. Add a persistent local account store, an administrator created during setup, and separate home directories. Back file ownership and access checks with kernel user IDs. Use a maintained implementation of [Argon2id](https://www.rfc-editor.org/rfc/rfc9106.html) with independently generated per-account salts for password verification.
4. Add a login screen that starts a session under the selected account's user ID. Test separate accounts, failed sign-ins, logout, and reboot persistence with networking disabled.

## Driver design references

Firmware PCI enumeration records display, storage, and USB controller IDs over serial before the firmware handoff. Firmware GOP supplies the preview's boot framebuffer. Native drivers need their own device discovery, PCI resource handling, interrupts, and DMA.

| Device family | Current reference | First validation |
| --- | --- | --- |
| NVMe storage | [NVMe 2.4 specifications](https://nvmexpress.org/specifications/) | QEMU test reads a fragmented FAT32 file through native NVMe. Physical devices and writes are pending. |
| USB keyboard and mouse | xHCI controller programming interface and USB HID | Enumerate USB devices and receive keyboard input after the firmware handoff. |
| Intel integrated graphics | [Intel Xe display and GPU documentation](https://docs.kernel.org/gpu/xe/) | Identify device IDs and qualify display output on a specific Intel platform. |
| AMD integrated and discrete Radeon | [AMDGPU and Radeon hardware documentation](https://docs.kernel.org/gpu/amdgpu/) | Validate an AMD APU and a discrete RDNA card separately. |
| NVIDIA discrete | [NVIDIA open GPU kernel modules 620.85.02](https://github.com/NVIDIA/open-gpu-kernel-modules/releases/tag/620.85.02) | Identify the device and its firmware requirements before implementing a native control path. |

The Intel and AMD references describe Linux drivers. NVIDIA's open modules also require a Linux kernel interface and compatible firmware. The preview ships firmware-based display support and PCI inventory. Native display modes, accelerators, and installation storage drivers require implementation and testing in sysVoid.

## Native storage development test

The opt-in NVMe test initializes the QEMU NVMe controller after UEFI boot services exit and polls for command completions. It identifies namespace 1, reads the primary GPT and validates both checksums, then follows a FAT32 root-directory and file cluster chain. The fixture uses 512-byte logical blocks and a 1,024-byte file stored in noncontiguous clusters.

Build the boot-check ELF as described in the README, then run:

```sh
cargo build --release --locked --offline --features nvme-self-test --target-dir target/nvme-self-test
uv run --no-project python scripts/smoke_boot.py /path/to/OVMF_CODE_4M.fd /path/to/OVMF_VARS_4M.fd \
    --image target/nvme-self-test/x86_64-unknown-uefi/release/sysvoid.efi --expect-nvme
```

The smoke harness creates and attaches a disposable read-only NVMe image. Use `--expect-nvme-gpt-error` or `--expect-nvme-fat-error` in place of `--expect-nvme` to test rejection of a bad GPT checksum or a cyclic FAT32 file chain.

The probe is limited to QEMU's emulated controller, with identity-mapped DMA, 4 KiB controller pages, and 512-byte namespace blocks. The FAT32 reader supports short names in the root directory, with bounded file and directory reads. The current live ISO still uses the firmware to load its boot files. Native writes, hardware NVMe qualification, recovery using the backup GPT, and general filesystem support are pending.
