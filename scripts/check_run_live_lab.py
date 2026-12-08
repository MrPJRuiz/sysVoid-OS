"""Offline unit tests for the live lab launcher; no host browser or VM launched."""
import hashlib
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from run_live_lab import qemu_command, copy_verified, open_host_browser, run, URL
from sysvoid_lab import ISO

SHA = "1234567890abcdef1234567890abcdef12345678"


class LabTests(unittest.TestCase):
    def test_guest_isolation(self):
        cmd = qemu_command(True)
        self.assertEqual(cmd[cmd.index("-nic")+1], "none")
        self.assertEqual(cmd[cmd.index("-monitor")+1], "none")
        self.assertEqual(cmd[cmd.index("-display")+1], "none")
        self.assertIn("if=none,id=bootdisk,format=raw,file=boot.iso,readonly=on", cmd)
        for forbidden in ("-netdev", "-virtfs", "-fsdev", "-qmp", "-vnc"):
            self.assertNotIn(forbidden, cmd)
        self.assertEqual(qemu_command(False)[qemu_command(False).index("-display")+1], "gtk")

    def test_copy_and_integrity(self):
        with tempfile.TemporaryDirectory() as d:
            base = Path(d)
            source = base / "bundle"
            source.mkdir()
            work = base / "work"
            work.mkdir()
            data = b"synthetic iso fixture"
            (source / ISO).write_bytes(data)
            (source / "SOURCE.txt").write_text(SHA + "\n")
            (source / "SHA256SUMS").write_text(hashlib.sha256(data).hexdigest()+"  "+ISO+"\n")
            copy_verified(source, work, SHA)
            self.assertEqual((work / "boot.iso").read_bytes(), data)
            with self.assertRaises(FileExistsError):
                copy_verified(source, work, SHA)
            (source / ISO).write_bytes(b"corrupted")
            with self.assertRaises(ValueError):
                copy_verified(source, work, SHA)

    @patch("run_live_lab.subprocess.Popen")
    @patch("run_live_lab.shutil.which", return_value="/usr/bin/chromium")
    def test_browser_is_host_only(self, which, popen):
        open_host_browser()
        self.assertEqual(popen.call_args.args[0], ["/usr/bin/chromium", URL])
        self.assertNotIn("--no-sandbox", popen.call_args.args[0])

    def test_invalid_options(self):
        with self.assertRaises(ValueError):
            run(".", SHA, headless=True)
        with self.assertRaises(ValueError):
            run(".", SHA, headless=True, seconds=10, browser=True)


if __name__ == "__main__":
    unittest.main()
