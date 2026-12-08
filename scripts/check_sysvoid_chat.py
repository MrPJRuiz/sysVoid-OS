"""Offline tests: no live API, device, or credentials required."""
import io
import json
from pathlib import Path
import tempfile
import unittest
from sysvoid_chat import parse_log, read_log, ask, MAX_LOG, ENDPOINT

class Mock:
    def __init__(self, payload):
        self.payload = payload
        self.requests = []
    def open(self, req, timeout):
        self.requests.append((req, timeout))
        return io.BytesIO(json.dumps(self.payload).encode())

class BridgeTests(unittest.TestCase):
    def test_allowlist_and_latest_boot(self):
        raw = (b"SVDBG1 boot=begin\r\nSVDBG1 panic=observed\r\n"
               b"SVDBG1 boot=begin\r\nSVDBG1 version=0.1.0\r\n"
               b"SVDBG1 kernel=entered\r\nSVDBG1 display=gop\r\n"
               b"SVDBG1 secret=never-send-me\r\n"
               b"SVDBG1 display=unavailable injected\r\n"
               b"SVDBG1 timer=verified")
        report = parse_log(raw)
        self.assertEqual(report["observed_events"],
                         ["boot_started","kernel_entered","firmware_display"])
        self.assertEqual(report["version"], "0.1.0")
        self.assertNotIn("never-send-me", json.dumps(report))
        self.assertIsNone(report["build"])
    def test_missing_and_oversized(self):
        for data in [b"",b"SVDBG1 boot=begin",b"x"*(MAX_LOG+1)]:
            with self.assertRaises(ValueError):
                parse_log(data)
    def test_build_and_order(self):
        raw = b"SVDBG1 boot=begin\nSVDBG1 build="+b"a"*40+b"\n"
        raw += b"SVDBG1 memory=verified\nSVDBG1 stack=verified\nSVDBG1 memory=verified\n"
        r = parse_log(raw)
        self.assertEqual(r["build"],"a"*40)
        self.assertEqual(r["last_observed_event"],"memory_verified")
    def test_files(self):
        with tempfile.TemporaryDirectory() as d:
            p = Path(d)/"capture"
            p.write_bytes(b"SVDBG1 boot=begin\n")
            self.assertEqual(read_log(p)["observed_events"],["boot_started"])
            with self.assertRaises((ValueError,OSError)):
                read_log(Path(d))
            link = Path(d)/"link"
            link.symlink_to(p)
            with self.assertRaises(ValueError):
                read_log(link)
    def test_api_request_and_output(self):
        mock = Mock({"status":"completed","output":[{"type":"message","role":"assistant",
                  "content":[{"type":"output_text","text":"Check timer.\x1b[2J"}]}]})
        report = parse_log(b"SVDBG1 boot=begin\n")
        reply = ask(report,"Next?","test-model","sk-test",opener=mock)
        req, timeout = mock.requests[0]
        self.assertEqual(req.full_url,ENDPOINT)
        self.assertEqual(req.get_method(),"POST")
        body = json.loads(req.data)
        self.assertFalse(body["store"])
        self.assertEqual(json.loads(body["input"])["diagnostics"],report)
        self.assertNotIn("sk-test",str(req.data))
        self.assertNotIn("\x1b",reply)
        self.assertEqual(len(mock.requests),1)
    def test_invalid_or_incomplete(self):
        report = parse_log(b"SVDBG1 boot=begin\n")
        mock = Mock({"status":"incomplete","output":[]})
        with self.assertRaises(ValueError):
            ask(report,"q","m","sk-test",opener=mock)
        with self.assertRaises(ValueError):
            ask(report,"q","m","secret\nbad",opener=mock)
        self.assertEqual(len(mock.requests),1)

if __name__ == "__main__":
    unittest.main()
