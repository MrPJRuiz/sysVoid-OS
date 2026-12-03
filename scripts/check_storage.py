"""Build and run the storage regression tests on disposable QEMU disks."""

import argparse
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("code", type=Path)
    parser.add_argument("vars", type=Path)
    parser.add_argument("--qemu", default="qemu-system-x86_64")
    args = parser.parse_args()

    def run(*command: str) -> None:
        subprocess.run(command, cwd=ROOT, check=True)

    run(
        "cargo", "build", "--release", "--locked", "--offline",
        "--manifest-path", "apps/boot-check/Cargo.toml",
        "--target", "x86_64-unknown-none", "--target-dir", "target",
    )
    cases = {
        "nvme-self-test": [
            ("nvme", []), ("nvme-gpt-error", []), ("nvme-fat-error", []),
            *(("nvme-ext4-error", ["--ext4-damage", kind])
              for kind in ("superblock", "group", "inode", "directory")),
        ],
        "nvme-write-self-test": [("nvme-write", []), ("nvme-write-guard", [])],
        "ext4-write-self-test": [("ext4-write", []), ("ext4-write-guard", [])],
        "ext4-journal-self-test": [
            ("ext4-journal", []), ("ext4-journal-tail", []),
            ("ext4-journal-uncommitted", []), ("ext4-journal-corrupt", []),
        ],
        "ext4-journal-write-self-test": [("ext4-journal-write", [])],
        "nvme-trim-self-test": [("nvme-trim", []), ("nvme-trim-guard", [])],
        "nvme-trim-split-self-test": [("nvme-trim-split", [])],
        "ext4-trim-self-test": [
            ("ext4-trim", []), ("ext4-trim-allocated", []),
            ("ext4-trim-checksum", []), ("ext4-trim-dirty", []),
        ],
    }
    passed = 0
    for feature, tests in cases.items():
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
