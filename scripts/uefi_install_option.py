"""Prepare independent UEFI Boot#### data for a GPT sysVoid ESP.

No EFI variable writes. Firmware short-form HD device path, followed by
the dedicated loader path, per UEFI 2.11 sections 3.1.3 and 10.3.
"""
import struct
import uuid

LOADER = r"\EFI\SYSVOID\SYSVOID.EFI"
LABEL = "sysVoid OS"


def load_option(partition_guid, first_lba, sectors, partition_number=1):
    guid=uuid.UUID(str(partition_guid))
    if guid.int==0 or not 1<=partition_number<=128 or first_lba<34 or sectors<=0 or first_lba+sectors>2**64:
        raise ValueError("Invalid GPT ESP geometry")
    # Media Hard Drive Device Path, GPT partition signature.
    hd=struct.pack("<BBHIQQ16sBB",4,1,42,partition_number,first_lba,sectors,guid.bytes_le,2,2)
    path=(LOADER+"\0").encode("utf-16le")
    fp=struct.pack("<BBH",4,4,len(path)+4)+path
    end=b"\x7f\xff\x04\x00"
    device=hd+fp+end
    return struct.pack("<IH",1,len(device))+(LABEL+"\0").encode("utf-16le")+device


def new_number(existing):
    """Never replace an occupied boot number, even if the label matches."""
    used=set(existing)
    if any(not isinstance(i,int) or not 0<=i<=0xffff for i in used):
        raise ValueError("Invalid Boot#### inventory")
    for i in range(0x10000):
        if i not in used:
            return i
    raise ValueError("No free boot option number")


def append_order(order,number):
    """Keep every existing boot option in its original order."""
    if not 0<=number<=0xffff or any(not 0<=x<=0xffff for x in order) or len(set(order))!=len(order) or number in order:
        raise ValueError("BootOrder invalid or option already present")
    return [*order,number]
