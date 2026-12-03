# sysVoid OS

sysVoid OS is a from-scratch, open-source desktop operating system project for modern 64-bit PCs. The goal is a minimal desktop that works offline from first boot.

## Design goals

- Target x86-64 PCs with UEFI first. Build an original kernel and desktop shell.
- Use local accounts with no required sign-in to an online service, telemetry, or background cloud features. The system's only routine outbound traffic should be update checks. User-launched apps can go online when requested.
- Provide a desktop, app launcher, file explorer, and control panel. Follow the sysVoid OS desktop concept art as the visual direction.
- Bring Chromium to the platform as an upstream open-source application.
- Support UEFI Secure Boot for release images. Validate the signing and update chain before making hardware support claims.
- Explore Windows `.exe` compatibility as a long-term goal. Verify specific applications and games individually, including graphics API and anti-cheat constraints.

## Roadmap

1. **First boot** — Build an x86-64 UEFI image that boots in QEMU, hands off to the kernel, and prints a boot message to serial. Publish build and verification instructions.
2. **Kernel foundations** — Add memory management, interrupts, scheduling, userspace, and basic storage and input.
3. **Desktop preview** — Bring up graphics, a desktop shell, an app launcher, a file explorer, and local settings.
4. **Release foundations** — Validate signed boot, signed updates, and recovery on reference hardware. Establish a driver support matrix.
5. **Application compatibility** — Evaluate Chromium's platform requirements and test a small set of Windows apps before expanding to games.

## Status

Project setup. The first milestone is a bootable QEMU image. The implementation language is open pending a first-boot prototype.

## License

Apache License 2.0. Upstream components retain their own licenses.
