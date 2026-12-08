"""Check offline GPU profile validation and actual ISO/ESP contents."""
import argparse
from pathlib import Path
import shutil
import struct
import subprocess
import tempfile
import unittest
import zlib
from build_iso import GPU_PROFILES, gpu_profiles

class ProfileTests(unittest.TestCase):
    def test_all_profiles_and_fail_closed(self):
        expected = gpu_profiles()
        self.assertEqual(set(expected), {f"{name}.profile" for name in GPU_PROFILES})
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name, data in expected.items():
                (root / name).write_bytes(data)
            self.assertEqual(gpu_profiles(root), expected)
            target = root / "nvidia.profile"
            for bad in (expected[target.name].replace(b"activation=disabled", b"activation=enabled"),
                        expected[target.name]+b"activation=disabled\n",
                        expected[target.name].replace(b"payload=none", b"payload=driver.bin"),
                        expected[target.name].replace(b"vendor=10de", b"vendor=8086")):
                target.write_bytes(bad)
                with self.assertRaises(ValueError):
                    gpu_profiles(root)
            target.unlink()
            with self.assertRaises(FileNotFoundError):
                gpu_profiles(root)

def verify_iso(iso):
    expected = gpu_profiles()
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        # Independent extraction from ISO9660; use explicit lowercase filenames.
        for name, data in expected.items():
            dest = root / name
            subprocess.run(["xorriso","-osirrox","on","-indev",str(iso),"-extract",
                            f"/EFI/SYSVOID/GPU/{name}",str(dest)],check=True)
            assert dest.read_bytes() == data, name
            dest.unlink()
        # The hybrid image exposes its appended ESP as a GPT entry. Locate it
        # by GUID, not a guessed offset. Verify the header and entry-array CRCs.
        with iso.open("rb") as stream:
            stream.seek(512)
            header = stream.read(512)
            assert header[:8] == b"EFI PART"
            size, checksum = struct.unpack_from("<II", header, 12)
            assert 92 <= size <= 512
            raw = bytearray(header[:size]);raw[16:20] = b"\0"*4
            assert zlib.crc32(raw) == checksum
            lba, count, entry_size, entries_crc = struct.unpack_from("<QIII",header,72)
            assert 1 <= count <= 1024 and 128 <= entry_size <= 1024
            stream.seek(lba*512); entries = stream.read(count*entry_size)
            assert len(entries)==count*entry_size and zlib.crc32(entries)==entries_crc
            guid = bytes.fromhex("28732ac11ff8d211ba4b00a0c93ec93b")
            esp = []
            for i in range(count):
                row = entries[i*entry_size:(i+1)*entry_size]
                if row[:16] == guid:
                    esp.append(struct.unpack_from("<QQ",row,32))
            assert len(esp)==1, esp
            first,last=esp[0]
            assert first <= last and (last-first+1)*512 <= 32*1024*1024
            stream.seek(first*512);image=stream.read((last-first+1)*512)
            assert len(image)==(last-first+1)*512
            (root/"esp.img").write_bytes(image)
        for name,data in expected.items():
            dest=root/name
            subprocess.run(["mcopy","-i",str(root/"esp.img"),f"::/EFI/SYSVOID/GPU/{name}",str(dest)],check=True)
            assert dest.read_bytes()==data,name
    print("PASS: all three disabled GPU profiles independently verified in ISO and embedded ESP")

if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--iso",type=Path)
    args=parser.parse_args()
    suite=unittest.defaultTestLoader.loadTestsFromTestCase(ProfileTests)
    if not unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful():
        raise SystemExit(1)
    if args.iso:
        verify_iso(args.iso.resolve())
