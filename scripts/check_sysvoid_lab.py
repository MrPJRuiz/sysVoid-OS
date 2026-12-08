import hashlib
from pathlib import Path
import tempfile
import unittest

from sysvoid_chat import parse_log
from sysvoid_lab import ISO, classify, verify_bundle, capture

SHA = "a" * 40
BOOT = (b"SVDBG1 boot=begin\nSVDBG1 build=" + SHA.encode() +
        b"\nSVDBG1 kernel=entered\nSVDBG1 memory=verified\nSVDBG1 display=gop\n"
        b"SVDBG1 stack=verified\nSVDBG1 timer=verified\nSVDBG1 userspace=launch\n")


class LabTests(unittest.TestCase):
    def test_build_bound_results(self):
        report = parse_log(BOOT)
        self.assertEqual(classify(report, SHA)["status"], "boot-milestones-observed")
        self.assertEqual(classify(report, "b"*40)["status"], "wrong-or-unknown-build")
        self.assertEqual(classify(parse_log(BOOT+b"SVDBG1 panic=observed\n"), SHA)["status"], "boot-failure-observed")
        self.assertEqual(classify(parse_log(BOOT.split(b"SVDBG1 memory")[0]), SHA)["status"], "incomplete-observation")
        with self.assertRaises(ValueError):
            classify(report, "../main")

    def test_verified_media(self):
        with tempfile.TemporaryDirectory() as root:
            p = Path(root)
            (p/"SOURCE.txt").write_text(SHA+"\n")
            (p/ISO).write_bytes(b"test only")
            digest = hashlib.sha256(b"test only").hexdigest()
            (p/"SHA256SUMS").write_text(digest+"  "+ISO+"\n")
            self.assertEqual(verify_bundle(p,SHA)["sha256"], digest)
            with self.assertRaises(ValueError):
                verify_bundle(p,"b"*40)
            (p/ISO).write_bytes(b"changed")
            with self.assertRaises(ValueError):
                verify_bundle(p,SHA)
            (p/ISO).unlink()
            (p/ISO).symlink_to(p/"SOURCE.txt")
            with self.assertRaises(ValueError):
                verify_bundle(p,SHA)
            (p/"SHA256SUMS").write_text(digest+"  ../"+ISO)
            with self.assertRaises(ValueError):
                verify_bundle(p,SHA)

    def test_capture_rejects_nonserial_and_bad_duration(self):
        with tempfile.TemporaryDirectory() as root:
            output = Path(root)/"capture"
            for device, seconds in [("/dev/sda",90),("/dev/tty",90),("/dev/ttyUSB0",0)]:
                with self.assertRaises(ValueError):
                    capture(device,output,seconds)
                self.assertFalse(output.exists())


if __name__ == "__main__":
    unittest.main()
