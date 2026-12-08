"""Host-side sysVoid physical test lab. No disk writes, remote shell or network calls.

Run from a supported Linux host, not inside sysVoid. Boot verified media manually
or use a separately configured, owner-controlled KVM. Serial observations are not
cryptographic hardware attestation.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import select
import stat
import sys
import termios
import time
import tty

from sysvoid_chat import MAX_LOG, read_log

ISO = "sysVoid-OS-preview-x86_64.iso"
REQUIRED = frozenset(("boot_started", "kernel_entered", "memory_verified",
                     "firmware_display", "stack_verified", "timer_verified",
                     "userspace_launch_attempted"))
NEGATIVE = frozenset(("kernel_panic", "firmware_handoff_failed", "display_unavailable",
                      "timer_unavailable", "boot_executable_unavailable"))


def expected_sha(value):
    if not re.fullmatch(r"[0-9a-f]{40}", value):
        raise ValueError("Supply the exact 40-character GitHub source commit.")
    return value


def regular(path, limit):
    path = Path(path)
    if path.is_symlink():
        raise ValueError("Refusing symlinked bundle file")
    fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    try:
        info = os.fstat(fd)
        if not stat.S_ISREG(info.st_mode) or info.st_size > limit:
            raise ValueError("Invalid or oversized bundle file")
        return os.fdopen(fd, "rb")
    except BaseException:
        os.close(fd)
        raise


def small(path):
    with regular(path, 4096) as stream:
        data = stream.read(4097)
        if len(data) > 4096:
            raise ValueError("Manifest too large")
        return data.decode("ascii").strip()


def verify_bundle(directory, commit):
    directory = Path(directory)
    commit = expected_sha(commit)
    if directory.is_symlink() or not directory.is_dir():
        raise ValueError("Select the extracted GitHub artifact directory")
    if small(directory / "SOURCE.txt") != commit:
        raise ValueError("Artifact source does not match the selected commit")
    checksum = small(directory / "SHA256SUMS")
    match = re.fullmatch(r"([0-9a-f]{64})  " + re.escape(ISO), checksum)
    if not match:
        raise ValueError("Unexpected ISO checksum manifest")
    with regular(directory / ISO, 128 * 1024 * 1024) as stream:
        actual = hashlib.file_digest(stream, "sha256").hexdigest()
    if actual != match[1]:
        raise ValueError("ISO digest mismatch")
    return {"commit": commit, "iso": ISO, "sha256": actual,
            "limits": "Integrity against manifest only; use the authenticated GitHub artifact source."}


def classify(report, commit):
    commit = expected_sha(commit)
    if report["build"] != commit:
        status = "wrong-or-unknown-build"
    elif NEGATIVE.intersection(report["observed_events"]):
        status = "boot-failure-observed"
    elif REQUIRED.issubset(report["observed_events"]):
        status = "boot-milestones-observed"
    else:
        status = "incomplete-observation"
    return {"schema": "sysvoid.lab-result.v1", "expected_commit": commit,
            "status": status, "missing_events": sorted(REQUIRED.difference(report["observed_events"])),
            "failure_events": sorted(NEGATIVE.intersection(report["observed_events"])),
            "diagnostics": report,
            "limits": "Serial observations only; not proof of boot completion, GPU acceleration, or physical provenance."}


def capture(device, output, seconds):
    if not 1 <= seconds <= 300:
        raise ValueError("Capture duration must be 1–300 seconds")
    device = Path(device)
    if not str(device).startswith("/dev/serial/by-id/"):
        raise ValueError("Choose a stable /dev/serial/by-id/ adapter path")
    resolved = device.resolve(strict=True)
    if not re.fullmatch(r"/dev/tty(?:USB|ACM)[0-9]+", str(resolved)):
        raise ValueError("Not a supported external USB serial adapter")
    fd = os.open(resolved, os.O_RDONLY | os.O_NOCTTY | os.O_NONBLOCK | os.O_NOFOLLOW)
    old = None
    try:
        if not stat.S_ISCHR(os.fstat(fd).st_mode) or not os.isatty(fd):
            raise ValueError("Not a serial TTY")
        old = termios.tcgetattr(fd)
        tty.setraw(fd)
        settings = termios.tcgetattr(fd)
        settings[4] = settings[5] = termios.B115200
        settings[2] &= ~(termios.PARENB | termios.CSTOPB | getattr(termios, "CRTSCTS", 0) | termios.CSIZE)
        settings[2] |= termios.CS8 | termios.CLOCAL | termios.CREAD
        termios.tcsetattr(fd, termios.TCSANOW, settings)
        # Exclusive creation, private mode, no overwrite or implicit directory creation.
        with os.fdopen(os.open(output, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600), "wb") as out:
            print("Capture active: boot the dedicated test PC now.", file=sys.stderr, flush=True)
            end = time.monotonic() + seconds
            total = 0
            while (remaining := end - time.monotonic()) > 0:
                ready, _, _ = select.select([fd], [], [], min(remaining, 1))
                if not ready:
                    continue
                try:
                    chunk = os.read(fd, min(4096, MAX_LOG - total + 1))
                except BlockingIOError:
                    continue
                if not chunk:
                    raise ValueError("Serial adapter disconnected")
                if total + len(chunk) > MAX_LOG:
                    raise ValueError("Capture exceeded limit; retained partial log")
                out.write(chunk)
                total += len(chunk)
            if total == 0:
                raise ValueError("No serial data observed")
    finally:
        try:
            if old is not None:
                termios.tcsetattr(fd, termios.TCSANOW, old)
        finally:
            os.close(fd)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_subparsers(dest="mode", required=True)
    verify = modes.add_parser("verify")
    verify.add_argument("bundle", type=Path)
    verify.add_argument("--commit", required=True)
    collect = modes.add_parser("capture")
    collect.add_argument("device")
    collect.add_argument("output", type=Path)
    collect.add_argument("--seconds", type=int, default=90)
    result = modes.add_parser("result")
    result.add_argument("log", type=Path)
    result.add_argument("--commit", required=True)
    args = parser.parse_args()
    try:
        if args.mode == "capture":
            capture(args.device, args.output, args.seconds)
            return 0
        if args.mode == "verify":
            report = verify_bundle(args.bundle, args.commit)
        else:
            report = classify(read_log(args.log), args.commit)
        print(json.dumps(report, indent=2))
        return 0 if args.mode == "verify" or report["status"] == "boot-milestones-observed" else 2
    except (ValueError, OSError, termios.error) as error:
        print("Lab operation failed:", str(error) if type(error) is ValueError else type(error).__name__, file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
