#!/usr/bin/env python3
"""Boot the release image in QEMU and check the post-handoff serial markers and graphics."""

import argparse
import hashlib
import json
import re
import shutil
import subprocess
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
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
            else:
                return "two ring-3 tasks yielded, resumed, exited with statuses 42 and 7, and reclaimed frames"
    return None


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
        shutil.copyfile(code, work / "code.fd")
        shutil.copyfile(variables, work / "vars.fd")
        log = work / "serial.log"

        command = [
            qemu, "-machine", "q35,accel=tcg", "-m", "256M",
            "-drive", "if=pflash,format=raw,readonly=on,file=code.fd",
            "-drive", "if=pflash,format=raw,file=vars.fd",
            *boot_media,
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
                    if outcome and all(
                        marker in output for marker in (KERNEL, EXCEPTIONS, MEMORY, GRAPHICS, TIMER, PCI_DISPLAY, PCI_STORAGE)
                    ):
                        verify_display(process, work / "screen.ppm")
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
