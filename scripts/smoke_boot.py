#!/usr/bin/env python3
"""Boot the release image in QEMU and check the post-handoff serial markers and graphics."""

import argparse
import hashlib
import json
import os
import re
import shutil
import socket
import struct
import subprocess
import tempfile
import time
import uuid
import zlib
from pathlib import Path
from contextlib import ExitStack
from native_net_peer import Peer

from journal_fixture import JOURNAL_PAYLOAD, MULTI_PAYLOAD, crc32c, make_journal_fixture

ROOT = Path(__file__).resolve().parents[1]
EXT4_NESTED = b"sysVoid: ext4 resolved and read system/config/probe.dat"
EXT4_READ = b"sysVoid: native NVMe read all 8193 bytes of SYSVOID.TXT from checksummed ext4"
EXT4_ERRORS = {
    "superblock": b"ext4 superblock checksum mismatch",
    "group": b"ext4 group descriptor checksum mismatch",
    "inode": b"ext4 inode checksum mismatch",
    "directory": b"ext4 directory block checksum mismatch",
}
NVME_READ = b"sysVoid: native NVMe verified GPT and all 1024 bytes of SYSVOID.TXT from FAT32"
EXT4_WRITE = b"sysVoid: ext4 file sector overwrite, flush, and full file readback verified"
NVME_WRITE = b"sysVoid: native NVMe write, flush, and guard-sector readback verified"
NVME_WRITE_GUARD = b"sysVoid: NVMe probe failed: NVMe write fixture signature or guard-sector mismatch"
TRIM_RESULT = b"sysVoid: NVMe DSM deallocated only the TRIM fixture range; commands="
TRIM_REFUSED = b"sysVoid: NVMe probe failed: NVMe TRIM fixture signature or guard mismatch"
TRIM_MODES = ("nvme-trim", "nvme-trim-split")
EXT4_TRIM_FAILURES = {
    "ext4-trim-allocated": b"ext4 discard rejected an allocated block",
    "ext4-trim-checksum": b"ext4 discard rejected a bad block bitmap checksum",
    "ext4-trim-dirty": b"ext4 volume is dirty or uses unsupported features",
}
EXT4_TRIM_RESULT = b"sysVoid: NVMe deallocated an ext4 block verified free by its allocation bitmap"
FREE_EXT4_BLOCK = 8000
JOURNAL_PUBLISH = ("ext4-journal-publish", "ext4-journal-prepare", "ext4-journal-publish-multi", "ext4-journal-prepare-multi")
JOURNAL_PUBLISH_FAILURES = {
    "ext4-journal-publish-guard": b"NVMe write fixture signature or guard-sector mismatch",
    "ext4-journal-publish-nonempty": b"JBD2 publish requires an empty disposable log",
}
FILE_RECOVERY_MODES = ("file-syscalls-recovery", "file-syscalls-recovery-groups", "file-syscalls-recovery-preemption", "file-syscalls-invalid-recovery-preemption", "file-syscalls-divide-recovery-preemption")
FILE_CALL_MODES = (*FILE_RECOVERY_MODES,"file-syscalls-accounts-abort", "file-syscalls-accounts-preemption", "file-syscalls-accounts", "file-syscalls-abort", "file-syscalls", "file-syscalls-groups", "file-syscalls-preemption", "file-syscalls-preemption-groups")
MUTATION_MODES = ("ext4-mutation", "ext4-mutation-groups", "win32-disk", "win32-write", "win32-registry-disk", "win32-install", "win32-dynamic", "win32-user32", "win32-gdi32", "win32-present", "win32-input", "win32-mouse", "win32-compositor", "win32-desktop", "win32-dxgi", "win32-d3objects", "win32-d3queue", "win32-d3resource", "win32-d3copy", "win32-d3view", "win32-d3root", "win32-d3draw", "win32-d3indexed", "win32-d3rtv", "win32-d3viewport", "win32-d3depth", "win32-d3stencil", "win32-d3blend", "win32-render", "virtio-gpu", "virtio-scanout", "virtio-depth", "virtio-texture", "virtio-perspective", "virtio-clipping", "virtio-d3present", "virtio-d3frames", *FILE_CALL_MODES)
WRITE_MODES = (*MUTATION_MODES, "ext4-journal-publish-nonempty", *JOURNAL_PUBLISH, *TRIM_MODES, "ext4-trim", "nvme-write", "ext4-write", "ext4-journal-write", "ext4-journal-retire")
WRITE_GUARD_MODES = ("ext4-journal-publish-guard", "nvme-trim-guard", *EXT4_TRIM_FAILURES, "nvme-write-guard", "ext4-write-guard")
JOURNAL_FAILURES = {
    "ext4-journal-hole": b"unallocated ext4 logical block",
    "ext4-journal-target": b"unauthorized JBD2 recovery target",
    "ext4-journal-multi-duplicate": b"duplicate JBD2 recovery target",
    "ext4-journal-corrupt": b"JBD2 data checksum mismatch",
    "ext4-journal-multi-corrupt": b"JBD2 data checksum mismatch",
    "ext4-journal-descriptor-corrupt": b"JBD2 descriptor checksum mismatch",
    "ext4-journal-commit-corrupt": b"JBD2 commit checksum mismatch",
}
JOURNAL_MULTI = ("ext4-journal-multi", "ext4-journal-multi-tail", "ext4-journal-multi-uncommitted", "ext4-journal-multi-corrupt")
JOURNAL_EXTRA = ("ext4-journal-hole", "ext4-journal-target", "ext4-journal-multi-duplicate", *JOURNAL_PUBLISH_FAILURES, *JOURNAL_PUBLISH, *JOURNAL_MULTI, "ext4-journal-wrap", "ext4-journal-sequence-wrap", "ext4-journal-descriptor-corrupt", "ext4-journal-commit-corrupt")
JOURNAL_MODES = (*JOURNAL_EXTRA, "ext4-journal", "ext4-journal-uncommitted", "ext4-journal-tail", "ext4-journal-corrupt", "ext4-journal-write", "ext4-journal-retire")
JOURNAL_PREPARED = b"sysVoid: JBD2 new descriptor and data flushed before commit"
JOURNAL_PUBLISHED = b"sysVoid: JBD2 new commit record flushed"
JOURNAL_CHECKPOINT = b"sysVoid: JBD2 home block flushed, recovery marker retained"
JOURNAL_RETIRED = b"sysVoid: JBD2 journal retired, ext4 recovery flag retained"
RETIRE_RESUMED = b"sysVoid: ext4 resumed after journal retirement"
RECOVERY_CLEARED = b"sysVoid: ext4 recovery flag cleared and flushed"
JOURNAL_COMMITTED = b"sysVoid: JBD2 recovered committed file data in memory"
JOURNAL_UNCOMMITTED = b"sysVoid: JBD2 ignored uncommitted file data"
NVME_FAILURE_MODES = (*JOURNAL_PUBLISH_FAILURES, *JOURNAL_FAILURES, "nvme-gpt-bounds", "nvme-gpt-overlap", "ext4-journal-corrupt", "nvme-gpt-error", "nvme-fat-error", "nvme-ext4-error", *WRITE_GUARD_MODES)
NVME_MODES = frozenset(("nvme", *WRITE_MODES, *JOURNAL_MODES, *NVME_FAILURE_MODES))
SCRATCH_START = 140_000
EXT4_START = 73_728
EXT4_SECTORS = 65_536
EXT4_FILE_OFFSET = 4096
EXT4_REPLACEMENT = bytes(((index * 73) & 0xff) ^ 0x7E for index in range(512))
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
USER_COPY = b"sysVoid: checked user buffer copies and invalid-pointer isolation verified"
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
PE_STAGED = b"sysVoid: PE32+ x64 inspected and staged as data; execution disabled"
PE_EXECUTED = b"sysVoid: PE32+ probes returned 42; CPL3 Win64 stack and private data verified"
PE_RECLAIMED = b"sysVoid: PE32+ process frames reclaimed; experimental execution complete"
PE_FAULT = re.compile(rb"sysVoid: CPU exception vector=0x000000000000000e error=0x([0-9a-f]{16}) rip=0x([0-9a-f]{16}) cr2=0x([0-9a-f]{16})")


def verify_display(process: subprocess.Popen, screenshot: Path, mode: str) -> None:
    commands = [
        {"execute": "qmp_capabilities"},
        {"execute": "screendump", "arguments": {"filename": screenshot.name}},
        {"execute": "quit"},
    ]
    if mode in ("win32-input", "win32-mouse", "win32-compositor", "win32-desktop"):
        commands = commands[1:]  # QMP capabilities were negotiated before sending the key.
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

    if mode in ("win32-present", "win32-input", "win32-mouse", "win32-compositor"):
        for y in range(76,161):
            for x in range(95,161):
                expected = (38,52,67)
                if 96 <= x < 160 and 96 <= y < 160:
                    expected = (0,255,255) if x == y else (255,128,0) if x+y==255 else (0,0,0)
                if mode in ("win32-input", "win32-mouse", "win32-compositor") and (x,y)==(96,96):
                    expected = (0,255,0)
                if mode in ("win32-mouse", "win32-compositor") and (x,y)==(108,106):
                    expected = (255,0,0)
                at=(y*width+x)*3
                if pixels[at:at+3] != bytes(expected):
                    raise SystemExit(f"GUI screenshot mismatch at {x},{y}")
        if mode == "win32-compositor":
            for y in range(192,232):
                for x in range(192,232):
                    expected = (32,40,48)
                    if 208 <= x < 224 and 208 <= y < 224:
                        expected = (0,0,255)
                    if 200 <= x < 216 and 200 <= y < 216:
                        expected = (255,0,0)
                    at=(y*width+x)*3
                    if pixels[at:at+3] != bytes(expected):
                        raise SystemExit(f"compositor screenshot mismatch at {x},{y}")
            print("PASS: independently captured two overlapping GUI clients and raised order")
        print("PASS: independently captured original GUI PE client and border pixels")
        return

    if mode == "win32-desktop":
        app = screenshot.parent / "desktop-app.ppm"
        with app.open("rb") as ppm:
            if ppm.readline().strip()!=b"P6": raise SystemExit("desktop screenshot format refused")
            aw,ah=map(int,ppm.readline().split())
            if aw<1920 or ah<1080 or ppm.readline().strip()!=b"255":
                raise SystemExit("desktop screenshot dimensions refused")
            data=ppm.read()
        for yy in range(320):
            for xx in range(320):
                sx,sy=xx//10,yy//10
                expected=(0,255,0) if sx==sy==0 else (0,255,255) if sx==sy else (0,0,0)
                at=((276+yy)*aw+408+xx)*3
                if data[at:at+3]!=bytes(expected):
                    raise SystemExit(f"desktop app screenshot mismatch at {xx},{yy}")
        print("PASS: independently captured moved, scaled and keyboard-responsive installed PE")
        return

    if mode=="win32-render":
        for y in range(32):
            for x in range(32):
                expected=(32+4*x,16+4*y,128) if x>=4 and y>=4 and x+y<=27 else (8,16,32)
                at=((256+y)*width+256+x)*3
                if pixels[at:at+3]!=bytes(expected):
                    raise SystemExit(f"software reference triangle screenshot mismatch at {x},{y}")
        print("PASS: independent screenshot verifies every software reference triangle pixel")
        return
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


def boot_outcome(output: bytes, mode: str, ext4_damage: str) -> str | None:
    if mode == "dxil-stage":
        if not all(marker in output for marker in (b"sysVoid: standard DXIL software triangle pixel oracle and transaction rollback verified", b"sysVoid: standard DXIL recorded RGBA command ownership and rollback verified")):
            return None
        return boot_outcome(output, "normal", ext4_damage)
    if mode == "win32-desktop":
        markers=[
            b"sysVoid: account UI account created",
            b"sysVoid: account UI authenticated uid=",
            b"sysVoid: desktop Windows Applications manager opened",
            b"sysVoid: desktop GUI package installed by authenticated administrator",
            b"sysVoid: desktop GUI application visible",
            b"sysVoid: desktop GUI application responded to keyboard",
            b"sysVoid: desktop GUI task closed and resources reclaimed",
            b"sysVoid: desktop GUI manager resumed after application exit",
            b"sysVoid: account UI logged out",
            b"sysVoid: graphical account workflow finished and NVMe quiesced",
        ]
        if all(m in output for m in markers) and output.count(b"sysVoid: desktop GUI presentation geometry changed")==2:
            return "authenticated desktop installed and launched persistent GUI PE, moved/scaled, interacted, closed and signed out"
        return None
    if mode in FILE_RECOVERY_MODES:
        markers = [b"sysVoid: file crash contained; healthy peer completed",
            b"sysVoid: faulted task file handles and orphan reclaimed; peer cleanup verified",
            b"sysVoid: ring-3 file calls finished with task cleanup and quiesced NVMe", COMPLETED_TASKS,
            b"sysVoid: task 0x0000000000000002 exited with status=0x0000000000000007"]
        vector, error = (6,0) if "invalid" in mode else (0,0) if "divide" in mode else (14,5)
        prefix = f"task 0x0000000000000001 terminated after user fault vector=0x{vector:016x} 0x{error:016x} ".encode()
        faults = re.findall(re.escape(prefix) + rb"0x([0-9a-f]{16}) 0x([0-9a-f]{16})", output)
        if ("preemption" not in mode or b"sysVoid: task 0x0000000000000001 preempted" in output) and all(m in output for m in markers) and len(faults)==1 and int(faults[0][0],16)!=0 and ((int(faults[0][1],16)!=0) if vector==14 else (int(faults[0][1],16)==0)) and b"sysVoid: CPU exception vector=" not in output:
            return "user fault contained with real file/orphan cleanup; healthy peer, frame reuse and NVMe quiesce passed"
        return None
    if mode in ("pe-nx", "pe-write", "pe-guard"):
        fault=PE_FAULT.search(output)
        kind=mode.removeprefix("pe-")
        expected={"nx":0x15,"write":7,"guard":4}[kind]
        marker=b"sysVoid: PE32+ deliberate protection probe "+kind.encode()
        base=0x7f8000000000
        if fault and marker in output and PE_EXECUTED in output and PE_RECLAIMED in output and int(fault[1],16)==expected and int(fault[2],16)!=0:
            address=int(fault[3],16)
            valid=(kind=="nx" and address==base+0x12000 or kind=="write" and address==base+0x11000 or kind=="guard" and base+0x1fe000<=address<base+0x1ff000)
            if valid:return "PE32+ hardware protection fault verified: "+kind+" (terminal self-test)"
        return None
    if mode == "pe-kernel-fault":
        fault = INVALID_OPCODE.search(output)
        if fault and int(fault[1],16) != 0 and b"sysVoid: recovered five PE user faults; healthy peers exited 42; frames reclaimed" in output:
            return "kernel invalid opcode remains fatal after recovered user faults"
        return None
    if mode == "exception":
        fault = INVALID_OPCODE.search(output)
        if fault and int(fault[1], 16) != 0:
            return "invalid-opcode handler reported the faulting instruction"
    elif mode in JOURNAL_PUBLISH_FAILURES:
        if b"sysVoid: NVMe probe failed: " + JOURNAL_PUBLISH_FAILURES[mode] in output:
            return "journal writer refused the unsafe fixture and preserved the entire disk"
    elif mode in JOURNAL_FAILURES:
        if b"sysVoid: NVMe probe failed: " + JOURNAL_FAILURES[mode] in output:
            return "JBD2 rejected the damaged transaction and preserved the disk"
    elif mode in EXT4_TRIM_FAILURES:
        reached_expected_stage = (EXT4_READ in output) == (mode != "ext4-trim-dirty")
        if reached_expected_stage and b"sysVoid: NVMe probe failed: " + EXT4_TRIM_FAILURES[mode] in output:
            return "ext4 rejected the trim candidate before sending any discard"
    elif mode == "nvme-trim-guard":
        if EXT4_READ in output and TRIM_REFUSED in output and TRIM_RESULT not in output:
            return "NVMe refused TRIM without the disposable fixture marker"
    elif mode in WRITE_GUARD_MODES:
        if EXT4_READ in output and NVME_WRITE_GUARD in output and NVME_WRITE not in output and EXT4_WRITE not in output:
            return "NVMe refused writes without the scratch-partition signature"
    elif mode == "nvme-ext4-error":
        error = b"sysVoid: NVMe probe failed: " + EXT4_ERRORS[ext4_damage]
        if NVME_READ in output and error in output and EXT4_READ not in output:
            return f"ext4 rejected an invalid {ext4_damage} checksum"
    elif mode == "nvme-fat-error":
        if NVME_FAT_ERROR in output and NVME_READ not in output:
            return "native FAT32 reader rejected a cyclic file cluster chain"
    elif mode == "nvme-gpt-bounds":
        if b"sysVoid: NVMe probe failed: GPT partition exceeds usable disk bounds" in output:
            return "GPT rejected a partition extending beyond usable disk space"
    elif mode == "nvme-gpt-overlap":
        if b"sysVoid: NVMe probe failed: GPT partitions overlap" in output and NVME_READ not in output:
            return "GPT rejected an overlapping partition of an unknown type"
    elif mode == "nvme-gpt-error":
        if NVME_GPT_ERROR in output and NVME_READ not in output:
            return "native NVMe read rejected a GPT partition array with a bad checksum"
    elif mode in ("rejected", "missing"):
        marker = ELF_REJECTED if mode == "rejected" else ELF_MISSING
        if marker in output and ELF_VALIDATED not in output and PAGING not in output:
            return "boot executable was rejected before userspace entry"
    elif mode in ("file-syscalls-abort", "file-syscalls-accounts-abort"):
        if b"sysVoid: file-call NVMe controller quiesced" in output and b"sysVoid: file syscall test failed: unexpected ring-3 exit status" in output and COMPLETED_TASKS not in output and b"sysVoid: ring-3 file calls finished" not in output:
            return "aborted ring-3 task released handles and quiesced NVMe without claiming completion"
    elif mode == "isolation":
        fault = USER_PAGE_FAULT.search(output)
        if ELF_VALIDATED in output and PAGING in output and USER_COPY in output and fault and int(fault[1], 16) and int(fault[2], 16):
            return "ring 3 was denied access to a supervisor page"
    elif (
        ELF_VALIDATED in output and PAGING in output and USER_COPY in output and COMPLETED_TASKS in output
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
            if mode in ("pe-pair", "pe-pair-fault", "win32-process", "win32-memory", "win32-env", "win32-multi", "win32-files", "win32-disk", "win32-write", "win32-registry", "win32-registry-disk", "win32-spawn", "win32-install", "win32-dynamic", "win32-user32", "win32-gdi32", "win32-present", "win32-input", "win32-mouse", "win32-compositor", "win32-dxgi", "win32-d3objects", "win32-d3queue", "win32-d3resource", "win32-d3copy", "win32-d3view", "win32-d3root", "win32-d3draw", "win32-d3indexed", "win32-d3rtv", "win32-d3viewport", "win32-d3depth", "win32-d3stencil", "win32-d3blend", "win32-render", "virtio-gpu", "virtio-scanout", "virtio-depth", "virtio-texture", "virtio-perspective", "virtio-clipping","virtio-d3present","virtio-d3frames"):
                marker = b"sysVoid: paired PE named and ordinal calls returned 43; private DLL data and frames verified"
                if (marker in output and PE_EXECUTED in output and PE_RECLAIMED in output
                    and b"task 0x0000000000004001 exited with status=0x000000000000002b" in output
                    and b"task 0x0000000000004002 exited with status=0x000000000000002b" in output):
                    if mode == "pe-pair":
                        return "two DLL-backed PE processes called named and ordinal imports, returned 43, and reclaimed frames; ELF tasks unchanged"
                    if (b"sysVoid: DLL invalid instruction contained; healthy DLL peer returned 43; frames reclaimed" in output
                        and b"task 0x0000000000004101 terminated after user fault vector=" in output
                        and b"task 0x0000000000004102 exited with status=0x000000000000002b" in output):
                        if mode == "pe-pair-fault":
                            return "DLL fault contained, healthy peer and later ELF tasks completed, frames reclaimed"
                        if (b"sysVoid: original Kernel32 process APIs verified; distinct process IDs and explicit exits; frames reclaimed" in output
                            and b"task 0x0000000000004201 exited with status=0x0000000000004201" in output
                            and b"task 0x0000000000004202 exited with status=0x0000000000004202" in output):
                            if mode == "win32-process":
                                return "original Kernel32 process APIs returned distinct IDs and explicit exit; previous PE and ELF gates passed"
                            if (b"sysVoid: Win32 virtual allocation protection and release verified; private zeroed reuse and frames reclaimed" in output
                                and b"task 0x0000000000004301 exited with status=0x0000000000004301" in output
                                and b"task 0x0000000000004302 exited with status=0x0000000000004302" in output):
                                if mode == "win32-memory":
                                    return "Win32 memory allocation, protection, release and private zeroed reuse passed with previous PE and ELF gates"
                                if (b"sysVoid: Win32 executable path and isolated working directory APIs verified" in output
                                    and b"sysVoid: Win32 command line and private environment APIs verified" in output
                                    and b"sysVoid: Win32 PEB TEB GS switching and private last-error state verified; frames reclaimed" in output
                                    and b"task 0x0000000000004401 exited with status=0x0000000000004401" in output
                                    and b"task 0x0000000000004402 exited with status=0x0000000000004402" in output):
                                    if mode == "win32-env":
                                        return "Win32 environment pages, GS switching and private last-error state passed with previous PE and ELF gates"
                                    if (b"sysVoid: Win32 two-library Kernel32 NTDLL binding and coherent private TEB errors verified; frames reclaimed" in output
                                        and b"task 0x0000000000004501 exited with status=0x0000000000004501" in output
                                        and b"task 0x0000000000004502 exited with status=0x0000000000004502" in output):
                                        if mode == "win32-multi":
                                            return "Win32 dual-library binding and coherent private TEB errors passed with previous PE and ELF gates"
                                        if (b"sysVoid: Win32 read-only file bridge verified; private handles cursors and teardown; frames reclaimed" in output
                                            and b"task 0x0000000000004601 exited with status=0x0000000000004601" in output
                                            and b"task 0x0000000000004602 exited with status=0x0000000000004602" in output):
                                            if mode == "win32-spawn" and (b"sysVoid: restricted CreateProcessW child execution handles and polling verified; frames reclaimed" in output
                                                and b"task 0x0000000000004a01 exited with status=0x0000000000004a01" in output
                                                and b"task 0x0000000000004a02 exited with status=0x0000000000004a02" in output):
                                                return "restricted child process creation, handle ownership, polling and frame cleanup passed"
                                            if mode == "win32-files":
                                                return "Win32 read-only file service, ownership and cleanup passed with previous PE and ELF gates"
                                            if mode == "win32-registry" and (b"sysVoid: original Advapi32 registry calls and isolated user hives verified; frames reclaimed" in output
                                                and b"task 0x0000000000004801 exited with status=0x0000000000004801" in output
                                                and b"task 0x0000000000004802 exited with status=0x0000000000004802" in output):
                                                return "Advapi32 registry calls, isolated hives and handle cleanup passed with previous PE and ELF gates"
                                            if (b"sysVoid: Win32 C drive provisioned flushed remounted and read by isolated PE tasks" in output
                                                and b"sysVoid: file-call NVMe controller quiesced" in output
                                                and output.count(b"task 0x0000000000004601 exited with status=0x0000000000004601") == 2
                                                and output.count(b"task 0x0000000000004602 exited with status=0x0000000000004602") == 2):
                                                if mode == "win32-disk":
                                                    return "Win32 C drive persisted on native NVMe ext4, read by isolated PE guests and controller quiesced"
                                                if (b"sysVoid: Win32 private directory creation exclusive file writes and remount readback verified" in output
                                                    and b"task 0x0000000000004701 exited with status=0x0000000000004701" in output
                                                    and b"task 0x0000000000004702 exited with status=0x0000000000004702" in output):
                                                    if mode == "win32-write":
                                                        return "Win32 private file creation and writing persisted on NVMe; isolation, remount and teardown passed"
                                                    if (mode in ("win32-registry-disk", "win32-install", "win32-dynamic", "win32-user32", "win32-gdi32", "win32-present", "win32-input", "win32-mouse", "win32-compositor", "win32-dxgi", "win32-d3objects", "win32-d3queue", "win32-d3resource", "win32-d3copy", "win32-d3view", "win32-d3root", "win32-d3draw", "win32-d3indexed", "win32-d3rtv", "win32-d3viewport", "win32-d3depth", "win32-d3stencil", "win32-d3blend", "win32-render", "virtio-gpu", "virtio-scanout", "virtio-depth", "virtio-texture", "virtio-perspective", "virtio-clipping","virtio-d3present","virtio-d3frames")
                                                        and b"sysVoid: original Advapi32 registry calls and isolated user hives verified; frames reclaimed" in output
                                                        and b"sysVoid: registry session checkpoint replaced existing hives; invalid update preserved old snapshot" in output
                                                        and b"sysVoid: registry snapshots persisted on NVMe; fresh cache remount and PE restoration verified" in output
                                                        and output.count(b"task 0x0000000000004801 exited with status=0x0000000000004801") == 2
                                                        and output.count(b"task 0x0000000000004802 exited with status=0x0000000000004802") == 2
                                                        and b"task 0x0000000000004901 exited with status=0x0000000000004901" in output
                                                        and b"task 0x0000000000004902 exited with status=0x0000000000004902" in output):
                                                        if mode == "win32-registry-disk":
                                                            return "registry hives persisted on NVMe and restored into fresh PE tasks; earlier file and PE gates passed"
                                                        if (b"sysVoid: protected PE bundle installed persisted and executed from NVMe bytes" in output
                                                            and output.count(b"sysVoid: restricted CreateProcessW child execution handles and polling verified; frames reclaimed") == 2
                                                            and output.count(b"task 0x0000000000004a01 exited with status=0x0000000000004a01") == 2
                                                            and output.count(b"task 0x0000000000004a02 exited with status=0x0000000000004a02") == 2):
                                                            if mode == "win32-install":
                                                                return "protected bundle installed and launched from persisted NVMe bytes; earlier registry and file gates passed"
                                                            if (b"sysVoid: runtime DLL mapping named export calls reference counts and unload verified; frames reclaimed" in output
                                                                and b"task 0x0000000000004b01 exited with status=0x0000000000004b01" in output
                                                                and b"task 0x0000000000004b02 exited with status=0x0000000000004b02" in output):
                                                                if mode == "win32-dynamic":
                                                                    return "runtime DLL mapping and unloading passed with persistent package and registry gates"
                                                                if (b"sysVoid: original User32 window objects titles visibility geometry and ownership verified; frames reclaimed" in output
                                                                    and b"sysVoid: User32 private message queues filtering quit and cleanup verified" in output
                                                                    and b"task 0x0000000000004c01 exited with status=0x0000000000004c01" in output
                                                                    and b"task 0x0000000000004c02 exited with status=0x0000000000004c02" in output):
                                                                    if mode == "win32-user32":
                                                                        return "User32 window objects passed with preceding native compatibility and disk gates"
                                                                    if (b"sysVoid: original Gdi32 memory DC bitmap pixel copy and ownership verified; frames reclaimed" in output
                                                                        and b"task 0x0000000000004d01 exited with status=0x0000000000004d01" in output
                                                                        and b"task 0x0000000000004d02 exited with status=0x0000000000004d02" in output):
                                                                        if mode == "win32-gdi32":
                                                                            return "Gdi32 memory surfaces passed with User32 and prior native gates"
                                                                        if mode in ("win32-dxgi", "win32-d3objects", "win32-d3queue", "win32-d3resource", "win32-d3copy", "win32-d3view", "win32-d3root", "win32-d3draw", "win32-d3indexed", "win32-d3rtv", "win32-d3viewport", "win32-d3depth", "win32-d3stencil", "win32-d3blend","win32-render","virtio-gpu", "virtio-scanout", "virtio-depth", "virtio-texture", "virtio-perspective", "virtio-clipping","virtio-d3present","virtio-d3frames") and (b"sysVoid: DXGI software adapter COM enumeration and honest D3D12 unsupported device capability verified; frames reclaimed" in output
                                                                            and all(f"task 0x{pid:016x} exited with status=0x{pid:016x}".encode() in output for pid in (0x5001,0x5002,0x5101,0x5102))):
                                                                            if mode=="win32-dxgi":
                                                                                return "DXGI COM software enumeration and D3D12 capability rejection passed with previous disk gates"
                                                                            if mode in ("win32-d3objects","win32-d3queue","win32-d3resource","win32-d3copy","win32-d3view","win32-d3root","win32-d3draw","win32-d3indexed","win32-d3rtv","win32-d3viewport","win32-d3depth","win32-d3stencil","win32-d3blend") and b"sysVoid: two isolated PE experimental D3D12 COM device and CPU fence clients verified" in output and all(f"task 0x{pid:016x} exited with status=0x{pid:016x}".encode() in output for pid in (0x5701,0x5702)):
                                                                                if mode=="win32-d3objects":
                                                                                    return "experimental D3D12 COM object and CPU fence lifetime verified"
                                                                                if b"sysVoid: two isolated PE experimental D3D12 queue allocator list epoch and fence clients verified" in output and all(f"task 0x{pid:016x} exited with status=0x{pid:016x}".encode() in output for pid in (0x5801,0x5802)):
                                                                                    if mode=="win32-d3queue":
                                                                                        return "experimental D3D12 queue allocator list reset epoch and fence verified"
                                                                                    if mode in ("win32-d3resource","win32-d3copy","win32-d3view","win32-d3root","win32-d3draw","win32-d3indexed","win32-d3rtv","win32-d3viewport","win32-d3depth","win32-d3stencil","win32-d3blend") and b"sysVoid: two isolated PE D3D12 committed buffer and descriptor heap clients verified" in output and all(f"task 0x{pid:016x} exited with status=0x{pid:016x}".encode() in output for pid in (0x5901,0x5902)):
                                                                                        if mode=="win32-d3resource":
                                                                                            return "experimental D3D12 committed buffer and descriptor heap verified"
                                                                                        if b"sysVoid: two isolated PE D3D12 barrier and transactional buffer copy clients verified" in output and all(f"task 0x{pid:016x} exited with status=0x{pid:016x}".encode() in output for pid in (0x5a01,0x5a02)):
                                                                                            if mode=="win32-d3copy":
                                                                                                return "experimental D3D12 resource barriers and transactional buffer copies verified"
                                                                                            if mode in ("win32-d3view","win32-d3root","win32-d3draw","win32-d3indexed","win32-d3rtv","win32-d3viewport","win32-d3depth","win32-d3stencil","win32-d3blend") and b"sysVoid: two isolated PE D3D12 constant buffer view and descriptor copy clients verified" in output and all(f"task 0x{pid:016x} exited with status=0x{pid:016x}".encode() in output for pid in (0x5b01,0x5b02)):
                                                                                                if mode=="win32-d3view":
                                                                                                    return "experimental D3D12 constant buffer views and descriptor copies verified"
                                                                                                if b"sysVoid: two isolated PE experimental D3D12 root binding snapshot and stale resource clients verified" in output and all(f"task 0x{pid:016x} exited with status=0x{pid:016x}".encode() in output for pid in (0x5c01,0x5c02)):
                                                                                                    if mode=="win32-d3root":
                                                                                                        return "experimental D3D12 root binding snapshot and resource lifetime verified"
                                                                                                    if b"sysVoid: two isolated PE experimental D3D12 draw clients verified rasterized pixels and pipeline lifetime" in output and all(f"task 0x{pid:016x} exited with status=0x{pid:016x}".encode() in output for pid in (0x5d01,0x5d02)):
                                                                                                        if mode=="win32-d3draw":
                                                                                                            return "experimental D3D12 DrawInstanced rasterization and pipeline lifetime verified"
                                                                                                        if mode in ("win32-d3indexed","win32-d3rtv","win32-d3viewport","win32-d3depth","win32-d3stencil","win32-d3blend") and b"sysVoid: two isolated PE D3D12 indexed draw clients verified mesh pixels and invalid index rollback" in output and all(f"task 0x{pid:016x} exited with status=0x{pid:016x}".encode() in output for pid in (0x5f01,0x5f02)):
                                                                                                            if mode=="win32-d3indexed":
                                                                                                                return "experimental D3D12 indexed mesh and invalid index rollback verified"
                                                                                                            if b"sysVoid: two isolated PE D3D12 texture RTV clear and vertex buffer clients verified" in output and all(f"task 0x{pid:016x} exited with status=0x{pid:016x}".encode() in output for pid in (0x6001,0x6002)):
                                                                                                                if mode=="win32-d3rtv":
                                                                                                                    return "experimental D3D12 texture render target clear and vertex buffer verified"
                                                                                                                if mode in ("win32-d3viewport","win32-d3depth","win32-d3stencil","win32-d3blend") and b"sysVoid: two isolated PE D3D12 viewport and scissor clients verified clipped pixels" in output and all(f"task 0x{pid:016x} exited with status=0x{pid:016x}".encode() in output for pid in (0x6101,0x6102)):
                                                                                                                    if mode=="win32-d3viewport":
                                                                                                                        return "experimental D3D12 viewport projection and scissor clipping verified"
                                                                                                                    if b"sysVoid: two isolated PE D3D12 depth texture clients verified persistent depth across submissions" in output and b"sysVoid: two isolated PE D3D12 depth policy clients verified 102 comparison write mask cases and persistent depth probes" in output and all(f"task 0x{pid:016x} exited with status=0x{pid:016x}".encode() in output for pid in (0x6201,0x6202)):
                                                                                                                        if mode=="win32-d3depth":
                                                                                                                            return "experimental D3D12 persistent depth and 102 comparison/write-mask blend cases verified"
                                                                                                                        if mode in ("win32-d3stencil","win32-d3blend") and b"sysVoid: two isolated PE D3D12 stencil clients verified replace and equal masking" in output and b"sysVoid: two isolated PE D3D12 stencil policy clients verified 192 mask comparison operation cases and complete stencil probes" in output and b"sysVoid: two isolated PE D3D12 raster clients verified 12 cull and front winding cases with stencil preservation" in output and b"sysVoid: two isolated PE D3D12 V2 pipeline clients verified 24 independent front back stencil cases and descriptor ownership" in output and all(f"task 0x{pid:016x} exited with status=0x{pid:016x}".encode() in output for pid in (0x6301,0x6302)):
                                                                                                                            if mode=="win32-d3stencil":
                                                                                                                                return "experimental D3D12 stencil masks and 192 comparison/operation cases verified"
                                                                                                                            if b"sysVoid: two isolated PE D3D12 blend clients verified factor snapshots and RGBA write masks" in output and b"sysVoid: two isolated PE D3D12 texture copy clients verified regions chained copies persistent states and rollback" in output and b"sysVoid: two isolated PE D3D12 footprint clients verified uploads readback row padding offsets chained visibility and rollback" in output and b"sysVoid: two isolated PE D3D12 layout query clients verified sizes optional outputs failure sentinel and queried upload readback" in output and b"sysVoid: two isolated PE D3D12 mapping clients verified CPU heaps persistent pointers fences state rollback and page revocation" in output and b"sysVoid: two isolated PE programmed shader clients verified bytecode ownership distinct RGBA pixels and stale pipeline rejection" in output and all(f"task 0x{pid:016x} exited with status=0x{pid:016x}".encode() in output for pid in (0x6401,0x6402,0x6501,0x6502,0x6601,0x6602,0x6701,0x6702,0x6801,0x6802,0x6901,0x6902)):
                                                                                                                                return "experimental D3D12 graphics, CPU heaps, persistent Map/Unmap and protected page teardown verified"
                                                                            if ((b"sysVoid: protected software graphics resources barriers triangle shader copy and fence verified on GOP" if mode=="win32-render" else b"sysVoid: protected software graphics reference pixels verified before virtual GPU transfer") in output
                                                                                and b"sysVoid: read-only PCI graphics catalog survived firmware handoff; physical acceleration remains unbound" in output
                                                                                and b"sysVoid: two isolated PE tasks used private software render ABI with checked command submission pixel readback and cleanup verified" in output
                                                                                and all(f"task 0x{pid:016x} exited with status=0x{pid:016x}".encode() in output for pid in (0x5201,0x5202))):
                                                                                if mode=="win32-render":
                                                                                    return "protected software reference rendering pipeline and framebuffer verified"
                                                                                if b"sysVoid: virtio GPU modern PCI queue fenced 2D resource transfer and reset verified" in output:
                                                                                    if mode=="virtio-gpu":
                                                                                        return "virtio GPU fenced 2D transfer and reset plus reference pixels verified (headless transport)"
                                                                                    if b"sysVoid: virtio GPU scanout capture acknowledged and output disabled" in output:
                                                                                        if mode=="virtio-scanout":
                                                                                            return "virtio GPU scatter-gather transfer, verified device scanout and quiescence"
                                                                                        if mode in ("virtio-depth","virtio-texture", "virtio-perspective", "virtio-clipping","virtio-d3present","virtio-d3frames") and b"sysVoid: two isolated PE clients verified interpolated depth and bounded pixel program" in output and all(f"task 0x{pid:016x} exited with status=0x{pid:016x}".encode() in output for pid in (0x5301,0x5302)):
                                                                                            if mode=="virtio-depth":
                                                                                                return "isolated PE depth rendering, bounded pixel program and virtual GPU scanout verified"
                                                                                            if (b"sysVoid: two isolated PE texture clients verified upload, atomic submission, protected double-buffer flips and readback" in output
                                                                                                and b"sysVoid: trusted scheduler captured published PE texture frame" in output
                                                                                                and (b"sysVoid: transferring captured D3D12 draw frame to virtual GPU" if mode in ("virtio-d3present","virtio-d3frames") else b"sysVoid: transferring captured PE texture frame to virtual GPU") in output
                                                                                                and all(f"task 0x{pid:016x} exited with status=0x{pid:016x}".encode() in output for pid in (0x5401,0x5402))):
                                                                                                if mode=="virtio-texture":
                                                                                                    return "isolated PE texture and double-buffer ABI plus independent textured GPU scanout verified"
                                                                                                if b"sysVoid: two isolated PE perspective clients verified projection and rational texture interpolation" in output and all(f"task 0x{pid:016x} exited with status=0x{pid:016x}".encode() in output for pid in (0x5501,0x5502)):
                                                                                                    if mode=="virtio-perspective":
                                                                                                        return "isolated PE perspective projection and rational UV interpolation verified on device scanout"
                                                                                                    if mode in ("virtio-clipping","virtio-d3present","virtio-d3frames") and b"sysVoid: two isolated PE clipping clients verified partial geometry and perspective texture readback" in output and all(f"task 0x{pid:016x} exited with status=0x{pid:016x}".encode() in output for pid in (0x5601,0x5602)):
                                                                                                        if mode=="virtio-clipping":
                                                                                                            return "isolated PE clipped triangle, texture readback and device scanout verified"
                                                                                                        if (b"sysVoid: trusted scheduler captured committed D3D12 draw frame" in output
                                                                                                            and b"sysVoid: two isolated PE experimental D3D12 draw clients verified rasterized pixels and pipeline lifetime" in output
                                                                                                            and all(f"task 0x{pid:016x} exited with status=0x{pid:016x}".encode() in output for pid in (0x5701,0x5702,0x5801,0x5802,0x5901,0x5902,0x5a01,0x5a02,0x5b01,0x5b02,0x5c01,0x5c02,0x5d01,0x5d02))):
                                                                                                            if mode=="virtio-d3present":
                                                                                                                return "experimental D3D12 application draw pixels independently verified on virtio device scanout"
                                                                                                            if (mode=="virtio-d3frames" and b"sysVoid: second captured D3D12 frame transferred without scanout reset" in output
                                                                                                                and b"sysVoid: two isolated PE D3D12 clients submitted two distinct draw frames with allocator reuse" in output
                                                                                                                and all(f"task 0x{pid:016x} exited with status=0x{pid:016x}".encode() in output for pid in (0x5e01,0x5e02))):
                                                                                                                return "two distinct committed D3D12 application frames independently verified on persistent virtio scanout"
                                                                        if (b"sysVoid: original GUI-subsystem PE rendered client pixels to physical GOP; DC lease and cleanup verified" in output
                                                                            and b"sysVoid: User32 user-mode callbacks and trusted synthetic key pointer delivery verified" in output
                                                                            and b"task 0x0000000000004e01 exited with status=0x0000000000004e01" in output):
                                                                            if mode == "win32-present":
                                                                                return "native GUI PE drew client content to physical GOP and prior disk gates passed"
                                                                            if (b"sysVoid: GUI received decoded i8042 key event" in output
                                                                                and b"sysVoid: native i8042 keyboard event dispatched to GUI PE and responsive framebuffer update verified" in output):
                                                                                if mode == "win32-input":
                                                                                    return "device keyboard event reached a native GUI PE and changed captured pixels"
                                                                                if (b"sysVoid: GUI received decoded i8042 mouse click and selected focused window" in output
                                                                                    and b"sysVoid: native i8042 mouse click dispatched to GUI PE and responsive framebuffer update verified" in output):
                                                                                    if mode == "win32-mouse":
                                                                                        return "device keyboard and mouse events reached GUI PE and changed captured pixels"
                                                                                    if (b"sysVoid: two isolated GUI PE clients composed with overlap focus and targeted callbacks verified; frames reclaimed" in output
                                                                                        and b"task 0x0000000000004f01 exited with status=0x0000000000004f01" in output
                                                                                        and b"task 0x0000000000004f02 exited with status=0x0000000000004f02" in output):
                                                                                        return "two native GUI clients composed with cross-process focus and targeted callbacks"
            elif mode == "pe-relocation":
                marker = b"sysVoid: relocated PE code and data at two bases returned 42; private mappings and frame reuse verified"
                if marker in output and PE_EXECUTED in output and PE_RECLAIMED in output:
                    return "original PE relocated to two bases, executed with private data, reclaimed frames; ELF tasks unchanged"
            elif mode == "pe-recovery":
                marker = b"sysVoid: recovered five PE user faults; healthy peers exited 42; frames reclaimed"
                if (marker in output and PE_EXECUTED in output and PE_RECLAIMED in output
                    and output.count(b"task 0x0000000000002001 terminated after user fault vector=") == 5
                    and output.count(b"task 0x0000000000002002 exited with status=0x000000000000002a") == 5):
                    return "five PE faults contained; healthy peers and subsequent ELF tasks completed; frames reclaimed"
            elif mode == "pe-execution":
                if PE_EXECUTED in output and PE_RECLAIMED in output:
                    return "two import-free PE32+ probes executed at CPL3, returned 42, isolated data and reclaimed frames"
            elif mode == "pe-exports":
                if (PE_STAGED in output and b"sysVoid: PE32+ named and ordinal imports inspected; binding disabled" in output
                    and b"sysVoid: DLL code data and forwarded exports inspected; two import requests matched; binding disabled" in output):
                    return "DLL export kinds and named/ordinal import matches inspected; no initialization or binding; ELF unchanged"
            elif mode == "pe-imports":
                if PE_STAGED in output and b"sysVoid: PE32+ named and ordinal imports inspected; binding disabled" in output:
                    return "named and ordinal PE imports inspected after firmware exit; no binding; ELF tasks unchanged"
            elif mode == "pe-staging":
                if PE_STAGED in output:
                    return "PE32+ fixture inspected/staged as data after firmware exit; native ELF tasks unchanged"
            elif mode == "preemption":
                forced = (b"1", b"preempted")
                if forced in events and events.index(forced) < events.index((b"2", b"yielded")) < events.index((b"1", b"yielded")):
                    return "timer preempted a busy ring-3 task and another task ran before it yielded"
            elif mode == "ext4-trim":
                if EXT4_READ in output and EXT4_TRIM_RESULT in output:
                    return "NVMe discarded only the ext4 block verified free by its checksummed bitmap"
            elif mode in TRIM_MODES:
                expected_commands = b"0000000000000004" if mode == "nvme-trim-split" else b"0000000000000001"
                if EXT4_READ in output and TRIM_RESULT + b"0x" + expected_commands + b"\r\n" in output:
                    return "NVMe deallocation changed only the expected disposable range"
            elif mode == "ext4-journal-retire":
                if RETIRE_RESUMED in output and RECOVERY_CLEARED in output:
                    return "ext4 resumed after interrupted journal retirement and passed e2fsck"
            elif mode == "ext4-journal-write":
                if JOURNAL_COMMITTED in output and JOURNAL_CHECKPOINT in output:
                    return "JBD2 checkpoint persisted across forced VM shutdown and repeat replay"
            elif mode == "ext4-journal-tail":
                if JOURNAL_COMMITTED in output:
                    return "latest committed JBD2 data survived a later uncommitted transaction"
            elif mode in ("ext4-journal", "ext4-journal-wrap", "ext4-journal-sequence-wrap", "ext4-journal-multi", "ext4-journal-multi-tail", "ext4-journal-publish", "ext4-journal-publish-multi"):
                if JOURNAL_COMMITTED in output:
                    return "committed JBD2 transaction recovered in memory, matching e2fsck"
            elif mode in ("ext4-journal-uncommitted", "ext4-journal-multi-uncommitted", "ext4-journal-prepare", "ext4-journal-prepare-multi"):
                if JOURNAL_UNCOMMITTED in output:
                    return "uncommitted JBD2 transaction ignored, matching e2fsck"
            elif mode in FILE_CALL_MODES:
                if b"sysVoid: ring-3 file calls finished with task cleanup and quiesced NVMe" in output and ("accounts" not in mode or b"sysVoid: local account setup Argon2id login and task identities verified" in output):
                    if "preemption" not in mode or (b"1", b"preempted") in events:
                        return "ring-3 file calls, pointer guards, task cleanup, and native NVMe passed"
            elif mode in MUTATION_MODES:
                if b"sysVoid: journaled create mkdir grow rename read truncate unlink rmdir passed" in output and b"sysVoid: filesystem free ranges trimmed while allocation held exclusively" in output and b"sysVoid: external extent growth read replacement truncate release verified" in output and b"sysVoid: sparse holes zero exposure and 64-bit writes verified" in output and b"sysVoid: credential-bound file access and read-only mounts verified" in output and b"sysVoid: task-owned handles retained renamed and unlinked inodes until close" in output:
                    return "journaled filesystem operations passed through native NVMe and e2fsck"
            elif mode == "ext4-write":
                if EXT4_READ in output and EXT4_WRITE in output:
                    return "ext4 file overwrite persisted; e2fsck and full disk comparison passed"
            elif mode == "nvme-write":
                if EXT4_READ in output and NVME_WRITE in output:
                    return "native NVMe write persisted, and readback matched both guard sectors"
            elif mode == "nvme":
                if NVME_READ in output and EXT4_READ in output and EXT4_NESTED in output:
                    return "native NVMe verified GPT, FAT32, and all 8193 bytes of a checksummed ext4 file"
            else:
                return "two ring-3 tasks yielded, resumed, exited with statuses 42 and 7, and reclaimed frames"
    return None


def make_nvme_fixture(path: Path, mode: str, ext4_damage: str) -> None:
    block_size = 512
    blocks = 143_360
    esp_start = 2048
    esp_sectors = 70_000
    root_start = EXT4_START
    root_sectors = EXT4_SECTORS
    table = bytearray(128 * 128)
    struct.pack_into(
        "<16s16sQQQ", table, 0, uuid.UUID("c12a7328-f81f-11d2-ba4b-00a0c93ec93b").bytes_le,
        uuid.UUID(int=2).bytes_le, esp_start, esp_start + esp_sectors - 1, 0,
    )
    struct.pack_into(
        "<16s16sQQQ", table, 128, uuid.UUID("0fc63daf-8483-4772-8e79-3d69d8477de4").bytes_le,
        uuid.UUID(int=3).bytes_le, root_start, root_start + root_sectors - 1, 0,
    )
    write_mode = mode in (*WRITE_MODES, *WRITE_GUARD_MODES)
    ext4_trim = mode == "ext4-trim" or mode in EXT4_TRIM_FAILURES
    trim_fixture = ext4_trim or mode in (*TRIM_MODES, "nvme-trim-guard")
    if write_mode:
        struct.pack_into(
            "<16s16sQQQ", table, 256,
            uuid.UUID("8099259d-448e-4d69-a8c8-81f995ce3354").bytes_le,
            uuid.UUID(int=4).bytes_le, SCRATCH_START, SCRATCH_START + (16 if trim_fixture else 2), 0,
        )
    if mode == "nvme-gpt-overlap":
        struct.pack_into(
            "<16s16sQQQ", table, 384, uuid.UUID(int=99).bytes_le,
            uuid.UUID(int=100).bytes_le, esp_start + 8, esp_start + 15, 0,
        )
    if mode == "nvme-gpt-bounds":
        struct.pack_into("<Q", table, 128 + 40, blocks - 1)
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
        if mode in ("nvme", "nvme-ext4-error", *JOURNAL_MODES) or write_mode:
            ext4 = make_ext4_fixture(path.parent, root_sectors, ext4_damage if mode == "nvme-ext4-error" else None, groups=mode in ("ext4-mutation-groups", "file-syscalls-groups", "file-syscalls-preemption-groups"))
            if ext4_trim:
                candidate = make_ext4_trim_fixture(ext4, mode)
                if mode == "ext4-trim-dirty":
                    make_journal_fixture(ext4, "ext4-journal", ext4_tool("debugfs"), ext4_tool("e2fsck"))
            if mode in JOURNAL_MODES:
                make_journal_fixture(ext4, mode, ext4_tool("debugfs"), ext4_tool("e2fsck"))
            disk.seek(root_start * block_size)
            with ext4.open("rb") as source:
                shutil.copyfileobj(source, disk)
        if write_mode:
            disk.seek(SCRATCH_START * block_size)
            if ext4_trim:
                disk.write(b"SYSVOID EXT4 TRIM FIXTURE V1".ljust(block_size, b"\0"))
                disk.write(struct.pack("<Q", candidate).ljust(block_size, b"\0"))
                disk.seek((SCRATCH_START + 16) * block_size)
            elif trim_fixture:
                signature = b"SYSVOID NVME TRIM FIXTURE V1" if mode in TRIM_MODES else b"INVALID"
                disk.write(signature.ljust(8 * block_size, b"\0"))
                disk.write(bytes([0x79]) * 8 * block_size)
            else:
                signature = b"SYSVOID NVME WRITE FIXTURE V1" if mode in WRITE_MODES else b"INVALID"
                disk.write(signature.ljust(block_size, b"\0"))
                disk.write(bytes([0x69]) * block_size)
            disk.write(bytes([0xD3]) * block_size)
        disk.seek((backup - table_blocks) * block_size)
        disk.write(primary)
        disk.write(header(backup, 1, backup - table_blocks))


def ext4_tool(name: str) -> str:
    executable = shutil.which(name)
    if executable is None:
        raise SystemExit(f"The ext4 test requires {name} from e2fsprogs.")
    return executable


def ext4_block(image: Path, file: str, index: int) -> int:
    physical = int(subprocess.check_output(
        [ext4_tool("debugfs"), "-R", f"bmap {file} {index}", str(image)], text=True,
    ).strip())
    if not 0 < physical < EXT4_SECTORS // 8:
        raise SystemExit("debugfs returned an invalid fixture block")
    return physical


def digest_with_changes(path: Path, changes: list[tuple[int, bytes]]) -> bytes:
    with path.open("rb") as disk:
        digest = hashlib.sha256()
        for offset, replacement in sorted(changes):
            if disk.tell() > offset or offset + len(replacement) > path.stat().st_size:
                raise SystemExit("Overlapping or out-of-bounds disk digest changes")
            while disk.tell() < offset:
                digest.update(disk.read(min(offset - disk.tell(), 1024 * 1024)))
            disk.seek(len(replacement), 1)
            digest.update(replacement)
        return hashlib.file_digest(disk, lambda: digest).digest()


def outside_root_digest(path: Path) -> bytes:
    with path.open("rb") as disk:
        digest = hashlib.sha256(disk.read(EXT4_START * 512))
        disk.seek((EXT4_START + EXT4_SECTORS) * 512)
        while chunk := disk.read(1024 * 1024):
            digest.update(chunk)
    return digest.digest()


def expected_write_digest(path: Path, mode: str) -> bytes:
    if mode in (*WRITE_GUARD_MODES, *JOURNAL_PUBLISH_FAILURES):
        return digest_with_changes(path, [])
    if mode in JOURNAL_PUBLISH:
        image = path.parent / "ext4.img"
        count = (2 if "prepare" in mode else 3) + int(mode.endswith("-multi"))
        changes = [
            (EXT4_START * 512 + ext4_block(image, "<8>", index) * 4096,
             (path.parent / f"journal-publish-{index}.bin").read_bytes())
            for index in range(1, count + 1)
        ]
        return digest_with_changes(path, changes)
    if mode == "ext4-trim":
        return digest_with_changes(path, [(EXT4_START * 512 + FREE_EXT4_BLOCK * 4096, bytes(4096))])
    if mode in TRIM_MODES:
        return digest_with_changes(path, [((SCRATCH_START + 8) * 512, bytes(4096))])
    if mode in ("ext4-write", "ext4-journal-write"):
        physical = ext4_block(path.parent / "ext4.img", "/SYSVOID.TXT", 1)
        offset = EXT4_START * 512 + physical * 4096
        replacement = JOURNAL_PAYLOAD if mode == "ext4-journal-write" else EXT4_REPLACEMENT
    else:
        offset = (SCRATCH_START + 1) * 512
        replacement = bytes(((index * 67) & 0xff) ^ 0x3C for index in range(512))
    return digest_with_changes(path, [(offset, replacement)])


def retirement_digests(path: Path) -> tuple[bytes, bytes]:
    image = path.parent / "ext4.img"
    data = ext4_block(image, "/SYSVOID.TXT", 1)
    journal = ext4_block(image, "<8>", 0)
    with image.open("rb") as disk:
        disk.seek(1024)
        superblock = bytearray(disk.read(1024))
        disk.seek(journal * 4096)
        header = bytearray(disk.read(1024))

    sequence, = struct.unpack_from(">I", header, 24)
    struct.pack_into(">II", header, 24, (sequence + 1) & 0xFFFFFFFF, 0)
    struct.pack_into(">I", header, 0xFC, 0)
    struct.pack_into(">I", header, 0xFC, crc32c(header))

    flags, = struct.unpack_from("<I", superblock, 0x60)
    struct.pack_into("<I", superblock, 0x60, flags & ~4)
    struct.pack_into("<I", superblock, 0x3FC, crc32c(superblock[:0x3FC]))
    offset = EXT4_START * 512
    before_clear = [(offset + data * 4096, JOURNAL_PAYLOAD), (offset + journal * 4096, header)]
    return digest_with_changes(path, before_clear), digest_with_changes(path, [*before_clear, (offset + 1024, superblock)])


def make_ext4_trim_fixture(image: Path, mode: str) -> int:
    if mode == "ext4-trim-allocated":
        return ext4_block(image, "/SYSVOID.TXT", 1)
    report = subprocess.check_output(
        [ext4_tool("debugfs"), "-R", f"testb {FREE_EXT4_BLOCK}", str(image)],
        text=True,
    )
    if f"Block {FREE_EXT4_BLOCK} not in use" not in report:
        raise SystemExit("The chosen ext4 fixture block is not free")
    with image.open("r+b") as disk:
        disk.seek(FREE_EXT4_BLOCK * 4096)
        disk.write(bytes([0x79]) * 4096)
        if mode == "ext4-trim-checksum":
            disk.seek(4096)
            descriptor = disk.read(64)
            low, = struct.unpack_from("<I", descriptor, 0)
            high, = struct.unpack_from("<I", descriptor, 0x20)
            disk.seek(((high << 32) | low) * 4096 + FREE_EXT4_BLOCK // 8)
            value = disk.read(1)[0]
            disk.seek(-1, 1)
            disk.write(bytes([value ^ (1 << (FREE_EXT4_BLOCK % 8))]))
    return FREE_EXT4_BLOCK


def verify_ext4_write(work: Path, replacement: bytes = EXT4_REPLACEMENT) -> None:
    partition = work / "ext4-after.img"
    with (work / "nvme.img").open("rb") as disk:
        disk.seek(EXT4_START * 512)
        partition.write_bytes(disk.read(EXT4_SECTORS * 512))
    subprocess.run([ext4_tool("e2fsck"), "-fn", str(partition)], check=True)
    extracted = work / "sysvoid-after.txt"
    subprocess.run(
        [ext4_tool("debugfs"), "-R", "dump /SYSVOID.TXT sysvoid-after.txt", str(partition)],
        cwd=work, check=True,
    )
    expected = bytearray((work / "ext4-source" / "SYSVOID.TXT").read_bytes())
    expected[EXT4_FILE_OFFSET:EXT4_FILE_OFFSET + len(replacement)] = replacement
    if extracted.read_bytes() != expected:
        raise SystemExit("debugfs extracted unexpected file contents after the guest write")


def make_ext4_fixture(work: Path, sectors: int, damage: str | None, *, groups: bool = False) -> Path:
    mke2fs = ext4_tool("mke2fs")
    e2fsck = ext4_tool("e2fsck")
    root = work / "ext4-source"
    root.mkdir()
    (root / "SYSVOID.TXT").write_bytes(
        bytes(((index * 41) & 0xff) ^ (index // 4096) ^ 0x5A for index in range(8193))
    )
    nested = root / "system" / "config"
    nested.mkdir(parents=True)
    (nested / "probe.dat").write_bytes((root / "SYSVOID.TXT").read_bytes())
    image = work / "ext4.img"
    with image.open("wb") as disk:
        disk.truncate(sectors * 512)
    subprocess.run(
        [
            mke2fs, "-q", "-t", "ext4", "-b", "4096", "-I", "256", "-m", "0", *(["-g", "1024"] if groups else []),
            "-O", "none,has_journal,filetype,extent,64bit,metadata_csum",
            "-E", "lazy_itable_init=0,lazy_journal_init=0", "-d", str(root), str(image),
        ],
        check=True,
    )
    # Source scratch files belong to the host executor user. The system tree
    # inside an OS image must instead be explicitly owned by the system identity.
    ownership = work / "ext4-ownership.txt"
    ownership.write_text("\n".join(f"set_inode_field /{path} {field} 0" for path in ("system", "system/config", "system/config/probe.dat") for field in ("uid", "gid"))+"\n")
    subprocess.run([ext4_tool("debugfs"), "-w", "-f", str(ownership), str(image)], check=True, stdout=subprocess.DEVNULL)
    subprocess.run([e2fsck, "-fn", str(image)], check=True)
    if damage is not None:
        corrupt_ext4_checksum(image, damage)
    return image


def corrupt_ext4_checksum(image: Path, damage: str) -> None:
    with image.open("r+b") as disk:
        if damage == "superblock":
            offset = 1024 + 0x3FC
        elif damage == "group":
            offset = 4096 + 0x1E
        else:
            # The fixture's root inode (2) is in the first group's table.
            disk.seek(4096)
            descriptor = disk.read(64)
            low, = struct.unpack_from("<I", descriptor, 8)
            high, = struct.unpack_from("<I", descriptor, 0x28)
            inode = ((high << 32) | low) * 4096 + 256
            if damage == "inode":
                offset = inode + 0x7C
            else:
                disk.seek(inode + 0x28 + 12)
                extent = disk.read(12)
                high, low = struct.unpack_from("<HI", extent, 6)
                offset = ((high << 32) | low) * 4096 + 4092
        disk.seek(offset)
        byte = disk.read(1)[0]
        disk.seek(offset)
        disk.write(bytes([byte ^ 1]))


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


def interrupt_after_checkpoint(command: list[str], work: Path, log: Path, expected: bytes, marker: bytes = JOURNAL_CHECKPOINT) -> None:
    with subprocess.Popen(command, cwd=work, stdin=subprocess.PIPE, stdout=subprocess.DEVNULL) as vm:
        try:
            deadline = time.monotonic() + (300 if "accounts" in mode else 60)
            output = b""
            while time.monotonic() < deadline and vm.poll() is None:
                if log.exists():
                    output = log.read_bytes()
                if marker in output:
                    vm.kill()
                    vm.wait(timeout=10)
                    break
                time.sleep(0.05)
            else:
                raise SystemExit("JBD2 checkpoint was not reached:\n" + output.decode(errors="replace"))
        finally:
            if vm.poll() is None:
                vm.kill()
                vm.wait(timeout=10)

    with (work / "nvme.img").open("rb") as disk:
        if hashlib.file_digest(disk, "sha256").digest() != expected:
            raise SystemExit("Journal checkpoint did not persist or altered an unexpected block")
    log.unlink()


def smoke(
    qemu: str, code: Path, variables: Path, image: Path, program: Path, mode: str,
    iso: Path | None = None, iso_usb: bool = False, ext4_damage: str = "superblock",
    interrupt_image: Path | None = None, recovery_image: Path | None = None,
    firmware_net: bool = False, native_net: bool = False,
) -> None:
    with tempfile.TemporaryDirectory(prefix="sysvoid-") as directory, ExitStack() as stack:
        work = Path(directory)
        ipv4_only = native_net and os.environ.get("SYSVOID_TEST_IPV4_ONLY")=="1"
        peer = stack.enter_context(Peer(ipv4_only=ipv4_only)) if native_net else None
        installed = os.environ.get("SYSVOID_TEST_INSTALLED_NVME") == "1"
        protected_disk = None
        protected_digest = None
        if installed and (iso is None or iso_usb or mode != "normal" or native_net or firmware_net):
            raise SystemExit("Installed disk fixture requires an ordinary offline raw boot image")
        if iso is not None:
            shutil.copyfile(iso, work / "boot.iso")
            if installed:
                # A writable decoy represents the other NVMe. Never attach a host disk.
                protected_disk = work / "protected-other.img"
                protected_disk.write_bytes(bytes(range(256)) * 65536)
                protected_digest = hashlib.sha256(protected_disk.read_bytes()).digest()
                boot_media = [
                    "-drive", "if=none,id=otherdisk,format=raw,file=protected-other.img",
                    "-device", "nvme,drive=otherdisk,serial=protected-other",
                    "-drive", "if=none,id=bootdisk,format=raw,file=boot.iso",
                    "-device", "nvme,drive=bootdisk,serial=sysvoid-install-fixture,bootindex=1",
                ]
            elif iso_usb:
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
            shutil.copyfile(interrupt_image or image, boot / "BOOTX64.EFI")
            if mode not in ("exception", "missing"):
                executable = boot.parent / "SYSVOID" / "BOOTCHK.ELF"
                executable.parent.mkdir()
                if mode in ("file-syscalls-abort", "file-syscalls-accounts-abort", *FILE_RECOVERY_MODES):
                    payload=program.read_bytes()
                    marker=b"SYSVOID FILE ABORT AFTER UNLINK"+bytes(1)
                    if payload.count(marker)!=1: raise SystemExit("Missing unique guest-abort test marker")
                    executable.write_bytes(payload.replace(marker,marker[:-1]+bytes([3 if "invalid" in mode else 4 if "divide" in mode else 2 if "recovery" in mode else 1])))
                else:
                    shutil.copyfile(program, executable)
            boot_media = ["-drive", "format=raw,file=fat:rw:esp"]
        nvme_media = []
        expected_disk_digest = None
        interrupted_digest = None
        outside_digest = None
        if mode in NVME_MODES:
            path = work / "nvme.img"
            make_nvme_fixture(path, mode, ext4_damage)
            writable = mode in (*WRITE_MODES, *WRITE_GUARD_MODES)
            if mode == "ext4-journal-retire":
                interrupted_digest, expected_disk_digest = retirement_digests(path)
            elif mode in MUTATION_MODES:
                outside_digest = outside_root_digest(path)
            elif writable:
                expected_disk_digest = expected_write_digest(path, mode)
            elif mode in JOURNAL_MODES:
                with path.open("rb") as disk:
                    expected_disk_digest = hashlib.file_digest(disk, "sha256").digest()
            access = "cache=writeback" if writable else "readonly=on"
            if mode in (*TRIM_MODES, "nvme-trim-guard", "ext4-trim", *MUTATION_MODES, *EXT4_TRIM_FAILURES):
                access += ",discard=unmap"
            serial = "sysvoid-write-test" if writable else "sysvoid-test"
            nvme_media = [
                "-drive", f"if=none,id=nvme-disk,format=raw,{access},file=nvme.img",
                "-device", f"nvme,drive=nvme-disk,serial={serial}",
            ]
        shutil.copyfile(code, work / "code.fd")
        shutil.copyfile(variables, work / "vars.fd")
        log = work / "serial.log"

        command = [
            qemu, "-machine", "q35,accel=tcg", "-m", "256M",
            *(["-device","intel-iommu"] if os.environ.get("SYSVOID_TEST_DMAR")=="1" else []),
            *(["-cpu","max"] if mode=="win32-desktop" else []),
            "-drive", "if=pflash,format=raw,readonly=on,file=code.fd",
            "-drive", "if=pflash,format=raw,file=vars.fd",
            *boot_media,
            *nvme_media,
            "-vga", "std", "-display", "none",
            *(["-device","virtio-gpu-pci,id=svgpu"] if mode in ("virtio-gpu","virtio-scanout", "virtio-depth", "virtio-texture", "virtio-perspective", "virtio-clipping","virtio-d3present","virtio-d3frames") else []),
            "-serial", "file:serial.log",
            *(["-chardev","socket,id=svack,path=svack.sock,server=on,wait=off","-serial","chardev:svack"] if mode in ("virtio-scanout","virtio-depth", "virtio-texture", "virtio-perspective", "virtio-clipping","virtio-d3present","virtio-d3frames") else []),
            "-monitor", "none", "-qmp", "stdio",
            *(["-netdev","user,id=svnet,restrict=on,ipv6=on,bootfile=sysvoid-dhcp-fixture","-device","e1000,netdev=svnet"] if firmware_net else ["-netdev",f"socket,id=svnet,connect=127.0.0.1:{peer.port}","-device","e1000,netdev=svnet,addr=02.0,mac=52:54:00:53:56:01,romfile="] if native_net else ["-nic","none"]), "-no-reboot",
        ]
        if mode == "ext4-journal-write":
            assert expected_disk_digest is not None
            interrupt_after_checkpoint(command, work, log, expected_disk_digest)
        if mode in JOURNAL_PUBLISH:
            assert expected_disk_digest is not None and recovery_image is not None
            marker = JOURNAL_PREPARED if "prepare" in mode else JOURNAL_PUBLISHED
            interrupt_after_checkpoint(command, work, log, expected_disk_digest, marker)
            shutil.copyfile(recovery_image, boot / "BOOTX64.EFI")
            # The reference tool must recover precisely the same durable log.
            reference = work / "published-ext4.img"
            with (work / "nvme.img").open("rb") as source, reference.open("wb") as destination:
                source.seek(EXT4_START * 512)
                destination.write(source.read(EXT4_SECTORS * 512))
            result = subprocess.run([ext4_tool("e2fsck"), "-fy", str(reference)], check=False)
            if result.returncode not in (0, 1):
                raise SystemExit("e2fsck rejected the kernel-written journal")
            subprocess.run([ext4_tool("e2fsck"), "-fn", str(reference)], check=True)
            extracted = work / "published.txt"
            subprocess.run([ext4_tool("debugfs"), "-R", f"dump /SYSVOID.TXT {extracted}", str(reference)], check=True)
            expected = bytearray((work / "ext4-source" / "SYSVOID.TXT").read_bytes())
            if "publish" in mode:
                expected[4096:8192] = JOURNAL_PAYLOAD
                if mode.endswith("-multi"):
                    expected[:4096] = MULTI_PAYLOAD
            if extracted.read_bytes() != expected:
                raise SystemExit("e2fsck replay of the kernel-written journal differs")
        if mode == "ext4-journal-retire":
            assert interrupted_digest is not None
            interrupt_after_checkpoint(command, work, log, interrupted_digest, JOURNAL_RETIRED)
            shutil.copyfile(image, boot / "BOOTX64.EFI")
        with subprocess.Popen(
            command, cwd=work, stdin=subprocess.PIPE, stdout=subprocess.PIPE
        ) as process:
            try:
                deadline = time.monotonic() + (300 if firmware_net or "accounts" in mode or mode=="win32-desktop" else 60)
                output = b""
                desktop_stage=0
                desktop_keys=[]
                next_key=0.0
                key_sent = False
                mouse_sent = False
                scanout_requested=0
                scanout_verified=0
                scanout_count=4 if mode=="virtio-d3frames" else 3 if mode=="virtio-d3present" else 1
                while time.monotonic() < deadline:
                    if log.exists():
                        output = log.read_bytes()
                    if mode in ("win32-input", "win32-mouse", "win32-compositor") and not key_sent and b"sysVoid: GUI keyboard input ready after first presentation" in output:
                        commands = [{"execute":"qmp_capabilities"}, {"execute":"human-monitor-command","arguments":{"command-line":"sendkey b"}}]
                        assert process.stdin is not None
                        process.stdin.write(("\n".join(map(json.dumps,commands))+"\n").encode())
                        process.stdin.flush()
                        key_sent = True
                    if mode in ("win32-mouse", "win32-compositor") and not mouse_sent and b"sysVoid: GUI mouse input ready after keyboard update" in output:
                        commands = [{"execute":"human-monitor-command","arguments":{"command-line":"mouse_move 8 6"}},{"execute":"human-monitor-command","arguments":{"command-line":"mouse_button 1"}}]
                        assert process.stdin is not None
                        process.stdin.write(("\n".join(map(json.dumps,commands))+"\n").encode())
                        process.stdin.flush()
                        mouse_sent = True
                    if mode=="win32-desktop":
                        def qmp(command):
                            assert process.stdin is not None
                            process.stdin.write((json.dumps(command)+"\n").encode())
                            process.stdin.flush()
                        now=time.monotonic()
                        password=list("testpassword1234")
                        if not desktop_keys and now>=next_key:
                            if desktop_stage==0 and b"account UI setup ready" in output:
                                qmp({"execute":"qmp_capabilities"})
                                desktop_keys=list("demo")+["tab"]+password+["tab"]+password+["ret"]
                                desktop_stage=1
                            elif desktop_stage==1 and b"account UI account created" in output:
                                desktop_keys=password+["ret"];desktop_stage=2
                            elif desktop_stage==2 and b"account UI authenticated uid=" in output:
                                desktop_keys=["f1","w","ret"];desktop_stage=3
                            elif desktop_stage==3 and b"desktop Windows Applications manager opened" in output:
                                desktop_keys=["i"];desktop_stage=4
                            elif desktop_stage==4 and b"desktop GUI package installed by authenticated administrator" in output:
                                desktop_keys=["ret"];desktop_stage=5
                            elif desktop_stage==5 and b"desktop GUI application visible" in output:
                                desktop_keys=["up"];desktop_stage=6
                            elif desktop_stage==6 and output.count(b"desktop GUI presentation geometry changed")==1:
                                desktop_keys=["pgup"];desktop_stage=7
                            elif desktop_stage==7 and output.count(b"desktop GUI presentation geometry changed")==2:
                                desktop_keys=["b"];desktop_stage=8
                            elif desktop_stage==8 and b"desktop GUI application responded to keyboard" in output:
                                qmp({"execute":"screendump","arguments":{"filename":"desktop-app.ppm"}})
                                desktop_stage=9;next_key=now+1.0
                            elif desktop_stage==9 and (work/"desktop-app.ppm").exists():
                                desktop_keys=["esc"];desktop_stage=10
                            elif desktop_stage==10 and b"desktop GUI manager resumed after application exit" in output:
                                desktop_keys=["esc","esc"];desktop_stage=11
                            elif desktop_stage==11 and b"account UI logged out" in output:
                                desktop_keys=["f10"];desktop_stage=12
                        if desktop_keys and now>=next_key:
                            key=desktop_keys.pop(0)
                            qmp({"execute":"human-monitor-command","arguments":{"command-line":f"sendkey {key} 80"}})
                            next_key=now+0.4
                    if mode=="win32-desktop" and b"sysVoid: file syscall test failed:" in output:
                        raise SystemExit("Desktop startup failed:\n"+output.decode(errors="replace"))
                    if mode in ("virtio-scanout","virtio-depth", "virtio-texture", "virtio-perspective", "virtio-clipping","virtio-d3present","virtio-d3frames") and scanout_requested==scanout_verified and scanout_requested<scanout_count and output.count(b"sysVoid: virtio GPU scanout ready for independent capture")>scanout_requested:
                        commands=([{"execute":"qmp_capabilities"}] if scanout_requested==0 else [])+[{"execute":"screendump","arguments":{"filename":f"virtio-scanout-{scanout_requested}.ppm","device":"svgpu","head":0}}]
                        assert process.stdin is not None
                        process.stdin.write(("\n".join(map(json.dumps,commands))+"\n").encode())
                        process.stdin.flush()
                        scanout_requested+=1
                    if mode in ("virtio-scanout","virtio-depth", "virtio-texture", "virtio-perspective", "virtio-clipping","virtio-d3present","virtio-d3frames") and scanout_requested>scanout_verified:
                        capture=work/f"virtio-scanout-{scanout_verified}.ppm"
                        if capture.exists():
                            raw=capture.read_bytes()
                            # QEMU PPM has a three-line header. Wait for the
                            # complete pixel payload before acknowledging.
                            parts=raw.split(b"\n",3)
                            if len(parts)==4:
                                if parts[:3]!=[b"P6",b"64 64",b"255"]:
                                    raise SystemExit(f"Unexpected virtio scanout header: {parts[:3]}")
                                pixels=parts[3]
                                if len(pixels)==64*64*3:
                                    for y in range(64):
                                        for x in range(64):
                                            sx,sy=x//2,y//2
                                            if mode in ("virtio-d3present","virtio-d3frames") and scanout_verified==scanout_count-1:
                                                expected=(((sx+8)*255+16)//32,((sy+4)*255+16)//32,128) if sx>=4 and sy>=4 and sx+sy<=27 else (0,0,0)
                                            elif mode in ("virtio-d3present","virtio-d3frames") and scanout_verified==scanout_count-2:
                                                expected=(min(255,((sx+8)*255+16)//32),min(255,((sy+4)*255+16)//32),128) if sx>=4 and sy>=4 and sx+sy<=27 else (8,16,32)
                                            elif mode=="virtio-d3frames" and scanout_verified==1:
                                                expected=(33,171,101) if sx>=8 and sy>=8 and sx+sy<=31 else (0,0,0)
                                            elif mode in ("virtio-d3present","virtio-d3frames"):
                                                expected=(86,52,18) if sx>=4 and sy>=4 and sx+sy<=27 else (0,0,0)
                                            elif mode=="virtio-clipping":
                                                expected=((sx+8)//2,(sy-4)//2,128) if sy>=4 and sx+sy<=27 else (8,16,32)
                                            elif mode=="virtio-perspective":
                                                if sx>=4 and sy>=4 and sx+sy<=23:
                                                    dx,dy=2*(sx-4)+1,2*(sy-4)+1
                                                    expected=(16*dx//(64-dx),32*dy//(64-dx),128)
                                                else:
                                                    expected=(8,16,32)
                                            elif mode=="virtio-texture":
                                                expected=(sx-4,sy-4,128) if sx>=4 and sy>=4 and sx+sy<=23 else (8,16,32)
                                            elif mode=="virtio-depth":
                                                far=sx>=4 and sy>=4 and sx+sy<=27
                                                near=sx>=12 and sy>=4 and sx+sy<=31
                                                expected=(32+4*sx,16+4*sy,128) if near and (not far or sx<20) else (255,0,0) if far else (8,16,32)
                                            else:
                                                expected=(32+4*sx,16+4*sy,128) if sx>=4 and sy>=4 and sx+sy<=27 else (8,16,32)
                                            at=(y*64+x)*3
                                            if pixels[at:at+3]!=bytes(expected):
                                                raise SystemExit(f"virtio GPU scanout mismatch at {x},{y}")
                                    with socket.socket(socket.AF_UNIX,socket.SOCK_STREAM) as ack:
                                        ack.settimeout(3)
                                        ack.connect(str(work/"svack.sock"))
                                        ack.sendall(b"K")
                                    scanout_verified+=1
                                    print("PASS: independent virtio GPU scanout screenshot verifies all 4096 pixels")
                    outcome = boot_outcome(output, mode, ext4_damage)
                    markers = (KERNEL, EXCEPTIONS, MEMORY, GRAPHICS, PCI_DISPLAY, PCI_STORAGE)
                    if mode not in NVME_FAILURE_MODES:
                        markers += (TIMER, b"sysVoid: owned kernel stack and boundary canary verified")
                    if mode in ("virtio-gpu","virtio-scanout", "virtio-depth", "virtio-texture", "virtio-perspective", "virtio-clipping","virtio-d3present","virtio-d3frames"):
                        markers=tuple(m for m in markers if m!=GRAPHICS)
                    if mode in ("win32-d3blend","virtio-d3present"):
                        markers += (b"sysVoid: bounded DirectX shader container structure and malformed range rejection verified",\
                                    b"sysVoid: bounded SM6 signature rows and private float4 linkage verified",\
                                    b"sysVoid: bounded LLVM bitstream record decoding and malformed block rejection verified",\
                                    b"sysVoid: private float4 shader stage input output and RGBA8 conversion verified",\
                                    b"sysVoid: programmed software triangle pixel readback and transactional shader failure verified",\
                                    b"sysVoid: private programmed D3D12 RGBA8 backing and stale target rejection verified",\
                                    b"sysVoid: private programmed pipeline lifetime command rollback and frame capture verified")
                    if mode in ("virtio-d3present","virtio-d3frames"):
                        markers += (b"sysVoid: captured programmable shader frame transferred without scanout reset",\
                                    b"sysVoid: trusted scheduler captured committed PE programmed shader frame",\
                                    b"sysVoid: captured PE programmed shader frame transferred without scanout reset",\
                                    b"sysVoid: two isolated PE programmed shader clients verified bytecode ownership distinct RGBA pixels and stale pipeline rejection")
                        markers += tuple(f"task 0x{pid:016x} exited with status=0x{pid:016x}".encode() for pid in (0x6901,0x6902))
                    if outcome and all(marker in output for marker in markers):
                        if mode in ("virtio-gpu","virtio-scanout", "virtio-depth", "virtio-texture", "virtio-perspective", "virtio-clipping","virtio-d3present","virtio-d3frames"):
                            if mode in ("virtio-scanout","virtio-depth", "virtio-texture", "virtio-perspective", "virtio-clipping","virtio-d3present","virtio-d3frames") and scanout_verified!=scanout_count:
                                raise SystemExit("virtio scanout screenshot was not independently verified")
                            # No GOP requirement here: the separate win32-render
                            # test independently qualifies the software screenshot.
                            requests=b'{"execute":"quit"}\n' if mode in ("virtio-scanout","virtio-depth", "virtio-texture", "virtio-perspective", "virtio-clipping","virtio-d3present","virtio-d3frames") else b'{"execute":"qmp_capabilities"}\n{"execute":"quit"}\n'
                            replies,_=process.communicate(input=requests,timeout=10)
                            if any("error" in json.loads(line) for line in replies.splitlines()):
                                raise SystemExit("headless GPU VM shutdown failed")
                        else:
                            verify_display(process, work / "screen.ppm", mode)
                        if expected_disk_digest is not None:
                            with (work / "nvme.img").open("rb") as disk:
                                if hashlib.file_digest(disk, "sha256").digest() != expected_disk_digest:
                                    raise SystemExit("Host-side NVMe disk contents differ from the expected image")
                        if mode in MUTATION_MODES:
                            if outside_root_digest(work / "nvme.img") != outside_digest:
                                raise SystemExit("Filesystem operations changed sectors outside the root partition")
                            verify_ext4_write(work, b"")
                            if mode=="win32-desktop":
                                partition=work/"ext4-after.img"
                                extracted=work/"desktop-demo.exe"
                                subprocess.run([ext4_tool("debugfs"),"-R",f'dump "/win32/program files/sysvoid-gui/demo.exe" {extracted}',str(partition)],check=True)
                                if extracted.read_bytes()!=(ROOT/"target/pe-fixture/win32/desktop-demo.exe").read_bytes():
                                    raise SystemExit("installed GUI executable bytes differ from original build")
                                metadata=subprocess.check_output([ext4_tool("debugfs"),"-R",'stat "/win32/program files/sysvoid-gui/demo.exe"',str(partition)])
                                if b"Mode:  0555" not in metadata or not re.search(rb"User:\s+0\b",metadata):
                                    raise SystemExit("GUI executable protection mismatch")
                            if mode in ("win32-disk", "win32-write", "win32-registry-disk", "win32-install", "win32-dynamic", "win32-user32", "win32-gdi32", "win32-present", "win32-input", "win32-mouse", "win32-compositor", "win32-dxgi", "win32-d3objects", "win32-d3queue", "win32-d3resource", "win32-d3copy", "win32-d3view", "win32-d3root", "win32-d3draw", "win32-d3indexed", "win32-d3rtv", "win32-d3viewport", "win32-d3depth", "win32-d3stencil", "win32-d3blend", "win32-render", "virtio-gpu", "virtio-scanout", "virtio-depth", "virtio-texture", "virtio-perspective", "virtio-clipping","virtio-d3present","virtio-d3frames"):
                                partition = work / "ext4-after.img"
                                extracted = work / "win32-readme.txt"
                                subprocess.run([ext4_tool("debugfs"), "-R", f"dump /win32/readme.txt {extracted}", str(partition)], check=True)
                                if extracted.read_bytes() != b"sysVoid file\n":
                                    raise SystemExit("C drive content not persisted")
                                for name in ("windows", "windows/system32", "program files", "programdata", "users", "temp"):
                                    metadata = subprocess.check_output([ext4_tool("debugfs"), "-R", f'stat "/win32/{name}"', str(partition)])
                                    if b"Type: directory" not in metadata or b"Mode:  0755" not in metadata:
                                        raise SystemExit(f"C drive directory missing or wrong mode: {name}")
                            if mode in ("win32-write", "win32-registry-disk", "win32-install", "win32-dynamic", "win32-user32", "win32-gdi32", "win32-present", "win32-input", "win32-mouse", "win32-compositor", "win32-dxgi", "win32-d3objects", "win32-d3queue", "win32-d3resource", "win32-d3copy", "win32-d3view", "win32-d3root", "win32-d3draw", "win32-d3indexed", "win32-d3rtv", "win32-d3viewport", "win32-d3depth", "win32-d3stencil", "win32-d3blend", "win32-render", "virtio-gpu", "virtio-scanout", "virtio-depth", "virtio-texture", "virtio-perspective", "virtio-clipping","virtio-d3present","virtio-d3frames"):
                                for user, pid in ((1, 0x4701), (2, 0x4702)):
                                    extracted = work / f"win32-user{user}.bin"
                                    subprocess.run([ext4_tool("debugfs"), "-R", f"dump /win32/users/user{user}/app/data.bin {extracted}", str(partition)], check=True)
                                    if extracted.read_bytes() != struct.pack("<I", pid):
                                        raise SystemExit("Win32 guest write did not persist")
                            if mode == "win32-registry-disk":
                                import zlib
                                for i in range(2):
                                    uid = 1000+i
                                    extracted = work / f"registry-{uid}.svr"
                                    path = f"/system/registry/user{uid}.svr"
                                    subprocess.run([ext4_tool("debugfs"), "-R", f"dump {path} {extracted}", str(partition)], check=True)
                                    raw = extracted.read_bytes()
                                    magic, owner, keys, values, length, crc = struct.unpack("<8sIHHII", raw[:24])
                                    if (magic, owner, keys, values, length, crc) != (b"SVREG001", uid, 3, 1, len(raw)-24, zlib.crc32(raw[24:])):
                                        raise SystemExit("registry snapshot header or checksum mismatch")
                                    # Independently verify exact canonical payload from the original PE.
                                    expected = b"".join(struct.pack("<H", len(k)) + k for k in (b"", b"software", b"software\\sysvoid"))
                                    expected += struct.pack("<HHIH", 2, 3, 4, 4) + b"pid" + struct.pack("<I",0x4801+i)
                                    if raw[24:] != expected:
                                        raise SystemExit("registry snapshot persisted wrong content")
                            if mode in ("win32-install", "win32-dynamic", "win32-user32", "win32-gdi32", "win32-present", "win32-input", "win32-mouse", "win32-compositor", "win32-dxgi", "win32-d3objects", "win32-d3queue", "win32-d3resource", "win32-d3copy", "win32-d3view", "win32-d3root", "win32-d3draw", "win32-d3indexed", "win32-d3rtv", "win32-d3viewport", "win32-d3depth", "win32-d3stencil", "win32-d3blend", "win32-render", "virtio-gpu", "virtio-scanout", "virtio-depth", "virtio-texture", "virtio-perspective", "virtio-clipping","virtio-d3present","virtio-d3frames"):
                                for name in ("parent", "child"):
                                    extracted = work / f"installed-{name}.exe"
                                    path = f"/win32/program files/sysvoid/{name}.exe"
                                    subprocess.run([ext4_tool("debugfs"), "-R", f'dump "{path}" {extracted}', str(partition)], check=True)
                                    expected = ROOT / f"target/pe-fixture/win32/spawn-{name}.exe"
                                    if extracted.read_bytes() != expected.read_bytes():
                                        raise SystemExit("installed executable differs from original build")
                        if mode == "ext4-write":
                            verify_ext4_write(work)
                        if mode == "ext4-trim":
                            verify_ext4_write(work, b"")
                        if mode == "ext4-journal-retire":
                            verify_ext4_write(work, JOURNAL_PAYLOAD)
                        if mode not in NVME_FAILURE_MODES:
                            print("PASS: three local APIC timer interrupts and PCI display/storage inventory")
                        if os.environ.get("SYSVOID_TEST_WIDE_USER")=="1":
                            if b"sysVoid: sparse 512 MiB user aperture cross-leaf isolation verified" not in output:
                                raise SystemExit("Wide user address-space oracle missing")
                            print("PASS: sparse multi-leaf mapping, cross-leaf copy and permission guards")
                        if installed:
                            if b"SVDBG1 userspace=launch" not in output:
                                raise SystemExit("Installed disk did not reach userspace launch")
                            if os.environ.get("SYSVOID_REQUIRE_INSTALLED_ROOT")=="1" and b"SVDBG1 storage=installed-root-verified" not in output:
                                raise SystemExit("Installed root read-only verification failed:\n"+output.decode(errors="replace"))
                            print("PASS: standalone EFI boot from installed NVMe fixture")
                        if os.environ.get("SYSVOID_TEST_DMAR")=="1":
                            if b"SVDBG1 net=intel-dmar-discovered" not in output:
                                raise SystemExit("Intel DMAR discovery oracle missing:\n"+output.decode(errors="replace"))
                            print("PASS: firmware-described Intel DMA remapper discovered, no activation")
                        if ipv4_only:
                            if peer is None or not peer.rs_seen.is_set() or not peer.dhcp_offer.is_set() or not peer.dhcp_ack.is_set():
                                raise SystemExit("IPv4 fallback peer did not observe complete ordered negotiation")
                            for marker in (b"sysVoid: native QEMU NIC IPv6 discovery timed out; IPv4 fallback selected",b"sysVoid: native QEMU NIC IPv4 DHCP tentative lease verified",b"sysVoid: native QEMU NIC stopped and DMA disabled"):
                                if marker not in output:
                                    raise SystemExit("IPv4 fallback oracle missing: "+str(marker))
                            print("PASS: native isolated IPv4 fallback after IPv6 timeout; tentative DHCP lease")
                        elif native_net:
                            if peer is None or not peer.exchanged.is_set() or not peer.neighbor_exchanged.is_set() or not peer.dns_exchanged.is_set() or not peer.tcp_exchanged.wait(timeout=1) or not peer.payload_exchanged.wait(timeout=1):
                                raise SystemExit("Host peer did not independently validate solicitation, DNS query, TCP handshake and payload acknowledgment")
                            for marker in (b"sysVoid: native QEMU NIC TX descriptor completed",b"sysVoid: native QEMU NIC IPv6 router advertisement received",b"sysVoid: native QEMU NIC IPv6 neighbor resolution verified",b"sysVoid: native QEMU NIC IPv6 UDP DNS AAAA exchange verified",b"sysVoid: native QEMU NIC IPv6 TCP active-open handshake sent",b"sysVoid: native QEMU NIC IPv6 TCP payload roundtrip verified",b"sysVoid: native QEMU NIC stopped and DMA disabled"):
                                if marker not in output:
                                    raise SystemExit("Native NIC oracle missing: "+str(marker))
                            print("PASS: post-handoff native emulated NIC IPv6 exchange")
                        if firmware_net:
                            from sysvoid_chat import parse_log
                            events = set(parse_log(output)["observed_events"])
                            if not events.intersection({"firmware_dhcp6_ok","firmware_dhcp4_ok"}):
                                raise SystemExit("No successful firmware DHCP transaction. Serial output:\n"+output.decode(errors="replace"))
                            if "firmware_pxe_stop_failed" in events:
                                raise SystemExit("Firmware network cleanup failed")
                            print("PASS: isolated firmware DHCP and normal post-handoff boot (not native networking)")
                        report_path = os.environ.get("SYSVOID_DEBUG_REPORT")
                        if report_path and mode == "normal" and iso_usb:
                            from sysvoid_chat import parse_log
                            report = parse_log(output)
                            required = {"boot_started","kernel_entered","memory_verified","firmware_display","stack_verified","timer_verified","userspace_launch_attempted"}
                            if not required.issubset(report["observed_events"]) or report["build"] != os.environ.get("SYSVOID_BUILD_SHA") or "kernel_panic" in report["observed_events"]:
                                raise SystemExit("Structured debugging report did not match the boot oracle")
                            Path(report_path).write_text(json.dumps(report, indent=2)+"\n")
                            print("PASS: structured diagnostic bridge observed the tested USB boot")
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
                if protected_disk is not None:
                    if hashlib.sha256(protected_disk.read_bytes()).digest() != protected_digest:
                        raise SystemExit("Protected second NVMe changed")
                    print("PASS: writable decoy NVMe remained byte-for-byte unchanged")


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
    parser.add_argument("--native-net", action="store_true", help="Isolated QEMU native e1000 test")
    parser.add_argument("--firmware-net", action="store_true", help="Opt-in isolated QEMU firmware DHCP qualification")
    expectation = parser.add_mutually_exclusive_group()
    expectation.add_argument("--expect-fault", dest="mode", action="store_const", const="exception",
                             help="Verify the exception-self-test build")
    expectation.add_argument("--expect-isolation-fault", dest="mode", action="store_const",
                             const="isolation", help="Verify the user-isolation-self-test build")
    expectation.add_argument("--expect-rejected-elf", dest="mode", action="store_const",
                             const="rejected", help="Verify that the supplied ELF is rejected")
    expectation.add_argument("--expect-missing-elf", dest="mode", action="store_const",
                             const="missing", help="Verify boot behavior without an ELF")
    expectation.add_argument("--expect-pe-nx", dest="mode", action="store_const", const="pe-nx", help="Verify PE data execution is denied")
    expectation.add_argument("--expect-pe-write", dest="mode", action="store_const", const="pe-write", help="Verify PE code writes are denied")
    expectation.add_argument("--expect-pe-guard", dest="mode", action="store_const", const="pe-guard", help="Verify PE stack guard faults")
    expectation.add_argument("--expect-pe-kernel-fault", dest="mode", action="store_const", const="pe-kernel-fault")
    expectation.add_argument("--expect-win32-registry-disk", dest="mode", action="store_const", const="win32-registry-disk")
    expectation.add_argument("--expect-win32-registry", dest="mode", action="store_const", const="win32-registry")
    expectation.add_argument("--expect-win32-write", dest="mode", action="store_const", const="win32-write")
    expectation.add_argument("--expect-win32-disk", dest="mode", action="store_const", const="win32-disk")
    expectation.add_argument("--expect-virtio-d3frames", dest="mode", action="store_const", const="virtio-d3frames")
    expectation.add_argument("--expect-virtio-d3present", dest="mode", action="store_const", const="virtio-d3present")
    expectation.add_argument("--expect-virtio-clipping", dest="mode", action="store_const", const="virtio-clipping")
    expectation.add_argument("--expect-virtio-perspective", dest="mode", action="store_const", const="virtio-perspective")
    expectation.add_argument("--expect-virtio-texture", dest="mode", action="store_const", const="virtio-texture")
    expectation.add_argument("--expect-virtio-depth", dest="mode", action="store_const", const="virtio-depth")
    expectation.add_argument("--expect-virtio-scanout", dest="mode", action="store_const", const="virtio-scanout")
    expectation.add_argument("--expect-virtio-gpu", dest="mode", action="store_const", const="virtio-gpu")
    expectation.add_argument("--expect-dxil-stage", dest="mode", action="store_const", const="dxil-stage")
    expectation.add_argument("--expect-win32-render", dest="mode", action="store_const", const="win32-render")
    expectation.add_argument("--expect-win32-d3blend", dest="mode", action="store_const", const="win32-d3blend")
    expectation.add_argument("--expect-win32-d3stencil", dest="mode", action="store_const", const="win32-d3stencil")
    expectation.add_argument("--expect-win32-d3depth", dest="mode", action="store_const", const="win32-d3depth")
    expectation.add_argument("--expect-win32-d3viewport", dest="mode", action="store_const", const="win32-d3viewport")
    expectation.add_argument("--expect-win32-d3rtv", dest="mode", action="store_const", const="win32-d3rtv")
    expectation.add_argument("--expect-win32-d3indexed", dest="mode", action="store_const", const="win32-d3indexed")
    expectation.add_argument("--expect-win32-d3draw", dest="mode", action="store_const", const="win32-d3draw")
    expectation.add_argument("--expect-win32-d3root", dest="mode", action="store_const", const="win32-d3root")
    expectation.add_argument("--expect-win32-d3view", dest="mode", action="store_const", const="win32-d3view")
    expectation.add_argument("--expect-win32-d3copy", dest="mode", action="store_const", const="win32-d3copy")
    expectation.add_argument("--expect-win32-d3resource", dest="mode", action="store_const", const="win32-d3resource")
    expectation.add_argument("--expect-win32-d3queue", dest="mode", action="store_const", const="win32-d3queue")
    expectation.add_argument("--expect-win32-d3objects", dest="mode", action="store_const", const="win32-d3objects")
    expectation.add_argument("--expect-win32-dxgi", dest="mode", action="store_const", const="win32-dxgi")
    expectation.add_argument("--expect-win32-desktop", dest="mode", action="store_const", const="win32-desktop")
    expectation.add_argument("--expect-win32-compositor", dest="mode", action="store_const", const="win32-compositor")
    expectation.add_argument("--expect-win32-mouse", dest="mode", action="store_const", const="win32-mouse")
    expectation.add_argument("--expect-win32-input", dest="mode", action="store_const", const="win32-input")
    expectation.add_argument("--expect-win32-present", dest="mode", action="store_const", const="win32-present")
    expectation.add_argument("--expect-win32-gdi32", dest="mode", action="store_const", const="win32-gdi32")
    expectation.add_argument("--expect-win32-user32", dest="mode", action="store_const", const="win32-user32")
    expectation.add_argument("--expect-win32-dynamic", dest="mode", action="store_const", const="win32-dynamic")
    expectation.add_argument("--expect-win32-install", dest="mode", action="store_const", const="win32-install")
    expectation.add_argument("--expect-win32-spawn", dest="mode", action="store_const", const="win32-spawn")
    expectation.add_argument("--expect-win32-files", dest="mode", action="store_const", const="win32-files")
    expectation.add_argument("--expect-win32-multi", dest="mode", action="store_const", const="win32-multi")
    expectation.add_argument("--expect-win32-env", dest="mode", action="store_const", const="win32-env")
    expectation.add_argument("--expect-win32-memory", dest="mode", action="store_const", const="win32-memory")
    expectation.add_argument("--expect-win32-process", dest="mode", action="store_const", const="win32-process")
    expectation.add_argument("--expect-pe-pair-fault", dest="mode", action="store_const", const="pe-pair-fault")
    expectation.add_argument("--expect-pe-pair", dest="mode", action="store_const", const="pe-pair")
    expectation.add_argument("--expect-pe-relocation", dest="mode", action="store_const", const="pe-relocation")
    expectation.add_argument("--expect-pe-recovery", dest="mode", action="store_const", const="pe-recovery")
    expectation.add_argument("--expect-pe-execution", dest="mode", action="store_const",
                             const="pe-execution", help="Verify original import-free PE probes in user mode")
    expectation.add_argument("--expect-pe-exports", dest="mode", action="store_const", const="pe-exports")
    expectation.add_argument("--expect-pe-imports", dest="mode", action="store_const", const="pe-imports")
    expectation.add_argument("--expect-pe-staging", dest="mode", action="store_const",
                             const="pe-staging", help="Verify data-only PE32+ staging; no Windows execution")
    expectation.add_argument("--expect-preemption", dest="mode", action="store_const",
                             const="preemption", help="Verify the preemption-self-test build")
    expectation.add_argument("--expect-nvme", dest="mode", action="store_const", const="nvme",
                             help="Verify a native read from a disposable emulated NVMe disk")
    expectation.add_argument("--expect-nvme-gpt-error", dest="mode", action="store_const",
                             const="nvme-gpt-error", help="Verify rejection of a corrupt GPT")
    expectation.add_argument("--expect-nvme-fat-error", dest="mode", action="store_const",
                             const="nvme-fat-error", help="Verify rejection of a cyclic FAT32 chain")
    expectation.add_argument("--expect-nvme-ext4-error", dest="mode", action="store_const",
                             const="nvme-ext4-error", help="Verify rejection of a bad ext4 checksum")
    parser.add_argument("--ext4-damage", choices=EXT4_ERRORS, default="superblock",
                        help="Choose the ext4 checksum to corrupt in the negative test")
    expectation.add_argument("--expect-nvme-write", dest="mode", action="store_const",
                             const="nvme-write", help="Verify a write and flush on a disposable NVMe image")
    expectation.add_argument("--expect-nvme-write-guard", dest="mode", action="store_const",
                             const="nvme-write-guard", help="Verify refusal to write without the fixture signature")
    expectation.add_argument("--expect-ext4-write", dest="mode", action="store_const",
                             const="ext4-write", help="Verify a guarded overwrite inside an existing ext4 file")
    expectation.add_argument("--expect-ext4-write-guard", dest="mode", action="store_const",
                             const="ext4-write-guard", help="Verify ext4 refuses writes without the fixture marker")
    expectation.add_argument("--expect-ext4-journal", dest="mode", action="store_const",
                             const="ext4-journal", help="Verify committed JBD2 recovery in memory")
    expectation.add_argument("--expect-ext4-journal-uncommitted", dest="mode", action="store_const",
                             const="ext4-journal-uncommitted", help="Verify ignoring uncommitted data")
    expectation.add_argument("--expect-ext4-journal-corrupt", dest="mode", action="store_const",
                             const="ext4-journal-corrupt", help="Verify rejection of corrupted journal data")
    expectation.add_argument("--expect-ext4-journal-tail", dest="mode", action="store_const",
                             const="ext4-journal-tail", help="Verify an uncommitted tail cannot overwrite committed data")
    expectation.add_argument("--expect-ext4-journal-write", dest="mode", action="store_const",
                             const="ext4-journal-write", help="Verify journal checkpoint persistence and repeat replay")
    expectation.add_argument("--expect-ext4-journal-retire", dest="mode", action="store_const",
                             const="ext4-journal-retire", help="Verify restart during journal retirement")
    for mode in JOURNAL_EXTRA:
        expectation.add_argument(f"--expect-{mode}", dest="mode", action="store_const", const=mode)
    for mode in FILE_CALL_MODES:
        expectation.add_argument(f"--expect-{mode}", dest="mode", action="store_const", const=mode)
    expectation.add_argument("--expect-ext4-mutation-groups", dest="mode", action="store_const", const="ext4-mutation-groups")
    expectation.add_argument("--expect-ext4-mutation", dest="mode", action="store_const", const="ext4-mutation")
    parser.add_argument("--recovery-image", type=Path, help="Read-only recovery EFI for journal publication tests")
    parser.add_argument("--interrupt-image", type=Path, help="EFI image that pauses after journal retirement")
    expectation.add_argument("--expect-nvme-trim", dest="mode", action="store_const",
                             const="nvme-trim", help="Verify discard of the disposable NVMe test range")
    expectation.add_argument("--expect-nvme-trim-guard", dest="mode", action="store_const",
                             const="nvme-trim-guard", help="Verify refusal to discard without the fixture marker")
    expectation.add_argument("--expect-nvme-trim-split", dest="mode", action="store_const",
                             const="nvme-trim-split", help="Verify deallocation split into four commands")
    expectation.add_argument("--expect-ext4-trim", dest="mode", action="store_const",
                             const="ext4-trim", help="Verify discard of a checksummed ext4 free block")
    expectation.add_argument("--expect-ext4-trim-allocated", dest="mode", action="store_const",
                             const="ext4-trim-allocated", help="Verify discard rejects an allocated ext4 block")
    expectation.add_argument("--expect-ext4-trim-checksum", dest="mode", action="store_const",
                             const="ext4-trim-checksum", help="Verify discard rejects a corrupt ext4 block bitmap")
    expectation.add_argument("--expect-ext4-trim-dirty", dest="mode", action="store_const",
                             const="ext4-trim-dirty", help="Verify discard rejects a volume pending journal recovery")
    expectation.add_argument("--expect-nvme-gpt-overlap", dest="mode", action="store_const",
                             const="nvme-gpt-overlap", help="Verify rejection of overlapping GPT partitions")
    expectation.add_argument("--expect-nvme-gpt-bounds", dest="mode", action="store_const",
                             const="nvme-gpt-bounds", help="Verify rejection of out-of-bounds GPT partitions")
    parser.set_defaults(mode="normal")
    args = parser.parse_args()
    if args.native_net and (args.firmware_net or args.mode != "normal" or args.iso is not None):
        parser.error("--native-net requires a staged native NIC test EFI")
    if args.firmware_net and (args.mode != "normal" or args.iso is not None):
        parser.error("--firmware-net requires a staged firmware-probe EFI and normal boot mode")
    if args.iso_usb and args.iso is None:
        parser.error("--iso-usb requires --iso")
    if args.mode == "ext4-journal-retire" and (args.interrupt_image is None or args.iso is not None):
        parser.error("journal retirement requires --interrupt-image and staged EFI files")
    if args.interrupt_image is not None and args.mode != "ext4-journal-retire":
        parser.error("--interrupt-image requires --expect-ext4-journal-retire")
    if args.mode in JOURNAL_PUBLISH:
        if args.recovery_image is None or not args.recovery_image.is_file() or args.iso is not None:
            parser.error("journal publication requires --recovery-image and staged EFI files")
    elif args.recovery_image is not None:
        parser.error("--recovery-image requires a journal publication test")
    executable = shutil.which(args.qemu)
    if executable is None:
        parser.error(f"QEMU executable not found: {args.qemu}")
    smoke(str(Path(executable).resolve()), args.code, args.vars, args.image, args.program, args.mode, args.iso, args.iso_usb, args.ext4_damage, args.interrupt_image, args.recovery_image, args.firmware_net, args.native_net)


if __name__ == "__main__":
    main()
