#!/usr/bin/env python3
"""Boot a verified sysVoid preview in an isolated Linux-host VM.

Optional Chromium opens on the HOST, not inside sysVoid. No guest network,
host drives, shell bridge, credentials, or remote control are exposed.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

from sysvoid_chat import read_log
from sysvoid_lab import ISO, classify, regular, verify_bundle

LIMIT = 128 * 1024 * 1024
URL = "https://chatgpt.com/"


def qemu_command(headless=False):
    return [
        "qemu-system-x86_64", "-machine", "q35,accel=tcg", "-m", "512M",
        "-drive", "if=pflash,format=raw,readonly=on,file=code.fd",
        "-drive", "if=pflash,format=raw,file=vars.fd",
        "-drive", "if=none,id=bootdisk,format=raw,file=boot.iso,readonly=on",
        "-device", "qemu-xhci,id=xhci",
        "-device", "usb-storage,bus=xhci.0,drive=bootdisk,bootindex=1",
        "-vga", "std", "-display", "none" if headless else "gtk",
        "-serial", "file:boot.log", "-monitor", "none", "-nic", "none",
        "-no-reboot",
    ]


def copy_verified(bundle, work, commit):
    report = verify_bundle(bundle, commit)
    with regular(Path(bundle) / ISO, LIMIT) as source, (work / "boot.iso").open("xb") as dest:
        copied = 0
        digest = hashlib.sha256()
        while chunk := source.read(65536):
            copied += len(chunk)
            if copied > LIMIT:
                raise ValueError("ISO exceeded copy limit")
            digest.update(chunk)
            dest.write(chunk)
        if digest.hexdigest() != report["sha256"]:
            raise ValueError("ISO changed after verification")
    return report


def open_host_browser():
    executable = shutil.which("chromium") or shutil.which("chromium-browser")
    if not executable:
        raise ValueError("Install Chromium on the Linux host first")
    # Use its normal security configuration and user profile.
    subprocess.Popen([executable, URL], start_new_session=True,
                     stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                     stderr=subprocess.DEVNULL)
    print("Opened ChatGPT in HOST Chromium; sign in there if needed.", flush=True)


def run(bundle, commit, headless=False, seconds=0, browser=False, output=None):
    if not 0 <= seconds <= 3600 or (headless and not seconds):
        raise ValueError("Headless mode requires 1–3600 seconds")
    if headless and browser:
        raise ValueError("Do not open a browser in headless mode")
    if os.geteuid() == 0:
        raise ValueError("Run the development lab as a normal, non-root user")
    executable = shutil.which("qemu-system-x86_64")
    if not executable:
        raise ValueError("Install qemu-system-x86 and ovmf on the Linux host")
    firmware = Path("/usr/share/OVMF")
    code = firmware / "OVMF_CODE_4M.fd"
    variables = firmware / "OVMF_VARS_4M.fd"
    if not code.is_file() or not variables.is_file():
        raise ValueError("Missing Ubuntu/Debian OVMF 4M firmware")
    # Temporary work directory is private and contains no real host drive.
    with tempfile.TemporaryDirectory(prefix="sysvoid-live-") as directory:
        work = Path(directory)
        report = copy_verified(Path(bundle), work, commit)
        shutil.copyfile(code, work / "code.fd")
        shutil.copyfile(variables, work / "vars.fd")
        cmd = qemu_command(headless)
        cmd[0] = executable
        log = work / "boot.log"
        print("Verified ISO:", report["sha256"], flush=True)
        print("Guest remains offline. Serial log:", log, flush=True)
        print("Close the VM or press Ctrl+C to finish and obtain diagnostics.", flush=True)
        with subprocess.Popen(cmd, cwd=work, stdin=subprocess.DEVNULL) as vm:
            try:
                if browser:
                    open_host_browser()
                deadline = time.monotonic() + seconds if seconds else None
                while vm.poll() is None:
                    if deadline is not None and time.monotonic() >= deadline:
                        break
                    if log.exists() and log.stat().st_size > 2*1024*1024:
                        raise ValueError("Guest log exceeded capture limit")
                    if headless and log.exists():
                        try:
                            if classify(read_log(log), commit)["status"] == "boot-milestones-observed":
                                break
                        except ValueError:
                            pass
                    time.sleep(0.1)
            except KeyboardInterrupt:
                pass
            finally:
                if vm.poll() is None:
                    vm.terminate()
                    try:
                        vm.wait(timeout=5)
                    except subprocess.TimeoutExpired:
                        vm.kill()
                        vm.wait(timeout=5)
        result = classify(read_log(log), commit)
        result["environment"] = "isolated host QEMU, not physical hardware"
        result["browser"] = "host Chromium only" if browser else "not requested"
        if output is not None:
            # Never overwrite an existing diagnostic file.
            fd = os.open(output, os.O_WRONLY|os.O_CREAT|os.O_EXCL|os.O_NOFOLLOW, 0o600)
            with os.fdopen(fd, "w") as stream:
                json.dump(result, stream, indent=2)
                stream.write("\n")
        print(json.dumps(result, indent=2))
        return 0 if result["status"] == "boot-milestones-observed" else 2


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bundle", type=Path)
    parser.add_argument("--commit", required=True)
    parser.add_argument("--headless", action="store_true")
    parser.add_argument("--seconds", type=int, default=0)
    parser.add_argument("--open-chatgpt", action="store_true")
    parser.add_argument("--report", type=Path)
    args = parser.parse_args()
    try:
        return run(args.bundle, args.commit, args.headless, args.seconds,
                   args.open_chatgpt, args.report)
    except (ValueError, OSError, subprocess.SubprocessError) as e:
        print("Lab failed:", str(e), file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
