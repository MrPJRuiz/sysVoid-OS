#!/usr/bin/env python3
"""Boot the release image in QEMU and check the post-handoff serial markers and graphics."""

import argparse
import hashlib
import json
import re
import shutil
import struct
import subprocess
import tempfile
import time
import uuid
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
NVME_READ = b"sysVoid: native NVMe verified GPT and all 1024 bytes of SYSVOID.TXT from FAT32"
NVME_FAT_ERROR = b"sysVoid: NVMe probe failed: FAT32 file chain is longer than its declared size"
NVME_GPT_ERROR = b"sysVoid: NVMe probe failed: GPT partition array checksum mismatch"
PCI_DISPLAY = b"sysVoid: PCI display vendor="
PCI_STORAGE = b"sysVoid: PCI storage vendor="
KERNEL = b"sysVoid: kernel entered after ExitBootServices"
EXCEPTIONS = b"sysVoid: CPU exception table installed"
INVALID_OPCODE = re.compile(rb"sysVoid: CPU exception vector=0x0000000000000006 error=0x0000000000000000 rip=0x([0-9a-f]{16})\r\n")
MEMORY = b"sysVoid: verified 4096-byte physical frame"
TIMER = b"sysVoid: verified three local APIC timer interrupts"
ELF_VALIDATED = b"sysVoid: validated external x86-64 ELF"
ELF_REJECTED = b"sysVoid: rejected boot executable ELF"
ELF_MISSING = b"sysVoid: could not read boot executable (UEFI status 0x800000000000000e)"
PAGING = b"sysVoid: switched to kernel-owned page-table roots for two tasks"
TASK_EVENTS = re.compile(
    rb"sysVoid: task 0x000000000000000([12]) (yielded|preempted|exited with status=0x[0-9a-f]{16})\r\n"
)
COMPLETED_TASKS = b"sysVoid: completed two cooperative ring-3 tasks with reclaimed frames\r\n"
USER_PAGE_FAULT = re.compile(
    rb"sysVoid: CPU exception vector=0x000000000000000e error=0x0000000000000005 "
    rb"rip=0x([0-9a-f]{16}) cr2=0x([0-9a-f]{16})\r\n"
)
GRAPHICS = b"sysVoid: painted GOP framebuffer"


def verify_display(process: subprocess.Popen, screenshot: Path) -> None:
    commands = [
        {"execute": "qmp_capabilities"},
        {"execute": "screendump", "arguments": {"filename": screenshot.name}},
        {"execute": "quit"},
    ]
    requests = "\n".join(map(json.dumps, commands)).encode() + b"\n"
    output, _ = process.communicate(input=requests, timeout=10)
    responses = [json.loads(line) for line in output.splitlines()]
    if any("error" in response for response in responses) or not screenshot.exists():
        raise SystemExit(f"QEMU display capture failed: {responses}")

    with screenshot.open("rb") as ppm:
        if ppm.readline().strip() != b"P6":
            raise SystemExit("QEMU screenshot is not a binary PPM")
        width, height = map(int, ppm.readline().split())
        if width < 1920 or height < 1080:
            raise SystemExit(f"QEMU framebuffer is below 1920x1080: {width}x{height}")
        if ppm.readline().strip() != b"255":
            raise SystemExit("QEMU screenshot is not 8-bit RGB")
        pixels = ppm.read()

    # Hash the centered 1080p region so higher-resolution modes are valid too.
    left = (width - 1920) // 2
    top = (height - 1080) // 2
    splash = hashlib.sha256()
    for y in range(top, top + 1080):
        start = (y * width + left) * 3
        splash.update(pixels[start:start + 1920 * 3])
    if splash.hexdigest() != "845195650a4ca2fc6849028ea5ab63590f0459c1dc556a9859fa798365ff3342":
        raise SystemExit("QEMU screenshot did not match the embedded boot splash")
    print(f"PASS: x86-64 UEFI handoff, 4 KiB frame readback, and {width}x{height} GOP boot graphic")


def boot_outcome(output: bytes, mode: str) -> str | None:
    if mode == "exception":
        fault = INVALID_OPCODE.search(output)
        if fault and int(fault[1], 16) != 0:
            return "invalid-opcode handler reported the faulting instruction"
    elif mode == "nvme-fat-error":
        if NVME_FAT_ERROR in output and NVME_READ not in output:
            return "native FAT32 reader rejected a cyclic file cluster chain"
    elif mode == "nvme-gpt-error":
        if NVME_GPT_ERROR in output and NVME_READ not in output:
            return "native NVMe read rejected a GPT partition array with a bad checksum"
    elif mode in ("rejected", "missing"):
        marker = ELF_REJECTED if mode == "rejected" else ELF_MISSING
        if marker in output and ELF_VALIDATED not in output and PAGING not in output:
            return "boot executable was rejected before userspace entry"
    elif mode == "isolation":
        fault = USER_PAGE_FAULT.search(output)
        if ELF_VALIDATED in output and PAGING in output and fault and int(fault[1], 16) and int(fault[2], 16):
            return "ring 3 was denied access to a supervisor page"
    elif (
        ELF_VALIDATED in output and PAGING in output and COMPLETED_TASKS in output
        and b"sysVoid: CPU exception vector=" not in output
    ):
        events = TASK_EVENTS.findall(output)
        exits = {
            b"1": b"exited with status=0x000000000000002a",
            b"2": b"exited with status=0x0000000000000007",
        }
        if all(
            [event for task, event in events if task == number and event != b"preempted"]
            == [b"yielded", status]
            for number, status in exits.items()
        ):
            if mode == "preemption":
                forced = (b"1", b"preempted")
                if forced in events and events.index(forced) < events.index((b"2", b"yielded")) < events.index((b"1", b"yielded")):
                    return "timer preempted a busy ring-3 task and another task ran before it yielded"
            elif mode == "nvme":
                if NVME_READ in output:
                    return "native NVMe verified GPT and read all 1024 bytes of a fragmented FAT32 file"
            else:
                return "two ring-3 tasks yielded, resumed, exited with statuses 42 and 7, and reclaimed frames"
    return None


def make_nvme_fixture(path: Path, mode: str) -> None:
    block_size = 512
    blocks = 73_728
    esp_start = 2048
    esp_sectors = 70_000
    table = bytearray(128 * 128)
    struct.pack_into(
        "<16s16sQQQ", table, 0, uuid.UUID("c12a7328-f81f-11d2-ba4b-00a0c93ec93b").bytes_le,
        uuid.UUID(int=2).bytes_le, esp_start, esp_start + esp_sectors - 1, 0,
    )
    table_crc = zlib.crc32(table)
    table_blocks = len(table) // block_size
    backup = blocks - 1

    def header(address: int, alternate: int, entries: int) -> bytes:
        value = bytearray(block_size)
        struct.pack_into(
            "<8sIIIIQQQQ16sQIII", value, 0, b"EFI PART", 0x10000, 92, 0, 0,
            address, alternate, 2 + table_blocks, backup - table_blocks - 1,
            uuid.UUID(int=1).bytes_le, entries, 128, 128, table_crc,
        )
        struct.pack_into("<I", value, 16, zlib.crc32(value[:92]))
        return value

    mbr = bytearray(block_size)
    struct.pack_into("<B3sB3sII", mbr, 446, 0, b"\0\x02\0", 0xEE, b"\xff" * 3, 1, backup)
    mbr[510:] = b"\x55\xaa"
    with path.open("wb") as disk:
        disk.truncate(blocks * block_size)
        disk.write(mbr)
        disk.write(header(1, backup, 2))
        primary = bytearray(table)
        if mode == "nvme-gpt-error":
            primary[56] ^= 1
        disk.write(primary)
        make_fat32_fixture(disk, esp_start, esp_sectors, mode == "nvme-fat-error")
        disk.seek((backup - table_blocks) * block_size)
        disk.write(primary)
        disk.write(header(backup, 1, backup - table_blocks))


def make_fat32_fixture(disk, start: int, sectors: int, cyclic: bool) -> None:
    block_size = 512
    reserved = 32
    fat_sectors = 550
    data = start + reserved + 2 * fat_sectors

    def write_sector(lba: int, content: bytes) -> None:
        disk.seek(lba * block_size)
        disk.write(content)

    boot = bytearray(block_size)
    boot[:11] = b"\xeb\x58\x90SYSVOID "
    struct.pack_into("<HBHBHHBHHHII", boot, 11, block_size, 1, reserved, 2, 0, 0, 0xF8, 0, 63, 255, start, sectors)
    struct.pack_into("<IHHIHH", boot, 36, fat_sectors, 0, 0, 2, 1, 6)
    struct.pack_into("<BBBI11s8s", boot, 64, 0x80, 0, 0x29, 1, b"SYSVOIDTEST", b"FAT32   ")
    boot[510:] = b"\x55\xaa"
    write_sector(start, boot)
    write_sector(start + 6, boot)

    fsinfo = bytearray(block_size)
    struct.pack_into("<I", fsinfo, 0, 0x41615252)
    struct.pack_into("<IIII", fsinfo, 484, 0x61417272, 0xFFFFFFFF, 0xFFFFFFFF, 0xAA550000)
    write_sector(start + 1, fsinfo)
    write_sector(start + 7, fsinfo)

    fat = bytearray(block_size)
    # Root spans clusters 2 and 6. The file spans noncontiguous clusters 3 and 5.
    struct.pack_into("<7I", fat, 0, 0x0FFFFFF8, 0x0FFFFFFF, 6, 5, 0,
                     3 if cyclic else 0x0FFFFFFF, 0x0FFFFFFF)
    write_sector(start + reserved, fat)
    write_sector(start + reserved + fat_sectors, fat)

    first_root = bytearray(block_size)
    first_root[::32] = b"\xe5" * (block_size // 32)
    write_sector(data, first_root)
    entry = bytearray(block_size)
    entry[:11] = b"SYSVOID TXT"
    entry[11] = 0x20
    struct.pack_into("<HI", entry, 26, 3, 1024)
    write_sector(data + 4, entry)
    for index, cluster in enumerate((3, 5)):
        content = bytes(((offset * 37) & 0xff) ^ index ^ 0xA5 for offset in range(block_size))
        write_sector(data + cluster - 2, content)


def smoke(
    qemu: str, code: Path, variables: Path, image: Path, program: Path, mode: str,
    iso: Path | None = None, iso_usb: bool = False,
) -> None:
    with tempfile.TemporaryDirectory(prefix="sysvoid-") as directory:
        work = Path(directory)
        if iso is not None:
            shutil.copyfile(iso, work / "boot.iso")
            if iso_usb:
                boot_media = [
                    "-drive", "if=none,id=bootdisk,format=raw,file=boot.iso",
                    "-device", "qemu-xhci,id=xhci",
                    "-device", "usb-storage,bus=xhci.0,drive=bootdisk,bootindex=1",
                ]
            else:
                boot_media = ["-cdrom", "boot.iso", "-boot", "order=d"]
        else:
            boot = work / "esp" / "EFI" / "BOOT"
            boot.mkdir(parents=True)
            shutil.copyfile(image, boot / "BOOTX64.EFI")
            if mode not in ("exception", "missing"):
                executable = boot.parent / "SYSVOID" / "BOOTCHK.ELF"
                executable.parent.mkdir()
                shutil.copyfile(program, executable)
            boot_media = ["-drive", "format=raw,file=fat:rw:esp"]
        nvme_media = []
        if mode in ("nvme", "nvme-gpt-error", "nvme-fat-error"):
            make_nvme_fixture(work / "nvme.img", mode)
            nvme_media = [
                "-drive", "if=none,id=nvme-disk,format=raw,readonly=on,file=nvme.img",
                "-device", "nvme,drive=nvme-disk,serial=sysvoid-test",
            ]
        shutil.copyfile(code, work / "code.fd")
        shutil.copyfile(variables, work / "vars.fd")
        log = work / "serial.log"

        command = [
            qemu, "-machine", "q35,accel=tcg", "-m", "256M",
            "-drive", "if=pflash,format=raw,readonly=on,file=code.fd",
            "-drive", "if=pflash,format=raw,file=vars.fd",
            *boot_media,
            *nvme_media,
            "-vga", "std", "-display", "none",
            "-serial", "file:serial.log", "-monitor", "none", "-qmp", "stdio",
            "-nic", "none", "-no-reboot",
        ]
        with subprocess.Popen(
            command, cwd=work, stdin=subprocess.PIPE, stdout=subprocess.PIPE
        ) as process:
            try:
                deadline = time.monotonic() + 60
                output = b""
                while time.monotonic() < deadline:
                    if log.exists():
                        output = log.read_bytes()
                    outcome = boot_outcome(output, mode)
                    markers = (KERNEL, EXCEPTIONS, MEMORY, GRAPHICS, PCI_DISPLAY, PCI_STORAGE)
                    if mode not in ("nvme-gpt-error", "nvme-fat-error"):
                        markers += (TIMER,)
                    if outcome and all(marker in output for marker in markers):
                        verify_display(process, work / "screen.ppm")
                        if mode not in ("nvme-gpt-error", "nvme-fat-error"):
                            print("PASS: three local APIC timer interrupts and PCI display/storage inventory")
                        print(f"PASS: {outcome}")
                        return
                    if process.poll() is not None:
                        break
                    time.sleep(0.1)
                raise SystemExit("Boot smoke test failed. Serial output:\n" + output.decode(errors="replace"))
            finally:
                if process.poll() is None:
                    process.terminate()
                    try:
                        process.wait(timeout=5)
                    except subprocess.TimeoutExpired:
                        process.kill()
                        process.wait()


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("code", type=Path, help="Path to unsigned-boot OVMF code")
    parser.add_argument("vars", type=Path, help="Path to matching blank OVMF variable store")
    parser.add_argument("--qemu", default="qemu-system-x86_64")
    parser.add_argument(
        "--image",
        type=Path,
        default=ROOT / "target/x86_64-unknown-uefi/release/sysvoid.efi",
    )
    parser.add_argument(
        "--program",
        type=Path,
        default=ROOT / "target/x86_64-unknown-none/release/boot-check",
        help="Standalone ELF to stage alongside the EFI image",
    )
    parser.add_argument("--iso", type=Path, help="Boot a packaged ISO instead of staging files")
    parser.add_argument("--iso-usb", action="store_true", help="Attach the ISO as a USB disk")
    expectation = parser.add_mutually_exclusive_group()
    expectation.add_argument("--expect-fault", dest="mode", action="store_const", const="exception",
                             help="Verify the exception-self-test build")
    expectation.add_argument("--expect-isolation-fault", dest="mode", action="store_const",
                             const="isolation", help="Verify the user-isolation-self-test build")
    expectation.add_argument("--expect-rejected-elf", dest="mode", action="store_const",
                             const="rejected", help="Verify that the supplied ELF is rejected")
    expectation.add_argument("--expect-missing-elf", dest="mode", action="store_const",
                             const="missing", help="Verify boot behavior without an ELF")
    expectation.add_argument("--expect-preemption", dest="mode", action="store_const",
                             const="preemption", help="Verify the preemption-self-test build")
    expectation.add_argument("--expect-nvme", dest="mode", action="store_const", const="nvme",
                             help="Verify a native read from a disposable emulated NVMe disk")
    expectation.add_argument("--expect-nvme-gpt-error", dest="mode", action="store_const",
                             const="nvme-gpt-error", help="Verify rejection of a corrupt GPT")
    expectation.add_argument("--expect-nvme-fat-error", dest="mode", action="store_const",
                             const="nvme-fat-error", help="Verify rejection of a cyclic FAT32 chain")
    parser.set_defaults(mode="normal")
    args = parser.parse_args()
    if args.iso_usb and args.iso is None:
        parser.error("--iso-usb requires --iso")
    executable = shutil.which(args.qemu)
    if executable is None:
        parser.error(f"QEMU executable not found: {args.qemu}")
    smoke(str(Path(executable).resolve()), args.code, args.vars, args.image, args.program, args.mode, args.iso, args.iso_usb)


if __name__ == "__main__":
    main()
