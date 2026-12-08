#!/usr/bin/env python3
"""Create a standalone sysVoid GPT installation *fixture*, only a new regular file.

Never opens a block device, edits an existing partition, or modifies NVRAM.
The current kernel is a read-only diagnostic preview, not a full installed OS.
"""
import argparse
import json
import os
from pathlib import Path
import shutil
import stat
import struct
import subprocess
import tempfile
import uuid
import zlib
from uefi_install_option import load_option

SECTOR=512
MIB=1024*1024
ESP_SIZE=64*MIB
ESP_TYPE=uuid.UUID("c12a7328-f81f-11d2-ba4b-00a0c93ec93b")
ROOT_TYPE=uuid.UUID("0fc63daf-8483-4772-8e79-3d69d8477de4")
TABLE_SECTORS=32


def layout(size):
    if size%SECTOR or not 128*MIB<=size<=2**40:
        raise ValueError("Choose a 512-byte-aligned image from 128 MiB to 1 TiB")
    blocks=size//SECTOR
    esp=(2048,2048+ESP_SIZE//SECTOR-1)
    root=(esp[1]+1,((blocks-33)//2048)*2048-1)
    if root[1]<root[0]+32*MIB//SECTOR-1:
        raise ValueError("Insufficient root partition")
    return blocks,esp,root


def entry(kind,ident,span,name):
    return struct.pack("<16s16sQQQ72s",kind.bytes_le,ident.bytes_le,*span,0,name.encode("utf-16le"))


def header(blocks,current,backup,table,disk,crc):
    b=bytearray(SECTOR)
    struct.pack_into("<8sIIIIQQQQ16sQIII",b,0,b"EFI PART",0x10000,92,0,0,current,backup,34,blocks-34,disk.bytes_le,table,128,128,crc)
    struct.pack_into("<I",b,16,zlib.crc32(b[:92]))
    return b


def gpt(stream,size,ids):
    blocks,esp,root=layout(size)
    disk,esp_id,root_id=ids
    if len(set(ids))!=3 or any(i.int==0 for i in ids):
        raise ValueError("Three unique nonzero GUIDs required")
    table=entry(ESP_TYPE,esp_id,esp,"sysVoid EFI")+entry(ROOT_TYPE,root_id,root,"sysVoid root")
    table=table.ljust(TABLE_SECTORS*SECTOR,b"\0")
    crc=zlib.crc32(table)
    mbr=bytearray(SECTOR)
    struct.pack_into("<B3sB3sII",mbr,446,0,b"\x00\x02\x00",0xee,b"\xff\xff\xff",1,min(blocks-1,0xffffffff))
    mbr[510:]=b"\x55\xaa"
    for lba,data in [(0,mbr),(1,header(blocks,1,blocks-1,2,disk,crc)),(2,table),
                     (blocks-33,table),(blocks-1,header(blocks,blocks-1,1,blocks-33,disk,crc))]:
        stream.seek(lba*SECTOR)
        stream.write(data)
    return esp,root


def require_regular(path):
    if path.is_symlink() or not stat.S_ISREG(path.stat().st_mode):
        raise ValueError("Input must be a regular file")


def build(output,size,efi,program):
    layout(size)
    for p in (efi,program):
        require_regular(p)
        if p.stat().st_size>16*MIB:
            raise ValueError("Boot component exceeds 16 MiB")
    if output.exists() or output.is_symlink():
        raise ValueError("Output must be a new file; refusing overwrite")
    for tool in ("mformat","mmd","mcopy","mke2fs","e2fsck","debugfs"):
        if not shutil.which(tool):
            raise ValueError("Missing host tool: "+tool)
    ids=tuple(uuid.uuid4() for _ in range(3))
    # Build in a private directory, then publish atomically without overwrite.
    with tempfile.TemporaryDirectory(prefix=".sysvoid-install-",dir=output.parent) as name:
        work=Path(name);esp_file=work/"esp.img";raw=work/"disk.img"
        with esp_file.open("xb") as f:f.truncate(ESP_SIZE)
        def run(*args):subprocess.run(args,check=True)
        run("mformat","-i",str(esp_file),"-F","-v","SYSVOIDEFI","::")
        run("mmd","-i",str(esp_file),"::/EFI","::/EFI/BOOT","::/EFI/SYSVOID")
        run("mcopy","-i",str(esp_file),str(efi),"::/EFI/BOOT/BOOTX64.EFI")
        run("mcopy","-i",str(esp_file),str(program),"::/EFI/SYSVOID/BOOTCHK.ELF")
        # Also expose a distinct loader path for future Boot#### registration.
        run("mcopy","-i",str(esp_file),str(efi),"::/EFI/SYSVOID/SYSVOID.EFI")
        # Initialize a bounded 32 MiB development root using the same
        # ext4 features qualified by the project's existing reader.
        # Leave remaining partition space available for future growth.
        root_image=work/"root.img"
        root_tree=work/"root-tree"
        (root_tree/"system"/"config").mkdir(parents=True)
        (root_tree/"system"/"config"/"install.txt").write_text("sysVoid installation preview\n")
        with root_image.open("xb") as f:f.truncate(32*MIB)
        run("mke2fs","-q","-t","ext4","-b","4096","-I","256","-m","0",
            "-O","none,has_journal,filetype,extent,64bit,metadata_csum",
            "-E","lazy_itable_init=0,lazy_journal_init=0","-d",str(root_tree),str(root_image))
        ownership=work/"ownership.txt"
        ownership.write_text("\n".join(f"set_inode_field /{p} {field} 0" for p in
            ("system","system/config","system/config/install.txt") for field in ("uid","gid"))+"\n")
        run("debugfs","-w","-f",str(ownership),str(root_image))
        run("e2fsck","-fn",str(root_image))
        with raw.open("x+b") as f:
            f.truncate(size)
            esp,root=gpt(f,size,ids)
            f.seek(esp[0]*SECTOR)
            with esp_file.open("rb") as source:shutil.copyfileobj(source,f)
            f.seek(root[0]*SECTOR)
            with root_image.open("rb") as source:shutil.copyfileobj(source,f)
            # The diagnostic kernel does not mount this root.
            f.flush();os.fsync(f.fileno())
        os.link(raw,output) # fails if the destination exists; no block-device writes
    return {"bytes":size,"disk_guid":str(ids[0]),"esp_guid":str(ids[1]),"root_guid":str(ids[2]),
            "esp_lba":esp,"root_lba":root,"efi_load_option_hex":load_option(ids[1],esp[0],esp[1]-esp[0]+1).hex(),"root":"32 MiB formatted ext4 development root; not mounted by kernel","scope":"read-only boot fixture; not physical installer"}


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--output",type=Path,required=True)
    p.add_argument("--bytes",type=int,default=256*MIB)
    p.add_argument("--efi",type=Path,default=Path("target/x86_64-unknown-uefi/release/sysvoid.efi"))
    p.add_argument("--program",type=Path,default=Path("target/x86_64-unknown-none/release/boot-check"))
    a=p.parse_args()
    try:print(json.dumps(build(a.output,a.bytes,a.efi,a.program),indent=2))
    except (ValueError,OSError,subprocess.CalledProcessError) as e:p.exit(1,str(e)+"\n")

if __name__=="__main__":main()
