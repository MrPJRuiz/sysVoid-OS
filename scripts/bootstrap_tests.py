"""Install pinned development test tools locally, without changing system packages."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import shlex
import shutil
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[1]
DEST = ROOT / ".test-tools"
RUST = tomllib.loads((ROOT / "rust-toolchain.toml").read_text())["toolchain"]["channel"]
PYTHON = (ROOT / ".python-version").read_text().strip()
VERSIONS = {"rust": RUST, "python": PYTHON, "e2fsprogs": "1.47.4", "qemu": "11.1.4", "ovmf": "2026.11"}
PACKAGES = """q/qemu/qemu-system-x86_11.1.4+ds-1_amd64.deb
q/qemu/qemu-system-common_11.1.4+ds-1_amd64.deb
q/qemu/qemu-system-data_11.1.4+ds-1_all.deb
g/glibc/libc6_2.43-8_amd64.deb
c/capstone/libcapstone5_5.0.9-1_amd64.deb
libs/libslirp/libslirp0_4.9.7-1_amd64.deb
v/vdeplug4/libvdeplug2t64_4.0.1-5.1+b2_amd64.deb
p/pmdk/libpmem1_1.13.1-1.2_amd64.deb
d/device-tree-compiler/libfdt1_1.8.1-2_amd64.deb
liba/libaio/libaio1t64_0.3.113-10_amd64.deb
libu/liburing/liburing2_2.15-1_amd64.deb
n/ndctl/libndctl6_85-1_amd64.deb
n/ndctl/libdaxctl1_85-1_amd64.deb
s/seabios/seabios_1.17.0-1~bpo13+1_all.deb
e/edk2/ovmf-generic_2026.11+ds-1_all.deb""".splitlines()


def run(*command: str, **kwargs) -> None:
    subprocess.run(command, check=True, **kwargs)


def download(url: str, target: Path) -> None:
    if not target.is_file():
        partial = target.with_name(target.name + ".part")
        run("curl", "--fail", "--location", "--silent", "--show-error", url, "-o", str(partial))
        partial.replace(target)


def rust() -> None:
    if (DEST / "cargo/bin/rustc").is_file():
        return
    installer = DEST / "rustup-init"
    download("https://static.rust-lang.org/rustup/archive/1.29.3/x86_64-unknown-linux-gnu/rustup-init", installer)
    installer.chmod(0o755)
    environment = os.environ | {"RUSTUP_HOME": str(DEST / "rustup"), "CARGO_HOME": str(DEST / "cargo")}
    with (DEST / "rust-install.log").open("w") as log:
        run(str(installer), "-y", "--no-modify-path", "--profile", "minimal", "--default-toolchain", RUST, "--component", "rustfmt", "--target", "x86_64-unknown-uefi,x86_64-unknown-none", env=environment, stdout=log, stderr=subprocess.STDOUT)


def ext4() -> None:
    if (DEST / "ext4/sbin/e2fsck").is_file():
        return
    archive = DEST / "e2fsprogs.tar.xz"
    download("https://www.kernel.org/pub/linux/kernel/people/tytso/e2fsprogs/v1.47.4/e2fsprogs-1.47.4.tar.xz", archive)
    run("tar", "-xf", str(archive), "-C", str(DEST))
    source = DEST / "e2fsprogs-1.47.4"
    with (DEST / "ext4-build.log").open("w") as log:
        options = {"cwd": source, "stdout": log, "stderr": subprocess.STDOUT}
        run("./configure", f"--prefix={DEST / 'ext4'}", "--disable-nls", "--disable-uuidd", "--disable-fuse2fs", **options)
        run("make", f"-j{min(8, os.cpu_count() or 1)}", **options)
        run("make", "install", **options)


def qemu() -> None:
    if (DEST / "qemu-system-x86_64").is_file():
        return
    packages = DEST / "packages"
    packages.mkdir(exist_ok=True)

    def extract(package: str) -> None:
        target = packages / package.rsplit("/", 1)[1]
        download("https://deb.debian.org/debian/pool/main/" + package, target)
        destination = DEST / ("firmware" if "ovmf-" in package else "deb")
        run("dpkg-deb", "-x", str(target), str(destination))

    with ThreadPoolExecutor(max_workers=8) as pool:
        list(pool.map(extract, PACKAGES))
    shutil.copyfile(DEST / "deb/usr/share/seabios/vgabios-stdvga.bin", DEST / "deb/usr/share/qemu/vgabios-stdvga.bin")
    wrapper = DEST / "qemu-system-x86_64"
    wrapper.write_text('#!/bin/sh\nroot=' + shlex.quote(str(DEST / "deb/usr")) + '\nexec "$root/lib/x86_64-linux-gnu/ld-linux-x86-64.so.2" --library-path "$root/lib/x86_64-linux-gnu" "$root/bin/qemu-system-x86_64" -L "$root/share/qemu" "$@"\n')
    wrapper.chmod(0o755)


def python() -> None:
    environment = os.environ | {"UV_PYTHON_INSTALL_DIR": str(DEST / "python")}
    with (DEST / "python-install.log").open("w") as log:
        run("uv", "python", "install", PYTHON, env=environment, stdout=log, stderr=subprocess.STDOUT)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--boot-only", action="store_true", help="Skip storage-only tools for read-only boot checks")
    args = parser.parse_args()
    if os.uname().sysname != "Linux" or os.uname().machine != "x86_64":
        raise SystemExit("This bootstrap currently supports x86-64 Linux hosts")
    DEST.mkdir(exist_ok=True)
    stamp = DEST / "versions.json"
    if stamp.is_file() and json.loads(stamp.read_text()) != VERSIONS:
        raise SystemExit("Tool pins changed; select a fresh .test-tools directory before bootstrapping")
    with ThreadPoolExecutor(max_workers=4) as pool:
        jobs = (rust, qemu, python) if args.boot_only else (rust, ext4, qemu, python)
        results = [pool.submit(job) for job in jobs]
        for result in results:
            result.result()
    if not args.boot_only:
        stamp.write_text(json.dumps(VERSIONS, indent=2) + "\n")
    environment = DEST / "env.sh"
    environment.write_text("\n".join([
        "export SYSVOID_TEST_TOOLS=" + shlex.quote(str(DEST)),
        'export PATH="$SYSVOID_TEST_TOOLS/ext4/sbin:$SYSVOID_TEST_TOOLS/cargo/bin:$PATH"',
        'export RUSTUP_HOME="$SYSVOID_TEST_TOOLS/rustup"',
        'export CARGO_HOME="$SYSVOID_TEST_TOOLS/cargo"',
        'export UV_PYTHON_INSTALL_DIR="$SYSVOID_TEST_TOOLS/python"',
        'export SYSVOID_QEMU="$SYSVOID_TEST_TOOLS/qemu-system-x86_64"',
        'export SYSVOID_OVMF_CODE="$SYSVOID_TEST_TOOLS/firmware/usr/share/OVMF/OVMF_CODE_4M.fd"',
        'export SYSVOID_OVMF_VARS="$SYSVOID_TEST_TOOLS/firmware/usr/share/OVMF/OVMF_VARS_4M.fd"',
    ]) + "\n")
    # Populate Cargo caches while online; all verification commands stay offline.
    cargo_environment = os.environ | {"RUSTUP_HOME": str(DEST / "rustup"), "CARGO_HOME": str(DEST / "cargo")}
    manifests = [ROOT / "Cargo.toml"]
    if not args.boot_only:
        manifests.append(ROOT / "tools/storage-check/Cargo.toml")
    for manifest in manifests:
        run(str(DEST / "cargo/bin/cargo"), "fetch", "--locked", "--manifest-path", str(manifest), env=cargo_environment)
    print(f"Ready. Load {environment} before running storage checks.")


if __name__ == "__main__":
    main()
