"""Build an interactive sysVoid ISO plus a blank, guarded QEMU disk and portable runner."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import tempfile
import tomllib
from build_iso import build_iso, ROOT
from smoke_boot import make_nvme_fixture, outside_root_digest, EXT4_START, EXT4_SECTORS
from run_desktop_vm import digest, verify

README = '''# sysVoid OS desktop VM preview

This is an original x86-64 UEFI development OS, with local first-user setup,
accounts, private files, Recycle Bin, account administration, launcher and lock.
No account or default password is preconfigured. Networking is disabled.

## Run

Install Python 3.15.2, QEMU 11.1.4 and a matching x86-64 OVMF code/variable pair
(qualified with EDK II stable202611). Firmware and QEMU are not included.
Use an OVMF configuration with Secure Boot disabled. From this folder:

    python run_vm.py --verify-only
    python run_vm.py --code /path/to/OVMF_CODE_4M.fd --vars /path/to/OVMF_VARS_4M.fd

Supply --qemu /path/to/qemu-system-x86_64 if it is not on PATH. The runner uses
QEMU's available default display; --display gtk/sdl/cocoa selects one explicitly.
The validated host is x86-64 Linux. Other host operating systems are unqualified.

The runner makes a separate state folder containing nvme.raw and vars.fd, then
reuses it on subsequent runs. Choose another new folder with --state /path/to/name
for a fresh VM. Existing state is never reset or silently rebound to other media
or firmware. It refuses simultaneous use and symbolic links to state files.
Paths may contain spaces; paths containing commas are currently refused.

## Use

Create your administrator account at first boot (15-128 character password).
Click Applications, Files, Settings or Recycle Bin on the bottom taskbar.
Home includes Documents, Downloads, Pictures, Videos, Music and Projects.
The taskbar clock uses firmware-local time; timezone configuration is pending.
F2 locks between foreground
operations. Explorer and settings use Escape to close; desktop Escape signs out.
There is no automatic idle locking. This preview has no browser or general app
installer. The normal diagnostic apps are original native ring-3 programs.

At the end of a session, finish file operations and sign out before closing the
VM window. Data is stored in the state folder. Closing the window terminates the
VM; this is not a guest shutdown or suspend implementation. After a host crash,
a stale state/vm.lock requires manual removal only after confirming no VM is
still running. Keep the original bundle files unchanged for checksum validation.

## Limits

The root filesystem is a small 32 MiB development volume in a 70 MiB guarded
virtual disk. This package is for QEMU, not a physical installer or a USB desktop
image. The ISO alone lacks the required writable account volume. No host directory,
physical disk or network device is attached. Secure Boot signing and physical GPU,
NVMe and USB qualification are pending. Display uses the firmware framebuffer,
minimum 1920x1080, without native graphics acceleration.

SOURCE.txt, manifest.json and LICENSES record source provenance, versions,
checksums and dependency notices. Checksums detect accidental changes; this is
not a signed release. Rebuilding follows the same procedure but timestamps and
filesystem identifiers mean byte-identical media is not promised.
'''


def run(*args):
    subprocess.run(args, cwd=ROOT, check=True)


def version(*args):
    result = subprocess.run(args, capture_output=True, text=True, check=True)
    return (result.stdout + result.stderr).strip()


def source_digest():
    files = []
    for directory in ('src', 'apps', 'assets', 'vendor', '.cargo'):
        files += [p for p in (ROOT / directory).rglob('*') if p.is_file() and not {'target', '__pycache__'} & set(p.relative_to(ROOT).parts)]
    files += [ROOT / p for p in ('Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml')]
    result = hashlib.sha256()
    for path in sorted(files):
        name = path.relative_to(ROOT).as_posix().encode()
        data = path.read_bytes()
        result.update(len(name).to_bytes(8, 'little') + name + len(data).to_bytes(8, 'little') + data)
    return result.hexdigest()


def licenses(destination):
    destination.mkdir()
    shutil.copyfile(ROOT / 'LICENSE', destination / 'sysVoid-LICENSE')
    shutil.copyfile(ROOT / 'assets/ui/Inter-LICENSE.txt', destination / 'Inter-4.1-LICENSE.txt')
    shutil.copyfile(ROOT / 'assets/ui/README.md', destination / 'UI-assets-NOTICE.md')
    shutil.copyfile(ROOT / 'Cargo.lock', destination / 'Cargo.lock')
    home = Path(os.environ.get('CARGO_HOME', Path.home() / '.cargo'))
    for package in tomllib.loads((ROOT / 'Cargo.lock').read_text())['package']:
        name, release = package['name'], package['version']
        if name == 'sysvoid':
            continue
        source = ROOT / 'vendor' / name
        if not source.is_dir():
            matches = list((home / 'registry/src').glob(f'*/{name}-{release}'))
            if len(matches) != 1:
                raise ValueError('Cannot resolve dependency notices: ' + name)
            source = matches[0]
        notices = [p for p in source.iterdir() if p.is_file() and p.name.upper().startswith(('LICENSE', 'COPYING', 'NOTICE'))]
        if not notices:
            raise ValueError('Missing dependency notice: ' + name)
        folder = destination / f'{name}-{release}'
        folder.mkdir()
        for path in notices:
            shutil.copyfile(path, folder / path.name)


def build(output):
    output = output.absolute()
    if output.exists() or output.is_symlink():
        raise ValueError('Output already exists; choose a new directory (existing VM data is never replaced)')
    pinned = (ROOT / '.python-version').read_text().strip()
    if platform.python_version() != pinned:
        raise ValueError('Build with the pinned Python ' + pinned)
    tools = {'python': platform.python_version(), 'rust': version('rustc', '--version'),
             'mtools': version('mformat', '-V').splitlines()[0],
             'xorriso': version('xorriso', '-version').splitlines()[0]}
    if '4.0.50' not in tools['mtools'] or '1.5.8.pl02' not in tools['xorriso']:
        raise ValueError('Use the pinned mtools/xorriso packagers; see bootstrap_iso_tools.py')
    target = ROOT / 'target/desktop-vm-preview'
    run('cargo', 'build', '--release', '--locked', '--offline', '--features', 'usb-input-preview', '--target-dir', str(target))
    run('cargo', 'build', '--release', '--locked', '--offline', '--manifest-path', 'apps/session-check/Cargo.toml', '--target', 'x86_64-unknown-none', '--target-dir', str(target))
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='.sysvoid-bundle-', dir=output.parent) as directory:
        work = Path(directory)
        bundle = work / 'bundle'
        bundle.mkdir()
        build_iso(target / 'x86_64-unknown-uefi/release/sysvoid.efi', target / 'x86_64-unknown-none/release/session-check', bundle / 'desktop.iso', readme='sysVoid OS interactive desktop VM preview\nUse the matching blank guarded virtual disk and run_vm.py.\nThis build writes only to its marked QEMU development volume.\nIt is not a physical installer. Secure Boot is not signed.\n')
        seed = bundle / 'nvme-seed.raw'
        fixture=work/'fixture';fixture.mkdir()
        make_nvme_fixture(fixture/'nvme.raw', 'file-syscalls', 'superblock')
        shutil.move(fixture/'nvme.raw',seed)
        shutil.copyfile(ROOT / 'scripts/run_desktop_vm.py', bundle / 'run_vm.py')
        (bundle / 'README.md').write_text(README)
        licenses(bundle / 'LICENSES')
        reference = subprocess.run(['git', 'rev-parse', 'origin/main'], cwd=ROOT, capture_output=True, text=True, check=True).stdout.strip()
        provenance = {'repository': 'https://github.com/MrPJRuiz/sysVoid-OS', 'reference_commit': reference,
                      'kernel_application_source_sha256': source_digest(), 'cargo_lock_sha256': digest(ROOT / 'Cargo.lock'),
                      'feature': 'usb-input-preview', 'tools': tools}
        (bundle / 'SOURCE.txt').write_text(json.dumps(provenance, indent=2) + '\n')
        files = {p.relative_to(bundle).as_posix(): digest(p) for p in sorted(bundle.rglob('*')) if p.is_file()}
        manifest = {'schema': 1, 'provenance': provenance, 'files': files,
                    'disk': {'bytes': seed.stat().st_size, 'root_start': EXT4_START,
                             'root_sectors': EXT4_SECTORS, 'outside_sha256': outside_root_digest(seed).hex()}}
        (bundle / 'manifest.json').write_text(json.dumps(manifest, indent=2) + '\n')
        (bundle / 'SHA256SUMS').write_text(''.join(f'{digest(p)}  {p.relative_to(bundle).as_posix()}\n' for p in sorted(bundle.rglob('*')) if p.is_file()))
        verify(bundle)
        if output.exists():
            raise ValueError('Output appeared during build; nothing was replaced')
        bundle.rename(output)
    print('Built and verified desktop VM bundle: ' + str(output))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--output', type=Path, default=ROOT / 'target/sysVoid-OS-desktop-vm')
    args = p.parse_args()
    try:
        build(args.output)
    except (ValueError, OSError) as error:
        p.exit(1, str(error) + '\n')


if __name__ == '__main__':
    main()
