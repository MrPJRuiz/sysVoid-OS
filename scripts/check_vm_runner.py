"""Focused checks for VM runner file boundaries, state ownership and interruption cleanup."""
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from run_desktop_vm import verify, prepare_state, command, digest, outside_digest

ROOT = Path(__file__).resolve().parents[1]


class RunnerChecks(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='sysvoid runner ')
        self.work = Path(self.temp.name)
        self.bundle = self.work / 'bundle'
        self.bundle.mkdir()
        for name in ('desktop.iso', 'README.md', 'SOURCE.txt'):
            (self.bundle / name).write_text('test fixture')
        (self.bundle / 'run_vm.py').write_bytes((ROOT / 'scripts/run_desktop_vm.py').read_bytes())
        seed = self.bundle / 'nvme-seed.raw'
        with seed.open('wb') as stream:
            stream.truncate(143360 * 512)
        self.manifest = {'schema': 1, 'files': {p.name: digest(p) for p in self.bundle.iterdir()},
                         'disk': {'bytes': seed.stat().st_size, 'root_start': 73728, 'root_sectors': 65536,
                                  'outside_sha256': outside_digest(seed, 73728, 65536)}}
        self.write_manifest()
        self.code = self.work / 'code.fd'; self.code.write_bytes(b'code')
        self.variables = self.work / 'vars.fd'; self.variables.write_bytes(b'vars')
        self.state = self.work / 'state'

    def tearDown(self):
        self.temp.cleanup()

    def write_manifest(self):
        (self.bundle / 'manifest.json').write_text(json.dumps(self.manifest))

    def prepare(self):
        prepare_state(self.bundle, self.state, self.manifest, self.code, self.variables)

    def test_verify_and_checksum_refusal(self):
        verify(self.bundle)
        (self.bundle / 'desktop.iso').write_bytes(b'changed')
        with self.assertRaisesRegex(ValueError, 'Checksum mismatch'):
            verify(self.bundle)

    def test_manifest_cannot_escape_bundle(self):
        self.manifest['files']['../outside'] = '0' * 64
        self.write_manifest()
        with self.assertRaisesRegex(ValueError, 'Unsafe bundle'):
            verify(self.bundle)

    def test_bundle_symlink_refused(self):
        (self.bundle / 'desktop.iso').unlink()
        (self.bundle / 'desktop.iso').symlink_to(self.code)
        with self.assertRaisesRegex(ValueError, 'symbolic links'):
            verify(self.bundle)

    def test_state_binding_and_existing_data_are_preserved(self):
        self.prepare()
        data = (self.state / 'nvme.raw').read_bytes()
        self.code.write_bytes(b'another firmware')
        with self.assertRaisesRegex(ValueError, 'another bundle'):
            self.prepare()
        self.assertEqual((self.state / 'nvme.raw').read_bytes(), data)

    def test_symlink_and_hardlink_state_targets_refused(self):
        self.prepare()
        victim = self.work / 'keep'; victim.write_text('preserve')
        (self.state / 'serial.log').symlink_to(victim)
        with self.assertRaises(ValueError):
            self.prepare()
        (self.state / 'serial.log').unlink()
        os.link(victim, self.state / 'serial.log')
        with self.assertRaisesRegex(ValueError, 'hard links'):
            self.prepare()
        self.assertEqual(victim.read_text(), 'preserve')

    def test_disk_guard_and_vars_truncation_refused(self):
        self.prepare()
        with (self.state / 'nvme.raw').open('r+b') as stream:
            stream.write(b'changed')
        with self.assertRaisesRegex(ValueError, 'guard bytes'):
            self.prepare()
        (self.state / 'vars.fd').write_bytes(b'')
        with self.assertRaisesRegex(ValueError, 'Truncated'):
            self.prepare()

    def test_command_is_file_only_and_networkless(self):
        argv = command('qemu', self.bundle, self.state, self.code, 'none', True)
        self.assertEqual(argv[argv.index('-nic') + 1], 'none')
        self.assertEqual(argv[argv.index('-cpu') + 1], 'max')
        self.assertEqual(argv[argv.index('-cdrom') + 1], str(self.bundle / 'desktop.iso'))
        self.assertNotIn('fat:', ' '.join(argv))
        self.assertIn('serial=sysvoid-write-test', ' '.join(argv))
        with self.assertRaisesRegex(ValueError, 'commas'):
            command('qemu', self.bundle, self.work / 'bad,path', self.code)

    @unittest.skipUnless(os.name == 'posix', 'Signal lifecycle is qualified on Linux')
    def test_signals_stop_child_before_releasing_state(self):
        emulator = self.work / 'fake-qemu'
        emulator.write_text('#!' + sys.executable + '\nimport os,time\nfrom pathlib import Path\nPath("child.pid").write_text(str(os.getpid()))\ntime.sleep(120)\n')
        emulator.chmod(0o755)
        for action, expected in ((signal.SIGTERM, 143), (signal.SIGINT, 130)):
            marker = self.state / 'child.pid'
            marker.unlink(missing_ok=True)
            runner = subprocess.Popen([sys.executable, str(self.bundle / 'run_vm.py'), '--code', str(self.code), '--vars', str(self.variables), '--qemu', str(emulator), '--state', str(self.state)], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            try:
                deadline = time.monotonic() + 15
                while not marker.exists() and time.monotonic() < deadline:
                    if runner.poll() is not None:
                        self.fail(runner.stderr.read().decode())
                    time.sleep(.02)
                self.assertTrue(marker.exists())
                child = int(marker.read_text())
                runner.send_signal(action)
                runner.wait(timeout=15)
                self.assertEqual(runner.returncode, expected)
                self.assertFalse((self.state / 'vm.lock').exists())
                with self.assertRaises(ProcessLookupError):
                    os.kill(child, 0)
            finally:
                if runner.poll() is None:
                    runner.terminate(); runner.wait(timeout=15)
                runner.stdout.close()
                runner.stderr.close()


if __name__ == '__main__':
    unittest.main()
