"""Verify and run the sysVoid desktop preview with file-backed, persistent VM state."""
import argparse
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import shutil
import signal
import subprocess
import tempfile


def digest(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def regular(path):
    if path.is_symlink() or not path.is_file():
        raise ValueError(f'Expected an ordinary file: {path}')
    return path


def outside_digest(path, start, count):
    result = hashlib.sha256()
    with path.open('rb') as stream:
        left = start * 512
        while left:
            chunk = stream.read(min(left, 1024 * 1024))
            if not chunk:
                raise ValueError('Truncated VM disk')
            result.update(chunk)
            left -= len(chunk)
        stream.seek((start + count) * 512)
        while chunk := stream.read(1024 * 1024):
            result.update(chunk)
    return result.hexdigest()


def verify(bundle):
    bundle = bundle.resolve()
    manifest = json.loads(regular(bundle / 'manifest.json').read_text())
    if manifest.get('schema') != 1:
        raise ValueError('Unsupported VM bundle schema')
    files = manifest.get('files', {})
    if not {'desktop.iso', 'nvme-seed.raw', 'run_vm.py', 'README.md', 'SOURCE.txt'} <= files.keys():
        raise ValueError('Incomplete VM bundle')
    for name, expected in files.items():
        relative = PurePosixPath(name)
        if relative.is_absolute() or '..' in relative.parts or '\\' in name or not relative.parts:
            raise ValueError('Unsafe bundle member')
        path = bundle.joinpath(*relative.parts)
        if not path.resolve().is_relative_to(bundle) or any(p.is_symlink() for p in [path, *path.parents] if p != bundle and p.is_relative_to(bundle)):
            raise ValueError('Bundle members must not be symbolic links')
        if digest(regular(path)) != expected:
            raise ValueError(f'Checksum mismatch: {name}')
    disk = manifest.get('disk', {})
    if disk.get('root_start') != 73728 or disk.get('root_sectors') != 65536 or disk.get('bytes') != 143360 * 512:
        raise ValueError('Unsupported disposable disk geometry')
    seed = bundle / 'nvme-seed.raw'
    if seed.stat().st_size != disk['bytes'] or outside_digest(seed, disk['root_start'], disk['root_sectors']) != disk.get('outside_sha256'):
        raise ValueError('Invalid seed disk geometry or guard bytes')
    return manifest


def prepare_state(bundle, state, manifest, code, variables):
    binding = {'schema': 1, 'iso_sha256': manifest['files']['desktop.iso'],
               'seed_sha256': manifest['files']['nvme-seed.raw'],
               'code_sha256': digest(code), 'vars_template_sha256': digest(variables)}
    if state.is_symlink():
        raise ValueError('VM state must not be a symbolic link')
    if not state.exists():
        state.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(prefix='.sysvoid-state-', dir=state.parent) as directory:
            staged = Path(directory) / 'state'
            staged.mkdir()
            shutil.copyfile(bundle / 'nvme-seed.raw', staged / 'nvme.raw')
            shutil.copyfile(variables, staged / 'vars.fd')
            (staged / 'state.json').write_text(json.dumps(binding, indent=2) + '\n')
            # An already-present destination is never replaced.
            if state.exists():
                raise ValueError('VM state appeared during creation; nothing was replaced')
            staged.rename(state)
    elif not state.is_dir():
        raise ValueError('VM state is not a directory')
    if json.loads(regular(state / 'state.json').read_text()) != binding:
        raise ValueError('Existing VM state belongs to another bundle or firmware pair')
    disk = regular(state / 'nvme.raw')
    variable_file=regular(state / 'vars.fd')
    if variable_file.stat().st_size!=variables.stat().st_size:
        raise ValueError('Truncated mutable firmware variables')
    for name in ('nvme.raw','vars.fd','state.json','serial.log'):
        path=state/name
        if path.exists() or path.is_symlink():
            regular(path)
            if path.stat().st_nlink!=1:raise ValueError('VM state files must not be hard links')
    geometry = manifest['disk']
    if disk.stat().st_size != geometry['bytes'] or outside_digest(disk, geometry['root_start'], geometry['root_sectors']) != geometry['outside_sha256']:
        raise ValueError('VM disk guard bytes or geometry changed')


def command(qemu, bundle, state, code, display='default', qmp=False):
    # QEMU's -drive grammar uses commas; refuse ambiguous paths before any launch.
    for path in (bundle, state, code):
        if ',' in str(path):
            raise ValueError('Choose VM and firmware paths without commas')
    result = [qemu, '-machine', 'q35,accel=tcg,i8042=off', '-cpu', 'max', '-m', '256M',
              '-drive', f'if=pflash,format=raw,readonly=on,file={code}',
              '-drive', f'if=pflash,format=raw,file={state / "vars.fd"}',
              '-cdrom', str(bundle / 'desktop.iso'), '-boot', 'order=d',
              '-drive', f'if=none,id=nvme-disk,format=raw,cache=writeback,discard=unmap,file={state / "nvme.raw"}',
              '-device', 'nvme,drive=nvme-disk,serial=sysvoid-write-test',
              '-device', 'qemu-xhci,id=xhci',
              '-device', 'usb-kbd,id=usb-keyboard,bus=xhci.0,port=1',
              '-device', 'usb-mouse,id=usb-mouse,bus=xhci.0,port=2',
              '-vga', 'std', '-serial', f'file:{state / "serial.log"}',
              '-monitor', 'none', '-nic', 'none', '-no-reboot']
    if display != 'default':
        result += ['-display', display]
    if qmp:
        result += ['-qmp', 'stdio']
    return result


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--bundle', type=Path, default=Path(__file__).resolve().parent)
    p.add_argument('--state', type=Path, help='Persistent VM state directory; default: bundle/state')
    p.add_argument('--code', type=Path, help='Matching x86-64 OVMF code image, Secure Boot disabled')
    p.add_argument('--vars', type=Path, help='Pristine matching OVMF variable template')
    p.add_argument('--qemu', default='qemu-system-x86_64')
    p.add_argument('--display', choices=['default', 'gtk', 'sdl', 'cocoa', 'none'], default='default')
    p.add_argument('--verify-only', action='store_true')
    p.add_argument('--print-command', action='store_true', help='Prepare state and print JSON argv without booting')
    p.add_argument('--qmp-stdio', action='store_true', help='Automation interface on stdin/stdout')
    args = p.parse_args()
    try:
        bundle = args.bundle.resolve()
        manifest = verify(bundle)
        if args.verify_only:
            print('PASS: VM bundle files, checksums and disposable disk guards')
            return
        if args.code is None or args.vars is None:
            p.error('--code and --vars are required to run the VM')
        code = regular(args.code.resolve())
        variables = regular(args.vars.resolve())
        state = args.state or bundle / 'state'
        if state.is_symlink():
            raise ValueError('VM state must not be a symbolic link')
        state = state.resolve()
        qemu = shutil.which(args.qemu)
        if qemu is None:
            raise ValueError('QEMU was not found; supply --qemu')
        argv = command(qemu, bundle, state, code, args.display, args.qmp_stdio)
        prepare_state(bundle, state, manifest, code, variables)
        if args.print_command:
            print(json.dumps(argv))
            return
        lock = state / 'vm.lock'
        try:
            with lock.open('x') as marker:
                marker.write(str(os.getpid()))
        except FileExistsError:
            raise ValueError('VM state is in use (or has a stale vm.lock); do not start it twice') from None
        child = None
        def interrupted(signum, _frame):
            raise SystemExit(128 + signum)
        previous_term = signal.signal(signal.SIGTERM, interrupted)
        try:
            child = subprocess.Popen(argv, cwd=state, start_new_session=True)
            status = child.wait()
            if status:
                raise SystemExit(status)
        except KeyboardInterrupt:
            raise SystemExit(130) from None
        finally:
            # Keep exclusive state ownership until the actual emulator has stopped.
            if child is not None and child.poll() is None:
                child.terminate()
                try:
                    child.wait(timeout=10)
                except subprocess.TimeoutExpired:
                    child.kill()
                    child.wait()
            signal.signal(signal.SIGTERM, previous_term)
            lock.unlink()
    except (ValueError, OSError, json.JSONDecodeError) as error:
        p.exit(1, str(error) + '\n')


if __name__ == '__main__':
    main()
