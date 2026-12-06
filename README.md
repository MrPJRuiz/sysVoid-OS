# sysVoid OS

sysVoid OS is a from-scratch, open-source desktop operating system project for modern 64-bit PCs. The goal is a minimal desktop that works offline from first boot.

## Design goals

- Target x86-64 PCs with UEFI first. Build an original kernel and desktop shell.
- Use local accounts with no required sign-in to an online service, telemetry, or background cloud features. The system's only routine outbound traffic should be update checks. User-launched apps can go online when requested.
- Provide a desktop, app launcher, file explorer, and control panel. Follow the sysVoid OS desktop concept art as the visual direction.
- Bring Chromium to the platform as an upstream open-source application.
- Support UEFI Secure Boot for release images. Validate the signing and update chain before making hardware support claims.
- Prioritize [Windows x64 `.exe` and Direct3D 12 compatibility](docs/windows-first-architecture.md) through built-in application interfaces on our own kernel. Defer Linux binary compatibility; qualify anti-cheat support separately with vendors.
- Plan [post-quantum cryptography](docs/cryptography-direction.md) for appropriate key-establishment/signature roles, using vetted implementations and measured security gates. Keep the default system minimal and local-first.

## Roadmap

1. **First boot** — Build an x86-64 UEFI image that boots in QEMU, hands off to the kernel, and prints a boot message to serial. Publish build and verification instructions.
2. **Kernel foundations** — Add memory management, interrupts, scheduling, userspace, and basic storage and input.
3. **Desktop preview** — Bring up graphics, a desktop shell, an app launcher, a file explorer, and local settings.
4. **Release foundations** — Validate signed boot, signed updates, and recovery on reference hardware. Establish a driver support matrix.
5. **Windows-first application platform** — Strengthen process services and PE32+ loading, then build Windows-compatible runtime/registry/services and qualify graphics, applications and games. Native Windows-facing Direct3D 12 is the target; anti-cheat acceptance is a separate vendor-supported milestone. Linux application compatibility is deferred.

## Status

The [Windows-format foundation](docs/pe-foundation.md) validates and stages a bounded subset of x64 PE32+ images. An opt-in [execution proof](docs/pe-execution.md) runs two original import-free PE console probes at user privilege with private memory and normal-exit cleanup. A separate [bounded relocation proof](docs/pe-relocation.md) now runs an original PE image at two chosen addresses with code/data fixups and private state. The [read-only import inspector](docs/pe-imports.md) also validates named and ordinal DLL requests; execution plans continue to refuse importing images. A separate [DLL export reader](docs/pe-exports.md) now classifies code/data/forwarders and matches named or ordinal requests as read-only metadata. General Windows applications, DLL loading and Direct3D are not supported yet.

Recovery tests contain user page faults, invalid instructions and divide errors, let healthy peers finish, and reclaim paired user allocations. The [native file crash tests](docs/file-crash-recovery.md) also qualify real ext4 open-file/orphan cleanup. Desktop session builds now contain these application faults and show a clickable [recovery notice](docs/desktop-crash-recovery.md); cleanup and storage failures retain fail-closed handling.

The [modern desktop theme](docs/desktop-theme.md) implements the approved ivory/teal Files window, local setup/sign-in, Settings and account management, standard personal folders, a bottom taskbar with a firmware-local clock, and a clickable application launcher. The existing account and private-storage workflows remain connected to the native UI.

The x86-64 UEFI prototype uses Rust 1.100.1. After the firmware handoff, it installs CPU exception diagnostics, verifies a 4 KiB physical memory frame, draws the mascot splash, and receives interrupts from the local APIC timer. It loads a standalone ring-3 ELF from the EFI boot volume and runs two instances in separate address spaces. Tasks can yield or be preempted by the local APIC timer. They verify their saved state on resume, and exit before the kernel reclaims their pages and halts. The 1080p splash is embedded in the EFI image and centered on larger modes. Without a suitable display mode, diagnostics are available over serial where the hardware provides COM1. See the [platform notes](docs/platform.md) for hardware status and test builds.

### Build and smoke test

Install [rustup](https://rustup.rs/), QEMU 11.1.4, matching x86-64 OVMF code and variable images from EDK II stable202611, and [uv](https://docs.astral.sh/uv/). The repository pins Python 3.15.2 for its smoke tests. Run from the repository root.

```sh
cargo build --release --locked --offline
cargo build --release --locked --offline --manifest-path apps/boot-check/Cargo.toml \
    --target x86_64-unknown-none --target-dir target
uv run --no-project python scripts/smoke_boot.py /path/to/OVMF_CODE_4M.fd /path/to/OVMF_VARS_4M.fd
```

The first invocation may download the pinned Rust toolchain and both compilation targets through rustup. The project has no Cargo dependencies. The smoke test stages the EFI binary at `EFI/BOOT/BOOTX64.EFI` and the standalone ELF at `EFI/SYSVOID/BOOTCHK.ELF`, disables VM networking, and checks the kernel, memory, timer, and userspace messages over COM1 and verifies the rendered pixels.

## Storage development

The opt-in storage backend supports journaled ext4 mutation, restartable large-file cleanup, hard links, sparse files, a persistent weekly NVMe TRIM policy, credential-bound access checks for private files and read-only mounts, task-owned inode handles that survive rename and unlink, and experimental ring-3 file calls with checked user buffers, plus private atomic storage ready for the account-service implementation. It is exercised on disposable images; normal preview builds keep storage mutation disabled. See the [account-storage readiness gate](docs/storage-readiness.md) and [storage implementation and validation notes](docs/install-and-drivers.md) for format limits and remaining installed-system work.

```sh
source .test-tools/env.sh
uv run --no-project python scripts/check_storage_host.py --quick
```

Omit `--quick` to inject interruptions throughout the hosted suites. Run the separate native storage suite to verify kernel/NVMe integration. The [tool bootstrap instructions](docs/install-and-drivers.md#reproducible-development-tools) prepare the pinned development tools.

The [local account authority](docs/local-accounts.md) implements first-administrator setup, Argon2id password verification, private homes, account administration and revocable authentication sessions. Its opt-in native test derives ring-3 task credentials from successful login. The [graphical setup and sign-in prototype](docs/graphical-sign-in.md) now runs through real keyboard input in QEMU, persists accounts across reboot and signs in different local users. The [authenticated desktop prototype](docs/desktop-sessions.md) launches a real ring-3 diagnostics app under that user, supports repeated launches and signs out after task cleanup. The [native USB input prototype](docs/native-usb-input.md) now drives USB typing and mouse clicks through xHCI with PS/2 disabled. The [File Explorer](docs/file-explorer.md) browses private home folders, previews text, creates files/folders, renames, copies and moves files and qualified folder trees within the signed-in user's home, streams copies with fixed memory, progress and cancellation and includes a private Recycle Bin with Restore and click-confirmed permanent deletion. A bounded read cache and native page reads now qualify the large-folder completion fixture; see the [performance measurements and cache rules](docs/storage-read-performance.md). The desktop now includes [local account settings](docs/account-settings.md) for changing the signed-in user's password and requiring a fresh sign-in. Administrators can use the [graphical account manager](docs/account-administration.md) to create users, reset passwords, change roles, enable/disable accounts and remove logins while retaining their home folders. The [sign-in account picker](docs/local-sign-in-picker.md) lets users choose an enabled local account while keeping password authentication and manual entry. The [Applications launcher](docs/application-launcher.md) opens from the taskbar or F1 and searches the implemented local applications. The [manual desktop lock](docs/desktop-lock.md) revokes the active session and requires the same local identity's password to resume. The [interactive desktop VM bundle](docs/desktop-vm-bundle.md) packages a bootable ISO, blank guarded disk, checksums and a persistent-state runner for testing setup and desktop workflows. General desktop applications and physical-hardware qualification remain subsequent integration work.

## License

Apache License 2.0. Upstream components retain their own licenses.


### Bootable ISO

Build both binaries using the commands above, then install [GNU xorriso](https://www.gnu.org/software/xorriso/) and [GNU Mtools](https://www.gnu.org/software/mtools/). The preview was built with xorriso 1.5.8.pl02 and Mtools 4.0.50.

```sh
uv run --no-project python scripts/build_iso.py
uv run --no-project python scripts/smoke_boot.py /path/to/OVMF_CODE_4M.fd /path/to/OVMF_VARS_4M.fd \
    --iso target/sysVoid-OS-preview-x86_64.iso
```

Use `--iso-usb` to test the same image as a virtual USB disk. The ISO is a developer preview for 64-bit UEFI with Secure Boot disabled. The [installer, local account, and driver roadmap](docs/install-and-drivers.md) tracks work needed for an installable system.
