"""Offline firmware option regression tests (no firmware variable access)."""
import struct
import unittest
import uuid
from uefi_install_option import load_option,new_number,append_order,LABEL,LOADER

class Options(unittest.TestCase):
    def test_encoding(self):
        g=uuid.UUID("aabbccdd-1122-3344-5566-778899aabbcc")
        b=load_option(g,2048,131072)
        flags,n=struct.unpack_from("<IH",b)
        self.assertEqual(flags,1)
        label=(LABEL+"\0").encode("utf-16le")
        self.assertEqual(b[6:6+len(label)],label)
        nodes=b[6+len(label):]
        self.assertEqual(len(nodes),n)
        self.assertEqual(struct.unpack_from("<BBHIQQ16sBB",nodes),
                         (4,1,42,1,2048,131072,g.bytes_le,2,2))
        typ,sub,length=struct.unpack_from("<BBH",nodes,42)
        self.assertEqual((typ,sub),(4,4))
        self.assertEqual(nodes[46:42+length].decode("utf-16le"),LOADER+"\0")
        self.assertEqual(nodes[42+length:],b"\x7f\xff\x04\x00")

    def test_protect_order(self):
        old=[7,1,8]
        number=new_number([0,1,7,8,12])
        self.assertEqual(number,2)
        self.assertEqual(append_order(old,number),[7,1,8,2])
        self.assertEqual(old,[7,1,8])
        for order,num in [([1],1),([1,1],2),([65536],0)]:
            with self.assertRaises(ValueError):append_order(order,num)

    def test_invalid(self):
        for args in [(uuid.UUID(int=0),2048,1),(uuid.uuid4(),1,1),(uuid.uuid4(),2048,0)]:
            with self.assertRaises(ValueError):load_option(*args)

if __name__=="__main__":unittest.main()
