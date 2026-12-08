# sysVoid OS — dedicated NVMe diagnostic deployment kit

**Experimental only.** This is an unsigned diagnostic kernel, not a desktop
release, production installer, or browser. Do not apply until the exact
build's installed-NVMe test has passed and you have backed up all important
data. No real NVMe or physical firmware has been qualified.

The target is the dedicated second NVMe. Windows must be physically
disconnected or disabled in firmware before any installation write.
The target must have no partitions or signatures, and the first and last
MiB must be blank. The utility does not clear old partitions or data.

1. From the gaming PC, boot a trusted Linux live USB in UEFI mode, with
   Windows and every other internal drive disconnected. Use a separate
   removable device for this authenticated GitHub artifact. Keep the
   Windows BitLocker recovery key available before firmware changes.
2. Check the exact 40-character source commit against the Actions run.
   Install the live environment's mtools, e2fsprogs and efibootmgr packages
   if missing. Open a terminal in the extracted kit.
3. Inspect the NVMe without modifying anything:
       lsblk -d -o PATH,MODEL,SERIAL,SIZE,TRAN,LOG-SEC
       ls -l /dev/disk/by-id/nvme-*
4. Plan only (replace the three placeholders with the inspected values):
       python3 install_physical_preview.py --bundle . --commit EXACT_COMMIT --target /dev/disk/by-id/nvme-EXACT_ID --serial EXACT_SERIAL
   Verify the displayed model, serial and capacity. A plan checks component
   hashes, but does not guarantee a physical write will succeed.
5. Only after qualification and verifying the plan, the same command with
   sudo and --apply requests explicit local confirmation. It writes GPT,
   FAT32 ESP, and a 32 MiB development ext4 root, then reads back the written
   ranges. It does not write UEFI variables. Record the returned ESP GUID.
6. Shut down. With the Windows drive still disconnected, try the dedicated
   NVMe's UEFI boot option using the motherboard's one-time boot menu.
   The EFI fallback path is present. This first boot is diagnostic only.
   No writable kernel root, full desktop, or Chromium is included.
7. Shut down, reconnect Windows, and verify that Windows still boots.
   If desired, the separate register_sysvoid_boot.py --esp-guid GUID tool
   previews a boot entry append. Its --apply path is experimental and
   requires root and explicit confirmation. It preserves existing options
   and boot priority; do not use it until physical firmware qualification.
   No changes to Windows boot files are needed.

The SHA256 manifest detects accidental corruption, not authenticity.
Download only from the intended authenticated GitHub Actions run.
If any error occurs, stop; do not clear disk signatures or retry blindly.
The raw USB ISO remains a safer non-installing first hardware test.
