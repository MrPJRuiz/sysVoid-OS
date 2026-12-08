"""Test guarded preview install logic using regular files only."""
import os
import hashlib
from pathlib import Path
import tempfile
import unittest
from install_physical_preview import candidate,extents,copy_and_verify,all_zero,MIB,stage_components

SIZE=128*MIB
TARGET="/dev/nvme1n1"
def device(**kw):
    return dict({"path":TARGET,"type":"disk","tran":"nvme","size":SIZE,"log-sec":512,
                 "ro":False,"rm":False,"model":"test","serial":"TEST123","mountpoints":[None]},**kw)

class Install(unittest.TestCase):
    def test_guard(self):
        d=device()
        self.assertEqual(candidate([d,{"path":"/dev/sda","type":"disk","tran":"usb"}],TARGET),d)
        with self.assertRaises(ValueError):candidate([d,device(path="/dev/nvme0n1")],TARGET)
        for patch in [{"children":[{}]},{"mountpoints":["/"]},{"pttype":"gpt"},{"fstype":"ext4"},
                      {"ro":True},{"rm":True},{"log-sec":4096},{"serial":None},{"tran":"sata"}]:
            with self.assertRaises(ValueError):candidate([device(**patch)],TARGET)
        with self.assertRaises(ValueError):candidate([],TARGET)

    def test_bundle(self):
        with tempfile.TemporaryDirectory() as d:
            p=Path(d);bundle=p/"bundle";bundle.mkdir();work=p/"work";work.mkdir()
            sha="a"*40
            (bundle/"SOURCE.txt").write_text(sha+"\n")
            lines=[]
            for name in ("SYSVOID.EFI","BOOTCHK.ELF"):
                data=name.encode();(bundle/name).write_bytes(data)
                lines.append(hashlib.sha256(data).hexdigest()+"  "+name+"\n")
            (bundle/"BOOT-SHA256SUMS").write_text("".join(lines))
            with self.assertRaises(ValueError):stage_components(bundle,"b"*40,work)
            e,payload=stage_components(bundle,sha,work)
            self.assertEqual(e.read_bytes(),b"SYSVOID.EFI")
            self.assertEqual(payload.read_bytes(),b"BOOTCHK.ELF")
            (bundle/"BOOTCHK.ELF").write_bytes(b"corrupt")
            other=p/"other";other.mkdir()
            with self.assertRaises(ValueError):stage_components(bundle,sha,other)

    def test_extent_copy(self):
        with tempfile.TemporaryDirectory() as d:
            a=Path(d)/"source";b=Path(d)/"dest"
            with a.open("w+b") as src,b.open("w+b") as dst:
                src.truncate(SIZE);dst.truncate(SIZE)
                for n,(start,length) in enumerate(extents(SIZE),1):
                    src.seek(start);src.write(bytes([n])*512)
                    src.seek(start+length-512);src.write(bytes([n+5])*512)
                dst.seek(512*100);dst.write(b"guard")
                dst.flush();src.flush()
                self.assertFalse(all_zero(dst.fileno(),0,MIB))
                self.assertTrue(all_zero(dst.fileno(),SIZE-MIB,MIB))
                copy_and_verify(src,dst.fileno(),SIZE)
                for n,(start,length) in enumerate(extents(SIZE),1):
                    self.assertEqual(os.pread(dst.fileno(),512,start),bytes([n])*512)
                    self.assertEqual(os.pread(dst.fileno(),512,start+length-512),bytes([n+5])*512)
                self.assertEqual(os.pread(dst.fileno(),5,512*100),b"guard")

if __name__=="__main__":unittest.main()
