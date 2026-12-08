"""Read-only Linux GPU activity evidence for a specific QEMU process.

DRM counters are per-client, not per-fd. NVIDIA's optional process monitor is
used when available; GPU-wide utilization or an allocated context alone is
never accepted. This evidence supports virtual acceleration only and does not
prove that sysVoid drives a physical device directly.
"""
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import unittest

PHYSICAL = {"amdgpu", "i915", "xe", "nouveau", "nvidia", "nvidia-drm"}
BDF = re.compile(r"^[0-9a-f]{4}:[0-9a-f]{2}:[0-9a-f]{2}\.[0-7]$", re.I)
RENDER_ENGINE = re.compile(r"^(?:gfx|graphics|render|rcs|gr)(?:[-_]?\d+)?$", re.I)

def parse_fdinfo(text):
    fields = {}
    for line in text.splitlines():
        key, sep, value = line.partition(":")
        if not sep or not key.startswith("drm-"):
            continue
        if key in fields:
            return {}
        fields[key] = value.strip()
    driver, device, client = (fields.get(k, "") for k in ("drm-driver", "drm-pdev", "drm-client-id"))
    if driver not in PHYSICAL or not BDF.fullmatch(device) or not client.isdecimal():
        return {}
    result = {}
    for key, value in fields.items():
        engine = key.removeprefix("drm-engine-")
        if key.startswith("drm-engine-") and RENDER_ENGINE.fullmatch(engine):
            match = re.fullmatch(r"([0-9]+) ns", value)
            if match:
                result[(driver, device.lower(), int(client), engine)] = int(match[1])
    return result

def snapshot(pid):
    result = {}
    try:
        entries = list((Path("/proc") / str(pid) / "fdinfo").iterdir())
    except OSError:
        return result
    for entry in entries:
        try:
            counters = parse_fdinfo(entry.read_text(errors="replace"))
        except OSError:
            continue
        for key, value in counters.items():
            result[key] = max(result.get(key, 0), value)
    return result

def positive_delta(first, last):
    return {key: value - first[key] for key, value in last.items()
            if key in first and value > first[key]}

def nvidia_graphics_activity(text, pid):
    # pmon -s u default columns: gpu, pid, type, sm, mem, ...
    # Parse only rows for this exact graphics PID with positive SM use.
    result = []
    for line in text.splitlines():
        fields = line.split()
        if len(fields) < 5 or not fields[0].isdecimal() or not fields[1].isdecimal():
            continue
        if int(fields[1]) != pid or fields[2] not in ("G", "C+G", "G+C"):
            continue
        if fields[3].isdecimal() and 0 < int(fields[3]) <= 100:
            result.append((int(fields[0]), int(fields[3])))
    return result

class Evidence:
    def __init__(self, pid):
        self.pid = pid
        self.previous = {}
        self.deltas = {}
        self.monitor = None
        self.output = None
        tool = shutil.which("nvidia-smi")
        if tool:
            self.output = tempfile.TemporaryFile()
            try:
                self.monitor = subprocess.Popen([tool, "pmon", "-s", "u", "-d", "1"],
                                                stdout=self.output, stderr=subprocess.DEVNULL)
            except OSError:
                self.output.close()
                self.output = None

    def poll(self):
        current = snapshot(self.pid)
        for key, value in positive_delta(self.previous, current).items():
            self.deltas[key] = self.deltas.get(key, 0) + value
        self.previous = current

    def finish(self):
        self.poll()
        if self.deltas:
            for (driver, device, client, engine), ns in sorted(self.deltas.items()):
                print(f"Host render-engine activity: {driver} {device} client {client} {engine}: +{ns} ns")
            return True
        if self.output:
            self.output.seek(0)
            values = nvidia_graphics_activity(self.output.read(1024 * 1024).decode(errors="replace"), self.pid)
            if values:
                print(f"Host NVIDIA graphics PID {self.pid} positive SM samples: {values}")
                return True
        return False

    def close(self):
        if self.monitor and self.monitor.poll() is None:
            self.monitor.terminate()
            try:
                self.monitor.wait(timeout=3)
            except subprocess.TimeoutExpired:
                self.monitor.kill()
                self.monitor.wait()
        if self.output:
            self.output.close()

class ParserTests(unittest.TestCase):
    def test_drm(self):
        row = "drm-driver: amdgpu\ndrm-pdev: 0000:03:00.0\ndrm-client-id: 18\ndrm-engine-gfx: 100 ns\ndrm-engine-dma: 900 ns\n"
        first = parse_fdinfo(row)
        self.assertEqual(len(first), 1)
        self.assertEqual(list(positive_delta(first, parse_fdinfo(row.replace("100 ns", "125 ns"))).values()), [25])
        self.assertFalse(positive_delta({}, first))
        self.assertFalse(positive_delta(first, first))
        self.assertFalse(parse_fdinfo(row.replace("amdgpu", "virtio_gpu")))
        self.assertFalse(parse_fdinfo(row.replace("0000:03:00.0", "invalid")))
        self.assertFalse(parse_fdinfo(row + "drm-client-id: 19\n"))
        self.assertFalse(parse_fdinfo(row.replace("100 ns", "100 cycles")))
    def test_nvidia(self):
        text = "# gpu pid type sm mem enc dec command\n0 42 G 12 1 0 0 qemu\n0 42 G 0 0 0 0 qemu\n0 41 G 90 1 0 0 unrelated\n0 42 C 20 0 0 0 other\n0 42 G - 0 0 0 qemu\n"
        self.assertEqual(nvidia_graphics_activity(text, 42), [(0, 12)])
        self.assertFalse(nvidia_graphics_activity(text, 43))

if __name__ == "__main__":
    unittest.main()
