"""Optional independent UEFI registration from Linux live USB, after preview install.

Plan-only by default. No disk writes. The existing Windows entry and all
other BootOrder entries are preserved; sysVoid is appended, not made default.
Physical firmware qualification is still required.
"""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import uuid
from uefi_install_option import LOADER,LABEL,append_order

ESP="c12a7328-f81f-11d2-ba4b-00a0c93ec93b"
ENTRY=re.compile(r"^Boot([0-9a-fA-F]{4})(\*?)\s+(.+)$")


def parse(text):
    entries={};order=None;next_boot=None
    for line in text.splitlines():
        if line.startswith("BootOrder:"):
            if order is not None:raise ValueError("Duplicate BootOrder")
            raw=line.split(":",1)[1].strip()
            if not re.fullmatch(r"[0-9A-Fa-f]{4}(,[0-9A-Fa-f]{4})*",raw):
                raise ValueError("Unexpected BootOrder")
            order=[int(x,16) for x in raw.split(",")]
        elif line.startswith("BootNext:"):
            next_boot=line.split(":",1)[1].strip().upper()
        elif m:=ENTRY.fullmatch(line):
            n=int(m[1],16)
            if n in entries:raise ValueError("Duplicate boot number")
            entries[n]=(m[2],m[3])
    if order is None or len(set(order))!=len(order) or any(n not in entries for n in order):
        raise ValueError("Invalid existing firmware order")
    return order,entries,next_boot


def read_options():
    r=subprocess.run(["efibootmgr","--verbose"],capture_output=True,text=True,check=True)
    return parse(r.stdout)


def confirm_new(before,after,guid):
    order,old,next_boot=before
    after_order,entries,after_next=after
    if after_order!=order or after_next!=next_boot or any(entries.get(n)!=v for n,v in old.items()):
        raise ValueError("Firmware options changed unexpectedly; stop and inspect")
    created=set(entries)-set(old)
    if len(created)!=1:raise ValueError("Expected exactly one new boot option")
    n=created.pop();active,entry=entries[n]
    normalized=entry.lower()
    if active!="*" or not entry.startswith(LABEL+" ") and not entry.startswith(LABEL+"\t"):
        raise ValueError("New option label/active state differs")
    if str(guid).lower() not in normalized or LOADER.lower() not in normalized:
        raise ValueError("New option does not identify the selected ESP and loader")
    return n,append_order(order,n)


def inspect_esp(partuuid):
    guid=uuid.UUID(partuuid)
    if guid.int==0:raise ValueError("Invalid ESP GUID")
    link=Path("/dev/disk/by-partuuid")/str(guid)
    part=link.resolve(strict=True)
    if not re.fullmatch(r"/dev/nvme\d+n\d+p1",str(part)):
        raise ValueError("Only first partition of dedicated NVMe is supported")
    result=subprocess.run(["lsblk","--json","--list","--output","PATH,TYPE,PARTUUID,PARTTYPE,PARTLABEL",str(part)],
                          check=True,capture_output=True,text=True)
    rows=json.loads(result.stdout)["blockdevices"]
    if len(rows)!=1:raise ValueError("Ambiguous ESP")
    d=rows[0]
    if (d.get("path")!=str(part) or d.get("type")!="part" or str(d.get("partuuid")).lower()!=str(guid)
        or str(d.get("parttype")).lower()!=ESP or d.get("partlabel")!="sysVoid EFI"):
        raise ValueError("Partition is not the generated sysVoid ESP")
    return guid,str(part).rsplit("p",1)[0]


def register(partuuid,apply):
    guid,disk=inspect_esp(partuuid)
    before=read_options()
    order,entries,next_boot=before
    if not any("Windows Boot Manager" in entries[n][1] for n in order):
        raise ValueError("Existing Windows Boot Manager not found in BootOrder; refuse dual-boot change")
    if any(v[1].startswith(LABEL+" ") or v[1].startswith(LABEL+"\t") for v in entries.values()):
        raise ValueError("A sysVoid option already exists; inspect rather than duplicate")
    print(json.dumps({"disk":disk,"esp":str(guid),"existing_order":[f"{n:04X}" for n in order],
                      "loader":LOADER,"scope":"append independent boot option, leave Windows priority unchanged"},indent=2))
    if not apply:return
    if os.geteuid()!=0 or not os.isatty(0):raise ValueError("Requires local interactive Linux root")
    if input("Type REGISTER "+str(guid)+": ")!="REGISTER "+str(guid):
        raise ValueError("Cancelled")
    if inspect_esp(partuuid)!=(guid,disk) or read_options()!=before:
        raise ValueError("Disk or firmware inventory changed")
    subprocess.run(["efibootmgr","--create-only","--disk",disk,"--part","1","--label",LABEL,"--loader",LOADER],check=True)
    after=read_options()
    n,new_order=confirm_new(before,after,guid)
    if read_options()!=after:raise ValueError("Firmware inventory changed before append")
    subprocess.run(["efibootmgr","--bootorder",",".join(f"{x:04X}" for x in new_order)],check=True)
    final=read_options()
    if final!=(new_order,after[1],next_boot):
        raise ValueError("Firmware verification failed; inspect manually; no automatic deletion")
    print("Registered sysVoid as Boot%04X; existing entries, order and BootNext preserved."%n)


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--esp-guid",required=True)
    p.add_argument("--apply",action="store_true")
    a=p.parse_args()
    try:register(a.esp_guid,a.apply)
    except (ValueError,OSError,subprocess.CalledProcessError) as e:p.exit(1,str(e)+"\n")

if __name__=="__main__":main()
