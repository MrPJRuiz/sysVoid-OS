"""Package the sysVoid EFI program and standalone ELF in a hybrid UEFI ISO."""

import argparse
import hashlib
import shutil
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ESP_BYTES = 16 * 1024 * 1024
GPU_PROFILES = {"nvidia": "10de", "amd": "1002", "intel": "8086"}


def gpu_profiles(source: Path = ROOT / "drivers" / "gpu") -> dict[str, bytes]:
    """Only ship reviewed, explicitly disabled development profiles; no binaries."""
    result = {}
    for name, vendor in GPU_PROFILES.items():
        raw = (source / f"{name}.profile").read_bytes()
        if len(raw) > 4096:
            raise ValueError("GPU profile too large")
        pairs = [line.split("=", 1) for line in raw.decode("ascii").splitlines()]
        if any(len(pair) != 2 for pair in pairs):
            raise ValueError("Malformed GPU profile")
        fields = dict(pairs)
        expected = {"schema": "1", "id": name, "vendor": vendor, "abi": "sysvoid-native-x86_64-v1", "status": "development-profile", "activation": "disabled", "payload": "none"}
        if len(fields) != len(pairs) or set(fields) != set(expected) | {"name", "reference"} or any(fields.get(k) != v for k, v in expected.items()):
            raise ValueError(f"Invalid GPU profile: {name}")
        result[f"{name}.profile"] = raw
    return result


def build_iso(efi: Path, program: Path, output: Path, *, readme: str | None = None) -> None:
    if not efi.is_file() or not program.is_file():
        raise SystemExit("Build the kernel and boot-check ELF first. See README.md.")
    for executable in ("mformat", "mmd", "mcopy", "xorriso"):
        if shutil.which(executable) is None:
            raise SystemExit(f"Required executable is missing: {executable}")
    profiles = gpu_profiles()
    efi = efi.resolve()
    program = program.resolve()
    output = output.resolve()
    output.parent.mkdir(parents=True, exist_ok=True)

    with tempfile.TemporaryDirectory(prefix="sysvoid-iso-", dir=output.parent) as directory:
        work = Path(directory)
        with (work / "esp.img").open("wb") as image:
            image.truncate(ESP_BYTES)

        def run(*arguments: str) -> None:
            subprocess.run(arguments, cwd=work, check=True)

        run("mformat", "-i", "esp.img", "-v", "SYSVOIDESP", "::")
        run("mmd", "-i", "esp.img", "::/EFI")
        run("mmd", "-i", "esp.img", "::/EFI/BOOT", "::/EFI/SYSVOID")
        run("mcopy", "-i", "esp.img", str(efi), "::/EFI/BOOT/BOOTX64.EFI")
        run("mcopy", "-i", "esp.img", str(program), "::/EFI/SYSVOID/BOOTCHK.ELF")

        run("mmd", "-i", "esp.img", "::/EFI/SYSVOID/GPU")
        for name, data in profiles.items():
            (work / name).write_bytes(data)
            run("mcopy", "-i", "esp.img", str(work / name), f"::/EFI/SYSVOID/GPU/{name}")

        media = work / "media"
        (media / "EFI" / "BOOT").mkdir(parents=True)
        (media / "EFI" / "SYSVOID").mkdir()
        shutil.copyfile(efi, media / "EFI" / "BOOT" / "BOOTX64.EFI")
        shutil.copyfile(program, media / "EFI" / "SYSVOID" / "BOOTCHK.ELF")
        gpu = media / "EFI" / "SYSVOID" / "GPU"
        gpu.mkdir()
        for name, data in profiles.items():
            (gpu / name).write_bytes(data)
        (media / "README.TXT").write_text(
            readme if readme is not None else "sysVoid OS x86-64 UEFI developer preview\n"
            "Boot this image in a VM to run the kernel and userspace diagnostics.\n"
            "This image makes no changes to host disks.\n"
            "GPU: NVIDIA, AMD and Intel development profiles included; native drivers not yet available.\n"
            "Project: https://github.com/MrPJRuiz/sysVoid-OS\n",
            encoding="ascii",
        )
        run(
            "xorriso", "-as", "mkisofs", "-V", "SYSVOID_OS", "-o", "sysvoid.iso",
            "-append_partition", "2", "0xef", "esp.img", "-appended_part_as_gpt",
            "-e", "--interval:appended_partition_2:all::", "-no-emul-boot",
            "media",
        )
        (work / "sysvoid.iso").replace(output)

    with output.open("rb") as iso:
        checksum = hashlib.file_digest(iso, "sha256").hexdigest()
    print(f"{checksum}  {output}")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--efi", type=Path,
        default=ROOT / "target/x86_64-unknown-uefi/release/sysvoid.efi",
    )
    parser.add_argument(
        "--program", type=Path,
        default=ROOT / "target/x86_64-unknown-none/release/boot-check",
    )
    parser.add_argument(
        "--output", type=Path, default=ROOT / "target/sysVoid-OS-preview-x86_64.iso",
    )
    args = parser.parse_args()
    build_iso(args.efi, args.program, args.output)


if __name__ == "__main__":
    main()
