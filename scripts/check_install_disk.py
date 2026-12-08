"""Tests for the file-only installer fixture; no physical storage devices."""
import io
import struct
import tempfile
from pathlib import Path
import unittest
import uuid
import zlib
from build_install_disk import layout,gpt,build,MIB,SECTOR,ESP_TYPE,ROOT_TYPE

class InstallerTests(unittest.TestCase):
    def test_gpt(self):
        size=128*MIB
        ids=tuple(uuid.uuid4() for _ in range(3))
        with tempfile.TemporaryFile() as f:
            f.truncate(size)
            esp,root=gpt(f,size,ids)
            blocks=size//SECTOR
            def read(lba,n=512):
                f.seek(lba*SECTOR);return f.read(n)
            mbr=read(0)
            self.assertEqual(mbr[450],0xee)
            self.assertEqual(mbr[510:],b"\x55\xaa")
            self.assertEqual(struct.unpack_from("<II",mbr,454),(1,blocks-1))
            for current,other,table_lba in [(1,blocks-1,2),(blocks-1,1,blocks-33)]:
                h=bytearray(read(current))
                self.assertEqual(h[:8],b"EFI PART")
                self.assertEqual(struct.unpack_from("<QQ",h,24),(current,other))
                self.assertEqual(h[56:72],ids[0].bytes_le)
                self.assertEqual(struct.unpack_from("<Q",h,72)[0],table_lba)
                crc=struct.unpack_from("<I",h,16)[0]
                h[16:20]=b"\0"*4
                self.assertEqual(zlib.crc32(h[:92]),crc)
                table=read(table_lba,16384)
                self.assertEqual(zlib.crc32(table),struct.unpack_from("<I",h,88)[0])
                for i,(kind,ident,span) in enumerate(zip((ESP_TYPE,ROOT_TYPE),ids[1:],(esp,root))):
                    e=table[i*128:(i+1)*128]
                    self.assertEqual(e[:16],kind.bytes_le)
                    self.assertEqual(e[16:32],ident.bytes_le)
                    self.assertEqual(struct.unpack_from("<QQ",e,32),span)
                self.assertEqual(table[256:],bytes(16384-256))
            self.assertEqual(read(2,16384),read(blocks-33,16384))
            self.assertLess(esp[1],root[0])
            self.assertLess(root[1],blocks-33)

    def test_geometry(self):
        for size in (0,127*MIB,128*MIB+1,2**40+MIB):
            with self.assertRaises(ValueError):layout(size)
        self.assertEqual(layout(1_000_204_886_016)[0],1_000_204_886_016//512)
        blocks,esp,root=layout(2**40)
        self.assertEqual(esp[0]%2048,0)
        self.assertEqual(root[0]%2048,0)
        self.assertEqual(blocks,2**31)

    def test_protected_paths(self):
        with tempfile.TemporaryDirectory() as d:
            p=Path(d)
            e=p/"efi";e.write_bytes(b"fixture")
            prog=p/"program";prog.write_bytes(b"fixture")
            target=p/"Windows.img";target.write_bytes(b"preserve")
            with self.assertRaises(ValueError):build(target,128*MIB,e,prog)
            self.assertEqual(target.read_bytes(),b"preserve")
            link=p/"alias";link.symlink_to(target)
            with self.assertRaises(ValueError):build(link,128*MIB,e,prog)
            with self.assertRaises(ValueError):build(p/"new",128*MIB,link,prog)
            self.assertEqual(target.read_bytes(),b"preserve")

if __name__=="__main__":unittest.main()
