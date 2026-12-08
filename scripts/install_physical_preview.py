#!/usr/bin/env python3
"""Experimental bare-metal *diagnostic preview* deployment from Linux live USB.

Refuses existing partitions/signatures, mounted disks, and any second internal
disk. Does not set EFI variables. No full desktop or native root mount yet.
Physical qualification is required before using this on real hardware.
"""
import argparse
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import struct
import subprocess
import tempfile

from build_install_disk import build, layout, MIB, SECTOR

BLKGETSIZE64 = 0x80081272
BLKSSZGET = 0x1268
BLKROGET = 0x125e
CHUNK = MIB


def candidate(rows, target):
    disks=[r for r in rows if r.get("type")=="disk"]
    matches=[r for r in disks if r.get("path")==target]
    if len(matches)!=1:
        raise ValueError("Target disk is absent or ambiguous")
    d=matches[0]
    if any(r is not d and r.get("tran")!="usb" for r in disks):
        raise ValueError("Disconnect or disable every other internal disk first")
    if (d.get("tran")!="nvme" or d.get("ro") or d.get("rm") or d.get("children")
        or any(d.get("mountpoints") or []) or d.get("fstype") or d.get("pttype")
        or not d.get("serial") or not d.get("model")):
        raise ValueError("Target must be an unpartitioned, unmounted writable NVMe with known identity")
    if d.get("log-sec")!=SECTOR or not isinstance(d.get("size"),int):
        raise ValueError("Only verified 512-byte logical sectors are admitted")
    layout(d["size"])
    return d


def inspect(by_id):
    if by_id.parent!=Path("/dev/disk/by-id") or not by_id.name.startswith("nvme-") or not by_id.is_symlink():
        raise ValueError("Select the whole NVMe using its stable /dev/disk/by-id/nvme-* link")
    target=by_id.resolve(strict=True)
    if not re.fullmatch(r"/dev/nvme[0-9]+n[0-9]+",str(target)):
        raise ValueError("Not a whole NVMe namespace")
    info=target.stat()
    if not stat.S_ISBLK(info.st_mode):
        raise ValueError("Not a block device")
    result=subprocess.run(["lsblk","--json","--bytes","--tree","--output",
        "PATH,TYPE,TRAN,SIZE,LOG-SEC,RO,RM,MODEL,SERIAL,MOUNTPOINTS,FSTYPE,PTTYPE"],
        capture_output=True,text=True,check=True)
    d=candidate(json.loads(result.stdout)["blockdevices"],str(target))
    holders=Path("/sys/class/block")/target.name/"holders"
    if not holders.is_dir() or any(holders.iterdir()):
        raise ValueError("Target has active block-device holders")
    return target,info.st_rdev,d


def number(fd,request,n):
    b=bytearray(n)
    fcntl.ioctl(fd,request,b,True)
    return int.from_bytes(b,"little")


def all_zero(fd,start,length):
    while length:
        size=min(CHUNK,length)
        b=os.pread(fd,size,start)
        if len(b)!=size or any(b):
            return False
        start+=size;length-=size
    return True


def extents(size):
    blocks,esp,root=layout(size)
    # The builder writes only GPT, the ESP, and a 32 MiB ext4 development root.
    # Publish backup GPT first, then payload, then primary GPT/MBR last.
    return [( (blocks-33)*SECTOR,33*SECTOR),
            (esp[0]*SECTOR,(esp[1]-esp[0]+1)*SECTOR),
            (root[0]*SECTOR,32*MIB),
            (0,34*SECTOR)]


def copy_and_verify(source,fd,size):
    if os.fstat(source.fileno()).st_size!=size:
        raise ValueError("Staged disk geometry changed")
    for start,length in extents(size):
        source.seek(start);offset=start;remaining=length;expected=hashlib.sha256()
        while remaining:
            b=source.read(min(CHUNK,remaining))
            if not b:raise OSError("Short staged image read")
            expected.update(b)
            at=0
            while at<len(b):
                n=os.pwrite(fd,b[at:],offset+at)
                if n<=0:raise OSError("Short target write")
                at+=n
            offset+=len(b);remaining-=len(b)
        os.fsync(fd)
        actual=hashlib.sha256();offset=start;remaining=length
        while remaining:
            b=os.pread(fd,min(CHUNK,remaining),offset)
            if not b:raise OSError("Short target readback")
            actual.update(b);offset+=len(b);remaining-=len(b)
        if actual.digest()!=expected.digest():
            raise OSError("Target readback mismatch; installation incomplete")


def deploy(by_id,serial,efi,program,apply):
    target,identity,d=inspect(by_id)
    if serial!=d["serial"]:
        raise ValueError("Exact target serial does not match")
    print(json.dumps({"path":str(target),"model":d["model"],"serial":d["serial"],
                      "bytes":d["size"],"scope":"diagnostic preview only",
                      "windows_protection":"other internal disks must be disconnected"},indent=2))
    if not apply:
        print("Plan only; no disk writes.")
        return
    if os.geteuid()!=0 or not os.isatty(0):
        raise ValueError("Apply requires a local interactive Linux root session")
    if input("Type INSTALL "+serial+" to write the selected empty NVMe: ")!="INSTALL "+serial:
        raise ValueError("Installation cancelled")
    # Construct the exact-sized sparse image off-device first.
    with tempfile.TemporaryDirectory(prefix="sysvoid-deploy-") as tmp:
        image=Path(tmp)/"install.img"
        report=build(image,d["size"],efi,program)
        latest,latest_id,latest_d=inspect(by_id)
        if (latest,latest_id,latest_d)!=(target,identity,d):
            raise ValueError("Disk inventory changed; refusing to write")
        fd=os.open(target,os.O_RDWR|os.O_EXCL|os.O_NOFOLLOW|os.O_CLOEXEC)
        try:
            s=os.fstat(fd)
            if not stat.S_ISBLK(s.st_mode) or s.st_rdev!=identity:
                raise ValueError("Opened device identity changed")
            if number(fd,BLKGETSIZE64,8)!=d["size"] or number(fd,BLKSSZGET,4)!=SECTOR or number(fd,BLKROGET,4)!=0:
                raise ValueError("Opened disk geometry or access changed")
            # Refuse even an unrecognized nonzero partition/signature area.
            if not all_zero(fd,0,MIB) or not all_zero(fd,d["size"]-MIB,MIB):
                raise ValueError("Disk boundary is not blank; refusing destructive overwrite")
            with image.open("rb") as source:
                copy_and_verify(source,fd,d["size"])
        finally:
            os.close(fd)
        print(json.dumps(report,indent=2))
        print("Preview media written and read back. Shut down before reconnecting Windows.")
        print("This is NOT a complete installed desktop. No EFI variables changed.")


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--target",type=Path,required=True)
    p.add_argument("--serial",required=True)
    p.add_argument("--efi",type=Path,required=True)
    p.add_argument("--program",type=Path,required=True)
    p.add_argument("--apply",action="store_true",help="Experimental destructive preview installation on a blank dedicated NVMe")
    a=p.parse_args()
    try:deploy(a.target,a.serial,a.efi,a.program,a.apply)
    except (ValueError,OSError,subprocess.CalledProcessError) as e:p.exit(1,str(e)+"\n")

if __name__=="__main__":main()
