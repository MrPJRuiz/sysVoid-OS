"""Build and run the storage regression tests on disposable QEMU disks."""

import argparse
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("code", type=Path)
    parser.add_argument("vars", type=Path)
    parser.add_argument("--qemu", default="qemu-system-x86_64")
    parser.add_argument("--case", action="append", help="Run only the named case. Repeat to select several.")
    args = parser.parse_args()
    for label, path in (("OVMF code", args.code), ("OVMF variables", args.vars)):
        if not path.is_file():
            parser.error(f"{label} file does not exist: {path}")
    for executable in ("cargo", "mke2fs", "e2fsck", "debugfs", args.qemu):
        if shutil.which(executable) is None:
            parser.error(f"required executable is missing: {executable}")

    def run(*command: str) -> None:
        subprocess.run(command, cwd=ROOT, check=True)

    cases = {
        "file-fault-preemption-self-test": [("file-syscalls-recovery-preemption", []), ("file-syscalls-invalid-recovery-preemption", []), ("file-syscalls-divide-recovery-preemption", [])],
        "file-fault-recovery-self-test": [("file-syscalls-recovery", []), ("file-syscalls-recovery-groups", [])],
        "accounts-preemption-self-test": [("file-syscalls-accounts-preemption", [])],
        "accounts-self-test": [("file-syscalls-accounts", []), ("file-syscalls-accounts-abort", [])],
        "nvme-self-test": [
            ("nvme", []), ("nvme-gpt-bounds", []), ("nvme-gpt-overlap", []), ("nvme-gpt-error", []), ("nvme-fat-error", []),
            *(("nvme-ext4-error", ["--ext4-damage", kind])
              for kind in ("superblock", "group", "inode", "directory")),
        ],
        "file-syscall-self-test": [("file-syscalls-abort", []), ("file-syscalls", []), ("file-syscalls-groups", [])],
        "file-syscall-preemption-self-test": [("file-syscalls-preemption", []), ("file-syscalls-preemption-groups", [])],
        "ext4-mutation-self-test": [("ext4-mutation", []), ("ext4-mutation-groups", [])],
        "nvme-write-self-test": [("nvme-write", []), ("nvme-write-guard", [])],
        "ext4-write-self-test": [("ext4-write", []), ("ext4-write-guard", [])],
        "ext4-journal-self-test": [
            ("ext4-journal", []), ("ext4-journal-tail", []), ("ext4-journal-hole", []),
            ("ext4-journal-uncommitted", []), ("ext4-journal-corrupt", []),
            ("ext4-journal-target", []), ("ext4-journal-wrap", []), ("ext4-journal-sequence-wrap", []),
            ("ext4-journal-descriptor-corrupt", []), ("ext4-journal-commit-corrupt", []),
        ],
        "ext4-journal-publish-self-test": [
            ("ext4-journal-publish", ["--recovery-image", "target/ext4-journal-self-test/x86_64-unknown-uefi/release/sysvoid.efi"]),
            ("ext4-journal-publish-guard", []), ("ext4-journal-publish-nonempty", []),
        ],
        "ext4-journal-prepare-self-test": [("ext4-journal-prepare", ["--recovery-image", "target/ext4-journal-self-test/x86_64-unknown-uefi/release/sysvoid.efi"])],
        "ext4-journal-publish-multi-self-test": [("ext4-journal-publish-multi", ["--recovery-image", "target/ext4-journal-multi-self-test/x86_64-unknown-uefi/release/sysvoid.efi"])],
        "ext4-journal-prepare-multi-self-test": [("ext4-journal-prepare-multi", ["--recovery-image", "target/ext4-journal-multi-self-test/x86_64-unknown-uefi/release/sysvoid.efi"])],
        "ext4-journal-multi-self-test": [
            ("ext4-journal-multi", []), ("ext4-journal-multi-tail", []),
            ("ext4-journal-multi-duplicate", []), ("ext4-journal-multi-uncommitted", []), ("ext4-journal-multi-corrupt", []),
        ],
        "ext4-journal-write-self-test": [("ext4-journal-write", [])],
        "nvme-trim-self-test": [("nvme-trim", []), ("nvme-trim-guard", [])],
        "nvme-trim-split-self-test": [("nvme-trim-split", [])],
        "ext4-trim-self-test": [
            ("ext4-trim", []), ("ext4-trim-allocated", []),
            ("ext4-trim-checksum", []), ("ext4-trim-dirty", []),
        ],
    }
    retirement = "ext4-journal-retire"
    interrupt = "ext4-journal-retire-interrupt-self-test"
    cases[f"{retirement}-self-test"] = [
        (retirement, ["--interrupt-image", f"target/{interrupt}/x86_64-unknown-uefi/release/sysvoid.efi"]),
    ]
    available = {mode for tests in cases.values() for mode, _ in tests}
    selected = set(args.case or available)
    if unknown := selected - available:
        parser.error(f"unknown storage case: {', '.join(sorted(unknown))}")

    run(
        "cargo", "build", "--release", "--locked", "--offline",
        "--manifest-path", "apps/boot-check/Cargo.toml",
        "--target", "x86_64-unknown-none", "--target-dir", "target",
    )
    if selected & {"ext4-journal-publish", "ext4-journal-prepare"}:
        run("cargo", "build", "--release", "--locked", "--offline", "--features", "ext4-journal-self-test", "--target-dir", "target/ext4-journal-self-test")
    if selected & {"ext4-journal-publish-multi", "ext4-journal-prepare-multi"}:
        run("cargo", "build", "--release", "--locked", "--offline", "--features", "ext4-journal-multi-self-test", "--target-dir", "target/ext4-journal-multi-self-test")
    if retirement in selected:
        run(
            "cargo", "build", "--release", "--locked", "--offline",
            "--features", interrupt, "--target-dir", f"target/{interrupt}",
        )

    passed = 0
    for feature, tests in cases.items():
        tests = [(mode, extra) for mode, extra in tests if mode in selected]
        if not tests:
            continue
        destination = f"target/{feature}"
        run(
            "cargo", "build", "--release", "--locked", "--offline",
            "--features", feature, "--target-dir", destination,
        )
        for mode, extra in tests:
            print(f"Running {mode}", flush=True)
            run(
                sys.executable, "scripts/smoke_boot.py", str(args.code.resolve()),
                str(args.vars.resolve()), "--qemu", args.qemu,
                "--image", f"{destination}/x86_64-unknown-uefi/release/sysvoid.efi",
                f"--expect-{mode}", *extra,
            )
            passed += 1
    print(f"PASS: {passed} storage regression cases")


if __name__ == "__main__":
    main()
