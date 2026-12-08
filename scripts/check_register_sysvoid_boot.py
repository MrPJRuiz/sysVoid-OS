"""Firmware registration planner tests; no efibootmgr or EFI writes."""
import unittest
from register_sysvoid_boot import parse,confirm_new
from uuid import UUID
GUID=UUID("aabbccdd-1122-3344-5566-778899aabbcc")
OLD="BootCurrent: 0007\nBootNext: 0007\nBootOrder: 0001,0007\nBoot0001* Windows Boot Manager\tHD(1,GPT,other)\nBoot0007* UEFI USB\tUSB(1)\n"
NEW=f"Boot0002* sysVoid OS\tHD(1,GPT,{GUID},0x800,0x20000)/File(\\EFI\\SYSVOID\\SYSVOID.EFI)\n"
class Registration(unittest.TestCase):
    def test_append(self):
        before=parse(OLD);after=parse(OLD+NEW)
        self.assertEqual(confirm_new(before,after,GUID),(2,[1,7,2]))
        self.assertEqual(before[0],[1,7])
    def test_refuse(self):
        before=parse(OLD)
        for altered in [OLD.replace("0001,0007","0007,0001")+NEW,
                        OLD.replace("BootNext: 0007","BootNext: 0002")+NEW,
                        OLD.replace("Windows Boot Manager","changed")+NEW,
                        OLD+NEW.replace(str(GUID),str(UUID(int=1))),
                        OLD+NEW.replace("SYSVOID.EFI","OTHER.EFI"),
                        OLD+NEW+NEW.replace("Boot0002","Boot0003")]:
            with self.assertRaises(ValueError):confirm_new(before,parse(altered),GUID)
        with self.assertRaises(ValueError):parse(OLD.replace("0001,0007","0001,0001"))
if __name__=="__main__":unittest.main()
