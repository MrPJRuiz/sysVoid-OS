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

## Physical hardware development loop

Use a dedicated test PC with internal disks disconnected, plus an independent
Linux lab controller (Jarvis or another PC) that remains online when the test
machine reboots or crashes. Do not turn the public source repository into a
privileged self-hosted Actions runner: untrusted PRs must never execute on
the physical lab controller. The current helper runs locally under the owner.

1. Review and push a candidate to dev/physical-usb-preview. In GitHub Actions,
   require the exact commit's USB qualification to succeed and download its
   artifact. Check the commit on the Actions run page; use the trusted artifact,
   not an arbitrary mirror. Keep the previous working media as recovery.
2. Extract into a fresh directory. From that directory run:

       python3 sysvoid_lab.py verify . --commit EXACT_40_CHARACTER_COMMIT

   The helper verifies the ISO SHA256SUMS and SOURCE.txt; neither is a signature.
   A mismatch refuses the candidate. The artifact also records QEMU and OVMF
   versions and a separate QEMU diagnostic report.
3. With the test PC powered off, use an explicitly selected expendable USB
   drive to write the verified ISO. The helper never writes to block devices.
   If the machine supports a real compatible UART, attach an appropriate
   serial adapter to the controller and choose its stable Linux path from
   /dev/serial/by-id/. Do not connect incompatible TTL/RS-232 signals.
4. Start a fresh private serial capture before boot:

       python3 sysvoid_lab.py capture /dev/serial/by-id/YOUR_ADAPTER boot.log --seconds 90

   Boot the test PC from the candidate USB. Capture restores the serial
   configuration, sends no bytes to the guest, and refuses overwrite.
5. Classify the capture against the same source commit:

       python3 sysvoid_lab.py result boot.log --commit EXACT_40_CHARACTER_COMMIT > result.json

   A wrong build, explicit failure or incomplete report returns nonzero.
   Share result.json in the existing development conversation; this contains
   the allowlisted report, not the original raw log. Retain raw logs privately.
   Record the test machine's GPU/CPU model separately and label results as
   physical observations, not verified GPU acceleration.
6. Review fixes, push the next candidate and repeat. The current preview
   cannot apply updates from inside the guest. It also cannot provide an
   authenticated remote command channel.

For unattended physical iteration, the controller needs a dedicated KVM or
BMC with independently tested remote power, boot selection and virtual media
or a separate USB media emulator, with the previous boot image available for
rollback. Prefer local-only access or an authenticated private network.
Do not expose a remote shell or power interface to the public internet.
Provision a private lab control plane with owner-approved exact-commit
requests, bounded test commands, least-privilege credentials and an explicit
stop/recovery path before automating reboot or media replacement. Those
components are not implemented or connected here. A ChatGPT account alone
does not provide machine control.

Run offline helper tests with:

    python3 scripts/check_sysvoid_lab.py

A passing synthetic test is not a physical qualification. No test PC,
remote media controller, or live ChatGPT connection has been configured.


## Faster development lab while native networking is unfinished

On the Jarvis Ubuntu host, install QEMU, OVMF and Chromium through the
distribution's supported package mechanism. Extract the latest verified
USB preview bundle in a normal user account. Run from that directory:

    python3 run_live_lab.py . --commit "$(cat SOURCE.txt)" --open-chatgpt --report boot-report.json

Check SOURCE.txt against the selected authenticated GitHub build first.
The launcher checks the ISO checksum, makes a private verified copy,
boots it as a read-only USB device in QEMU, and opens ChatGPT in HOST
Chromium if explicitly requested. Use the regular browser sign-in.
The guest remains offline, has no access to the host's drives or browser
profile, and has no remote command bridge. The launcher provides a boot
diagnostic report when the VM closes. Share this report in the current
development conversation. This is an interim host-assisted lab, not
Chromium running on sysVoid or a native ChatGPT integration, and does
not establish remote control of the guest.

For an automated bounded smoke check without a browser:

    python3 run_live_lab.py . --commit "$(cat SOURCE.txt)" --headless --seconds 45

Do not run the launcher as root. Use a trusted build. No actual disk
installation, real NIC activation, or physical hardware attestation is
performed. A native browser still requires secure network transport,
a supported platform ABI, GUI and sandbox support.

## Dedicated NVMe installation priority

Requested physical deployment: Windows stays on the original NVMe;
sysVoid targets the other 1 TB NVMe. Development order is dedicated-drive
installer, independent dual boot, Chromium port, then networking.
The host-only build_install_disk.py creates a new regular GPT fixture file,
never writes a block device, and refuses overwrite. It creates distinct
disk and partition GUIDs, primary/backup GPT and protective MBR, a 64 MiB
FAT32 ESP with BOOTX64.EFI and a dedicated SYSVOID.EFI loader path, and a
reserved unformatted root partition. CI validates the table independently
using sgdisk and boots the resulting fixture from emulated NVMe with a
second writable decoy whose entire contents must remain unchanged.
This qualifies boot media layout only; it is not a physical installer or
persistent OS root. A real installer must identify the target by verified
hardware identity and capacity, preserve Windows disks, require explicit
confirmation, initialize a persistent root, verify writes, register an
independent firmware boot entry, and boot repeatedly on the actual PC.
No VM deployment is requested; QEMU is used solely for automated tests.
No firmware boot-order changes or physical disk writes have occurred.
Reference: https://uefi.org/specs/UEFI/2.11/05_GUID_Partition_Table_Format.html

### Experimental physical deployment and dual-boot preparation

Run 48091942637 passed the independent GPT disk fixture boot and writable
second-disk preservation test. Its unrelated optional firmware DHCP gate
failed. The image builder now initializes a 32 MiB ext4 development root
and accepts exact 512-byte-aligned NVMe capacities, including non-MiB-aligned
1 TB sizes. Root growth and kernel mounting are not implemented by this
preview. The install_physical_preview.py utility is an experimental Linux
live-USB deployment path, not an installer running inside sysVoid. It plans
by default and requires the Windows drive and all other internal drives to
be physically disconnected, exact NVMe identity, blank partition boundaries,
no mounted filesystems, no partitions or holders, an exclusive device open,
and explicit local confirmation before any write. It stages the image on
separate media, copies bounded GPT/ESP/root ranges and verifies readback.
It does not erase all old data, write user files, or modify EFI variables.
Do not use on physical hardware until separately qualified; no real disk
has been written. Recovery from interrupted installation remains manual.

The optional register_sysvoid_boot.py tool uses efibootmgr create-only and
then appends the new option to the existing BootOrder, checks the sysVoid
ESP partition GUID and loader path, refuses an existing sysVoid option,
and verifies all old entries and BootNext remain unchanged. It plans by
default. Its firmware modification path is not yet qualified; no physical
firmware variables have been changed. The EFI load option encoder and
firmware verification logic have separate unit tests. The existing Windows
Boot Manager remains first if it was first originally. Actual Windows boot
and motherboard F11 behavior require physical qualification.

Chromium preparation: scripts/audit_chromium.rs compiles the same PE image
and import parser used by sysVoid into a hosted read-only inspection tool.
It does not download, install or run Chromium. It reports actual structural
admission failures for locally supplied official x64 Chromium EXE/DLL files.
See docs/chromium-port.md. Networking remains deferred as requested.
