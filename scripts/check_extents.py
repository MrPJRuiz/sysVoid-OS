"""Test external extent leaves, split/conversion recovery, and 64-bit file sizes."""
import argparse
from pathlib import Path
import re
import shutil
import struct
import tempfile
from check_mutations import ROOT, run, manifest
from journal_fixture import crc32c


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--quick", action="store_true")
    args = parser.parse_args()
    run("cargo", "build", "--locked", "--offline", "--manifest-path", str(ROOT / "tools/storage-check/Cargo.toml"), "--target", "x86_64-unknown-linux-gnu")
    binary = ROOT / "tools/storage-check/target/x86_64-unknown-linux-gnu/debug/sysvoid-storage-check"
    cases = 0
    with tempfile.TemporaryDirectory(prefix="sysvoid-extents-") as directory:
        work = Path(directory)
        image = work / "base.img"
        with image.open("wb") as file:
            file.truncate(32*1024*1024)
        run("mke2fs", "-q", "-t", "ext4", "-b", "4096", "-I", "256", "-O", "none,has_journal,filetype,extent,64bit,metadata_csum", "-E", "lazy_itable_init=0,lazy_journal_init=0", str(image))
        for name in ("fragment.dat", "spacer.dat"):
            run(str(binary), str(image), "create", name)
        run(str(binary), str(image), "fragment", "fragment.dat", "spacer.dat", "4")
        payload = work / "payload.bin"
        payload.write_bytes(bytes([0x93])*4096)
        run("e2fsck", "-fn", str(image))

        def verify(base: Path, operation: tuple[str, ...]) -> None:
            nonlocal cases
            old = manifest(base, work)
            golden = work / "golden.img"
            shutil.copyfile(base, golden)
            run(str(binary), str(golden), *operation)
            run("e2fsck", "-fn", str(golden))
            new = manifest(golden, work)
            assert old != new
            cases += 1
            if args.quick:
                return
            for through in (False, True):
                flags = ["--write-through"] if through else []
                measured = work / "measured.img"
                shutil.copyfile(base, measured)
                result = run(str(binary), *flags, str(measured), *operation)
                events = int(re.search(r"events=(\d+)", result.stderr)[1])
                for event in range(1, events+1):
                    damaged = work / "damaged.img"
                    shutil.copyfile(base, damaged)
                    run(str(binary), *flags, "--fail-at", str(event), str(damaged), *operation, ok=(75,))
                    run(str(binary), str(damaged), "check")
                    run("e2fsck", "-fn", str(damaged))
                    assert manifest(damaged, work) in (old, new), (operation, event, through)
                    cases += 1
            print(f"PASS: external extent {operation[0]} survives every injected failure", flush=True)

        verify(image, ("write", "fragment.dat", "16384", str(payload)))
        run(str(binary), str(image), "write", "fragment.dat", "16384", str(payload))
        stat = run("debugfs", "-R", "stat /fragment.dat", str(image)).stdout
        assert "(ETB0):" in stat
        expected = bytes([0x51])*16384 + payload.read_bytes()
        result = work / "read.bin"
        run(str(binary), str(image), "read", "fragment.dat", str(result))
        assert result.read_bytes() == expected
        verify(image, ("write", "fragment.dat", "3", str(payload)))
        verify(image, ("truncate", "fragment.dat", "77"))
        verify(image, ("truncate", "fragment.dat", "0"))
        verify(image, ("remove", "fragment.dat"))
        verify(image, ("rename", "fragment.dat", "spacer.dat"))
        # A checksum failure must refuse both reading and mutation without writes.
        raw = bytearray(image.read_bytes())
        number = int(re.search(r"Inode:\s+(\d+)", stat)[1])
        table, = struct.unpack_from("<I", raw, 4096+8)
        inode = table*4096+(number-1)*256
        low, high = struct.unpack_from("<IH", raw, inode+0x38)
        leaf = (low | high << 32)*4096
        damaged = work / "corrupt.img"
        raw[leaf+4092] ^= 1
        damaged.write_bytes(raw)
        run(str(binary), str(damaged), "read", "fragment.dat", str(result), ok=(1,))
        run(str(binary), str(damaged), "write", "fragment.dat", "0", str(payload), ok=(1,))
        assert damaged.read_bytes() == raw
        cases += 2
        # Valid checksums do not authorize data to alias its own tree metadata.
        semantic = bytearray(image.read_bytes())
        node, = struct.unpack_from("<I", semantic, inode+0x38)
        struct.pack_into("<HI", semantic, node*4096+12+6, 0, node)
        seed = crc32c(semantic[1024+104:1024+120])
        seed = crc32c(semantic[inode+0x64:inode+0x68], crc32c(struct.pack("<I", number), seed))
        struct.pack_into("<I", semantic, node*4096+4092, crc32c(semantic[node*4096:node*4096+4092], seed))
        damaged.write_bytes(semantic)
        run(str(binary), str(damaged), "read", "fragment.dat", str(result), ok=(1,))
        run(str(binary), str(damaged), "write", "fragment.dat", "0", str(payload), ok=(1,))
        assert damaged.read_bytes() == semantic
        cases += 2
        # Fill a leaf completely, then force a second index entry.
        split = work / "split.img"
        shutil.copyfile(image, split)
        run(str(binary), str(split), "create", "split.dat")
        run(str(binary), str(split), "create", "blocks.dat")
        run(str(binary), str(split), "fragment", "split.dat", "blocks.dat", "340")
        run("e2fsck", "-fn", str(split))
        verify(split, ("write", "split.dat", str(340*4096), str(payload)))
        run(str(binary), str(split), "write", "split.dat", str(340*4096), str(payload))
        run(str(binary), str(split), "read", "split.dat", str(result))
        assert result.read_bytes() == bytes([0x51])*340*4096 + payload.read_bytes()
        verify(split, ("truncate", "split.dat", str(339*4096+17)))
        verify(split, ("remove", "split.dat"))
        # The image is sparse: allocated data ranges read as zero before they are
        # initialized below, so a >4 GiB file need not consume >4 GiB of host space.
        large = work / "large.img"
        with large.open("wb") as file:
            file.truncate(8*1024**3)
        run("mke2fs", "-q", "-t", "ext4", "-b", "4096", "-I", "256", "-O", "none,has_journal,filetype,extent,64bit,metadata_csum,sparse_super,large_file,huge_file", "-E", "lazy_itable_init=1,lazy_journal_init=1", str(large))
        run(str(binary), str(large), "create", "huge.dat")
        length = 2**32 + 4096
        run("debugfs", "-w", "-R", f"fallocate /huge.dat 0 {length//4096-1}", str(large))
        run("debugfs", "-w", "-R", f"set_inode_field /huge.dat size {length}", str(large))
        information = run("debugfs", "-R", "stat /huge.dat", str(large)).stdout
        number = int(re.search(r"Inode:\s+(\d+)", information)[1])
        with large.open("r+b") as disk:
            disk.seek(1024)
            sb = disk.read(1024)
            seed = crc32c(sb[104:120])
            disk.seek(4096+8)
            table, = struct.unpack("<I", disk.read(4))
            disk.seek(table*4096+(number-1)*256)
            inode_data = disk.read(256)
            seed = crc32c(inode_data[0x64:0x68], crc32c(struct.pack("<I", number), seed))
            assert struct.unpack_from("<H", inode_data, 0x2E)[0] == 1
            count, = struct.unpack_from("<H", inode_data, 0x2A)
            for index in range(count):
                low, high = struct.unpack_from("<IH", inode_data, 0x38+index*12)
                address = (low | high << 32)*4096
                disk.seek(address)
                block = bytearray(disk.read(4096))
                entries, = struct.unpack_from("<H", block, 2)
                for entry in range(entries):
                    at = 12+entry*12+4
                    extent_length, = struct.unpack_from("<H", block, at)
                    if extent_length > 0x8000:
                        struct.pack_into("<H", block, at, extent_length-0x8000)
                struct.pack_into("<I", block, 4092, crc32c(block[:4092], seed))
                disk.seek(address)
                disk.write(block)
        run("e2fsck", "-fn", str(large))
        run(str(binary), str(large), "write", "huge.dat", str(2**32), str(payload))
        assert f"size={length} " in run(str(binary), str(large), "stat", "huge.dat").stdout
        run(str(binary), str(large), "read-range", "huge.dat", str(2**32), "4096", str(result))
        assert result.read_bytes() == payload.read_bytes()
        physical = int(run("debugfs", "-R", f"bmap /huge.dat {2**32//4096}", str(large)).stdout.strip())
        with large.open("rb") as file:
            file.seek(physical*4096)
            assert file.read(4096) == payload.read_bytes()
        run(str(binary), str(large), "write", "huge.dat", str(length), str(payload))
        assert f"size={length+4096} " in run(str(binary), str(large), "stat", "huge.dat").stdout
        run("e2fsck", "-fn", str(large))
        run(str(binary), str(large), "truncate", "huge.dat", str(2**32+17))
        run(str(binary), str(large), "read-range", "huge.dat", str(2**32), "4096", str(result))
        assert result.read_bytes() == bytes([0x93])*17
        run("e2fsck", "-fn", str(large))
        run(str(binary), str(large), "remove", "huge.dat")
        assert "File not found" in run("debugfs", "-R", "stat /huge.dat", str(large)).stderr
        run("e2fsck", "-fn", str(large))
        cases += 5
        print(f"PASS: {cases} extent-tree and large-file cases", flush=True)


if __name__ == "__main__":
    main()
