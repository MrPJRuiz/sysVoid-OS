"""Exercise the packaged interactive ISO and its standalone runner across VM restarts."""
import argparse
import json
import os
from pathlib import Path
import re
import select
import shutil
import subprocess
import sys
import tempfile
import time
from check_mutations import ROOT, run
from run_desktop_vm import verify, digest, outside_digest

PASSWORD = 'correct horse sysvoid battery'
GUEST = 'another private passphrase'


class Vm:
    def __init__(self, argv, state, captures):
        self.process = subprocess.Popen(argv, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, bufsize=0)
        self.log = state / 'serial.log'
        self.captures = captures
        self.buffer = b''
        self.ident = 0
        self.position = [960, 540]
        greeting = self.response()
        if 'QMP' not in greeting:
            raise RuntimeError('Runner did not start QEMU: ' + repr(greeting))
        self.qmp('qmp_capabilities')

    def response(self):
        deadline = time.monotonic() + 60
        while time.monotonic() < deadline:
            if b'\n' in self.buffer:
                line, self.buffer = self.buffer.split(b'\n', 1)
                if line.strip():
                    return json.loads(line)
            if self.process.poll() is not None:
                raise RuntimeError('VM runner exited: ' + self.process.stderr.read().decode())
            if select.select([self.process.stdout], [], [], .1)[0]:
                self.buffer += os.read(self.process.stdout.fileno(), 65536)
        raise RuntimeError('QMP response timeout')

    def qmp(self, action, arguments=None):
        self.ident += 1
        value = {'execute': action, 'id': self.ident}
        if arguments is not None:
            value['arguments'] = arguments
        self.process.stdin.write(json.dumps(value).encode() + b'\n')
        self.process.stdin.flush()
        while True:
            reply = self.response()
            if reply.get('id') == self.ident:
                if 'error' in reply:
                    raise RuntimeError(reply)
                return reply

    def wait(self, marker, count=1):
        deadline = time.monotonic() + 90
        while time.monotonic() < deadline:
            data = self.log.read_bytes() if self.log.exists() else b''
            if data.count(marker) >= count:
                return
            if b'CPU exception vector=' in data or b'account UI unavailable' in data or self.process.poll() is not None:
                raise RuntimeError(data.decode())
            time.sleep(.05)
        self.capture('timeout')
        raise RuntimeError('VM timeout: ' + repr(marker) + '\n' + data.decode())

    def after(self, marker, action):
        count = self.log.read_bytes().count(marker)
        action()
        self.wait(marker, count + 1)

    def key(self, name):
        self.qmp('send-key', {'keys': [{'type': 'qcode', 'data': part} for part in name.split('+')], 'hold-time': 15})
        time.sleep(.09)

    def text(self, value):
        for c in value:
            self.key('spc' if c == ' ' else 'minus' if c == '-' else c)

    def click(self, x, y):
        self.qmp('input-send-event', {'events': [{'type': 'rel', 'data': {'axis': 'x', 'value': x - self.position[0]}}, {'type': 'rel', 'data': {'axis': 'y', 'value': y - self.position[1]}}]})
        self.position[:] = [x, y]
        time.sleep(.25)
        for down in (True, False):
            self.qmp('input-send-event', {'events': [{'type': 'btn', 'data': {'down': down, 'button': 'left'}}]})
            time.sleep(.12)

    def capture(self, name):
        path = self.captures / (name + '.ppm')
        self.qmp('screendump', {'filename': str(path)})
        assert path.read_bytes().startswith(b'P6\n1920 1080\n255\n')

    def quit(self):
        self.qmp('quit')
        self.process.wait(timeout=15)
        assert self.process.returncode == 0, self.process.stderr.read().decode()

    def close_pipes(self):
        for stream in (self.process.stdin,self.process.stdout,self.process.stderr):
            if stream is not None:stream.close()

    def terminate(self):
        # Ask QEMU itself to quit; terminating only its Python parent would orphan it.
        if self.process.poll() is None:
            try:
                self.quit()
            except Exception:
                self.process.terminate()
                self.process.wait(timeout=15)
        self.close_pipes()


def inspect_root(state, work, manifest):
    root = work / 'root.img'
    with (state / 'nvme.raw').open('rb') as source, root.open('wb') as target:
        source.seek(manifest['disk']['root_start'] * 512)
        target.write(source.read(manifest['disk']['root_sectors'] * 512))
    run('e2fsck', '-fn', str(root))
    for name, mode in [(n, '0700') for n in ('Documents', 'Downloads', 'Pictures', 'Videos', 'Music', 'Projects', 'saved-folder')] + [('saved-note', '0600')]:
        result = run('debugfs', '-R', f'stat /home/1000/{name}', str(root)).stdout
        assert re.search(r'User:\s+1000\b', result), result
        assert re.search(r'Mode:\s+' + mode + r'\b', result), result
    record = work / 'users.db'
    record.unlink(missing_ok=True)
    run('debugfs', '-R', 'dump /system/accounts/users.db '+json.dumps(str(record)), str(root))
    data = record.read_bytes()
    assert data[:8] == b'SVACCT01' and len(data) == 288
    assert PASSWORD.encode() not in data and GUEST.encode() not in data and b'secret to discard' not in data
    for uid in (1000, 1001):
        listing = run('debugfs', '-R', f'ls -p /home/{uid}', str(root)).stdout
        assert 'session-' not in listing
    disk = manifest['disk']
    assert outside_digest(state / 'nvme.raw', disk['root_start'], disk['root_sectors']) == disk['outside_sha256']
    return data


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('bundle', type=Path)
    p.add_argument('code', type=Path)
    p.add_argument('vars', type=Path)
    p.add_argument('--qemu', default='qemu-system-x86_64')
    args = p.parse_args()
    bundle = args.bundle.resolve()
    manifest = verify(bundle)
    captures = ROOT / 'target/desktop-vm-captures'
    captures.mkdir(exist_ok=True)
    runner = bundle / 'run_vm.py'
    with tempfile.TemporaryDirectory(prefix='sysvoid vm ') as directory:
        work = Path(directory)
        state = work / 'persistent state'
        argv = [sys.executable, str(runner), '--bundle', str(bundle), '--state', str(state), '--code', str(args.code.resolve()), '--vars', str(args.vars.resolve()), '--qemu', args.qemu, '--display', 'none']
        run(*argv, '--verify-only')
        run(*argv, '--print-command')
        # Existing foreign state, ambiguous paths and redirected logs must not be overwritten.
        foreign = work / 'foreign'
        foreign.mkdir()
        sentinel = foreign / 'keep.txt'
        sentinel.write_text('preserve')
        bad = argv.copy(); bad[bad.index('--state') + 1] = str(foreign)
        run(*bad, '--print-command', ok=(1,))
        assert sentinel.read_text() == 'preserve' and len(list(foreign.iterdir())) == 1
        bad = argv.copy(); bad[bad.index('--state') + 1] = str(work / 'bad,comma')
        run(*bad, '--print-command', ok=(1,)); assert not (work / 'bad,comma').exists()
        (state / 'serial.log').symlink_to(sentinel)
        run(*argv, '--print-command', ok=(1,)); assert sentinel.read_text() == 'preserve'
        (state / 'serial.log').unlink()
        corrupted = work / 'corrupt'
        shutil.copytree(bundle, corrupted)
        with (corrupted / 'desktop.iso').open('r+b') as stream:
            stream.seek(8192); b = stream.read(1); stream.seek(8192); stream.write(bytes([b[0] ^ 1]))
        run(sys.executable, str(runner), '--bundle', str(corrupted), '--verify-only', ok=(1,))
        print('PASS: bundle verification, corruption refusal, spaces in paths and state preservation guards', flush=True)
        previous = None
        for reboot in (False, True):
            vm = Vm(argv + ['--qmp-stdio'], state, captures)
            try:
                vm.wait(b'account UI login ready' if reboot else b'account UI setup ready')
                vm.wait(b'native USB HID input ready after firmware handoff')
                run(*argv, '--qmp-stdio', ok=(1,))
                if not reboot:
                    vm.text('pj'); vm.key('tab'); vm.text(PASSWORD); vm.key('tab'); vm.text(PASSWORD); vm.key('ret')
                    vm.wait(b'account UI account created'); vm.text(PASSWORD); vm.key('ret')
                    vm.wait(b'account UI authenticated'); vm.wait(b'uid=0x00000000000003e8')
                    vm.key('ret'); vm.wait(b'desktop application completed')
                    vm.key('f1'); vm.text('explorer'); vm.key('ret'); vm.wait(b'explorer directory loaded'); vm.capture('modern-files-home')
                    # Sidebar shortcuts open real private folders; return through Home.
                    vm.click(260, 350); vm.key('home'); vm.capture('modern-files-home-returned')
                    vm.click(660, 245); vm.text('saved-folder'); vm.click(200, 720); vm.wait(b'explorer operation completed', 1)
                    vm.click(490, 245); vm.text('saved-note'); vm.key('ret'); vm.wait(b'explorer operation completed', 2)
                    # Switch through real taskbar controls while a window is open.
                    vm.after(b'account settings ready', lambda: vm.click(500, 1040))
                    vm.capture('taskbar-settings-empty')
                    vm.click(250, 320); vm.text('secret to discard')
                    vm.after(b'explorer directory loaded', lambda: vm.click(300, 1040))
                    vm.after(b'account settings ready', lambda: vm.click(500, 1040))
                    vm.capture('taskbar-settings-cleared')
                    def fields(name):
                        data = (captures / (name + '.ppm')).read_bytes().split(b'\n', 3)[3]
                        return b''.join(data[(y * 1920 + 100) * 3:(y * 1920 + 990) * 3] for y in range(280, 680))
                    assert fields('taskbar-settings-empty') == fields('taskbar-settings-cleared'), 'Unsent password survived app switching'
                    vm.after(b'account administration ready', lambda: vm.click(1200, 240))
                    vm.click(1200, 260); vm.click(250, 320); vm.text('unsaved'); vm.click(250, 440); vm.text('secret to discard')
                    vm.after(b'application launcher open or updated', lambda: vm.click(120, 1040))
                    # A taskbar target must dispatch even while the launcher is open.
                    vm.after(b'explorer directory loaded', lambda: vm.click(640, 1040))
                    vm.capture('taskbar-recycle-bin')
                    vm.after(b'explorer directory loaded', lambda: vm.click(300, 1040))
                    vm.after(b'account settings ready', lambda: vm.click(500, 1040))
                    vm.after(b'account administration ready', lambda: vm.click(1200, 240))
                    vm.click(1200, 260); vm.click(250, 320); vm.text('guest'); vm.click(250, 440); vm.text(GUEST); vm.click(250, 560); vm.text(GUEST); vm.click(250, 750)
                    vm.wait(b'account administration request handled'); vm.click(1200, 880); vm.wait(b'account administration closed'); vm.key('esc'); vm.wait(b'account settings closed')
                    vm.key('f2'); vm.wait(b'desktop locked; capability revoked'); before = vm.log.read_bytes().count(b'taskbar switched application'); vm.click(300,1040); vm.click(500,1040); assert vm.log.read_bytes().count(b'taskbar switched application') == before; vm.text('wrong password'); vm.key('ret'); vm.wait(b'desktop unlock refused')
                    vm.text(PASSWORD); vm.key('ret'); vm.wait(b'desktop unlocked with fresh session')
                    vm.capture('desktop-first-user'); vm.click(120, 1040); vm.capture('modern-applications'); vm.key('esc'); vm.key('esc'); vm.wait(b'account UI logged out')
                    # An interactive-preview ISO must not halt through the self-test F10 exit.
                    vm.key('f10'); vm.text('pj'); vm.click(1150, 500); vm.text(PASSWORD); vm.key('ret'); vm.wait(b'account UI authenticated', 2)
                    vm.key('esc'); vm.wait(b'account UI logged out', 2)
                else:
                    assert b'account UI setup ready' not in vm.log.read_bytes()
                    vm.click(200, 320); vm.wait(b'local sign-in account selected'); vm.text(GUEST); vm.key('ret')
                    vm.wait(b'account UI authenticated'); vm.wait(b'uid=0x00000000000003e9')
                    vm.key('f1'); vm.text('diagnostics'); vm.key('ret'); vm.wait(b'desktop application completed')
                    vm.capture('desktop-persisted-guest'); vm.key('f2'); vm.wait(b'desktop locked; capability revoked'); vm.click(1100, 620); vm.wait(b'account UI logged out from lock screen')
                data = vm.log.read_bytes()
                assert PASSWORD.encode() not in data and GUEST.encode() not in data and b'secret to discard' not in data
                assert b'graphical account workflow finished' not in data
                if reboot:
                    vm.process.terminate()
                    vm.process.wait(timeout=15)
                    assert vm.process.returncode==143
                else:
                    vm.quit()
            finally:
                vm.terminate()
            assert not (state / 'vm.lock').exists()
            current = inspect_root(state, work, manifest)
            if previous is not None:
                assert current == previous
            previous = current
            verify(bundle)
            print(f'PASS: packaged ISO boot, persisted private files/accounts and e2fsck; reboot={reboot}', flush=True)
        # A clean restart proves parent interruption stopped the emulator and released its disk lock.
        vm=Vm(argv+['--qmp-stdio'],state,captures)
        try:
            vm.wait(b'account UI login ready')
            assert b'account UI setup ready'not in vm.log.read_bytes()
            vm.quit()
        finally:vm.terminate()
        assert not(state/'vm.lock').exists()
        assert inspect_root(state,work,manifest)==previous
        print('PASS: runner interruption stops QEMU, releases disk ownership and permits a third boot')
        print('PASS: standalone VM runner and interactive ISO persistence; original bundle unchanged')


if __name__ == '__main__':
    main()
