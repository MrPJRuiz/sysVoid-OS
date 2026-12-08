# sysVoid OS read-only USB preview

This is a boot diagnostics image for x86-64 UEFI. It is not the interactive
desktop bundle, installer, or a supported daily-use OS. The default kernel
has no storage-writing feature enabled. Physical boot has not been qualified.
The ISO is published by CI only after its QEMU USB boot test passes.

Write the ISO to an expendable USB stick as a raw disk image (not as a
regular file). This erases that stick. Verify its SHA256SUMS first. Disconnect
other removable disks and confirm the destination. For the first physical
boot, preferably use a spare PC with internal drives disconnected or disabled.
Use the firmware's one-time UEFI boot menu. The image is unsigned and needs
Secure Boot disabled; avoid changing security settings on a production PC.
Save any disk-encryption recovery key before changing firmware settings.

The expected result is a firmware framebuffer boot graphic (minimum 1080p)
and kernel/userspace diagnostics. The preview may halt after diagnostics.
Record the computer model, CPU, GPU, firmware version and a photo of any
displayed error. COM1 serial capture is optional if the hardware exposes it.
Do not use this build to install or format a disk.

## ChatGPT development integration

There is no supported native ChatGPT executable for sysVoid. The current OS
has no production network stack, TLS trust store or browser. Do not include
credentials or a nonfunctional ChatGPT shortcut in this image.

Development integration should use an opt-in, read-only diagnostic exporter
first (boot logs, hardware IDs and build identifier), followed by an explicitly
enabled network client and authenticated HTTPS. A future Chromium port can
open chatgpt.com for the user's existing chats; a separate debugging bridge
requires scoped, revocable permissions, command review, no automatic uploads,
and a supported authentication flow. Keep network use disabled by default
and do not put API keys in source control or distributable media.
