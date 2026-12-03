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
KERNEL = b"sysVoid: kernel entered after ExitBootServices"
EXCEPTIONS = b"sysVoid: CPU exception table installed"
INVALID_OPCODE = re.compile(rb"sysVoid: CPU exception vector=0x0000000000000006 error=0x0000000000000000 rip=0x([0-9a-f]{16})\r\n")
MEMORY = b"sysVoid: verified 4096-byte physical frame"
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


def smoke(qemu: str, code: Path, variables: Path, image: Path, expect_fault: bool) -> None:
    with tempfile.TemporaryDirectory(prefix="sysvoid-") as directory:
        work = Path(directory)
        boot = work / "esp" / "EFI" / "BOOT"
        boot.mkdir(parents=True)
        shutil.copyfile(image, boot / "BOOTX64.EFI")
        shutil.copyfile(code, work / "code.fd")
        shutil.copyfile(variables, work / "vars.fd")
        log = work / "serial.log"

        command = [
            qemu, "-machine", "q35,accel=tcg", "-m", "256M",
            "-drive", "if=pflash,format=raw,readonly=on,file=code.fd",
            "-drive", "if=pflash,format=raw,file=vars.fd",
            "-drive", "format=raw,file=fat:rw:esp",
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
                    fault = INVALID_OPCODE.search(output)
                    fault_seen = fault is not None and int(fault[1], 16) != 0
                    if all(marker in output for marker in (KERNEL, EXCEPTIONS, MEMORY, GRAPHICS)) and (
                        fault_seen if expect_fault else b"sysVoid: CPU exception vector=" not in output
                    ):
                        verify_display(process, work / "screen.ppm")
                        if fault_seen:
                            print("PASS: invalid-opcode handler reported the faulting instruction")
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
    parser.add_argument("--expect-fault", action="store_true", help="Verify the exception-self-test build")
    args = parser.parse_args()
    executable = shutil.which(args.qemu)
    if executable is None:
        parser.error(f"QEMU executable not found: {args.qemu}")
    smoke(str(Path(executable).resolve()), args.code, args.vars, args.image, args.expect_fault)


if __name__ == "__main__":
    main()
