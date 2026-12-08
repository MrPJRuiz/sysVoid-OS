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

## ChatGPT development integration (host-assisted, opt-in)

The boot kernel now emits a versioned SVDBG1 serial diagnostic stream with
boot entry, firmware handoff, memory, framebuffer, stack, timer, userspace
launch attempt and panic observations. Set SYSVOID_BUILD_SHA to the exact
40-character source commit at build time to include it. No user input,
credentials, physical addresses, file contents or unrestricted serial text
are included in the bridge report. Missing events do not establish failure.

On a supported Linux development host, capture COM1 output to a regular
file from QEMU (use -serial file:boot.log), or from a compatible external
serial adapter if the test computer exposes a real UART (115200 8N1;
verify physical signal compatibility). A second computer is needed for
physical boot capture; a USB boot stick itself is not a serial port.
Use a fresh capture starting before boot.

From the checked-out repository on the host:

    python3 scripts/sysvoid_chat.py report boot.log > diagnostics.json

Attach diagnostics.json to the existing ChatGPT conversation for debugging.
No internet connection or API key is needed for report mode.

Optionally, a separately enabled OpenAI API model can analyze the report:

    python3 scripts/sysvoid_chat.py ask boot.log --model YOUR_ENABLED_MODEL --question "Why did boot stop?"

Supply OPENAI_API_KEY through the host environment, not command-line
arguments or the guest ISO. The script displays the exact structured report
and question and requires typing SEND before its HTTPS request. API usage
is billed separately from ChatGPT subscriptions; this is not an existing
ChatGPT conversation or account sign-in. No network calls occur in report
mode. TLS verification is enabled, redirects and environment proxies are
disabled, store=false is requested, and the response is displayed as text.
No model-generated commands are executed, no server is exposed, and the
bridge has no control of the guest. Treat serial reports as untrusted
observations, not authenticated hardware evidence.

Offline regression:

    python3 scripts/check_sysvoid_chat.py

A native ChatGPT UI, network drivers, TCP/IP, TLS trust, authentication,
browser and scoped command interface are still outstanding. The USB image
remains read-only; do not embed credentials or grant remote shell access.
