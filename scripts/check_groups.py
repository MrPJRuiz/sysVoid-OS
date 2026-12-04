"""Verify cross-group allocation, lazy bitmaps, and crash recovery on ext4 images."""
import argparse
import hashlib
from pathlib import Path
import re
import shutil
import struct
import tempfile
from check_mutations import ROOT, run


def pair(data: bytes, lo: int, hi: int) -> int:
    return struct.unpack_from("<H", data, lo)[0] | struct.unpack_from("<H", data, hi)[0] << 16


def file_contents(binary: Path, image: Path, path: str, work: Path) -> bytes | None:
    result = run("debugfs", "-R", f"stat /{path}", str(image))
    if "File not found" in result.stderr:
        return None
    output = work / "extracted.bin"
    run(str(binary), str(image), "read", path, str(output))
    return output.read_bytes()


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--quick", action="store_true")
    args = parser.parse_args()
    run("cargo", "build", "--locked", "--offline", "--manifest-path", str(ROOT / "tools/storage-check/Cargo.toml"), "--target", "x86_64-unknown-linux-gnu")
    binary = ROOT / "tools/storage-check/target/x86_64-unknown-linux-gnu/debug/sysvoid-storage-check"
    cases = 0
    with tempfile.TemporaryDirectory(prefix="sysvoid-groups-") as directory:
        work = Path(directory)
        source = work / "source"
        source.mkdir()
        (source / "SYSVOID.TXT").write_bytes(bytes([0x31]) * 8193)
        image = work / "groups.img"
        with image.open("wb") as file:
            file.truncate(262 * 1024 * 1024)
        run("mke2fs", "-q", "-t", "ext4", "-b", "4096", "-I", "256", "-g", "1024", "-N", "4096", "-J", "size=4", "-O", "none,has_journal,filetype,extent,64bit,metadata_csum,sparse_super", "-E", "lazy_itable_init=1,lazy_journal_init=0", "-d", str(source), str(image))
        run(str(binary), str(image), "mkdir", "many")
        # Fill exactly groups 0..63 so the next inode uses descriptor block two.
        run(str(binary), str(image), "create-many", "many", "4083")
        run("e2fsck", "-fn", str(image))
        listing = run(str(binary), str(image), "list", "many").stdout
        assert len(listing.splitlines()) == 4085
        listing_hash = hashlib.sha256(listing.encode()).digest()
        with image.open("rb") as file:
            file.seek(4096 + 64 * 64)
            descriptor = file.read(64)
        assert struct.unpack_from("<H", descriptor, 0x12)[0] & 1  # Still lazily initialized.
        payload = work / "payload.bin"
        payload.write_bytes(bytes([0x93]) * 4096)

        def verify(base: Path, operation: tuple[str, ...], path: str) -> None:
            nonlocal cases
            old = file_contents(binary, base, path, work)
            golden = work / "golden.img"
            shutil.copyfile(base, golden)
            run(str(binary), str(golden), *operation)
            run("e2fsck", "-fn", str(golden))
            new = file_contents(binary, golden, path, work)
            assert old != new
            cases += 1
            if args.quick:
                return
            for through in (False, True):
                options = ["--write-through"] if through else []
                measured = work / "measured.img"
                shutil.copyfile(base, measured)
                result = run(str(binary), *options, str(measured), *operation)
                count = int(re.search(r"events=(\d+)", result.stderr)[1])
                for event in range(1, count + 1):
                    failed = work / "failed.img"
                    shutil.copyfile(base, failed)
                    run(str(binary), *options, "--fail-at", str(event), str(failed), *operation, ok=(75,))
                    run(str(binary), str(failed), "check")
                    run("e2fsck", "-fn", str(failed))
                    assert file_contents(binary, failed, path, work) in (old, new), (operation, event, through)
                    actual = run(str(binary), str(failed), "list", "many").stdout
                    assert hashlib.sha256(actual.encode()).digest() == listing_hash
                    cases += 1
            print(f"PASS: {operation[0]} across allocation groups survives every injected failure", flush=True)

        verify(image, ("create", "cross.dat"), "cross.dat")
        run(str(binary), str(image), "create", "cross.dat")
        stat = run("debugfs", "-R", "stat /cross.dat", str(image)).stdout
        assert "Inode: 4097 " in stat, stat
        # Exhaust group zero's data space. The next write initializes group one's
        # block bitmap, while the inode stays in group 64.
        with image.open("rb") as file:
            file.seek(4096)
            descriptor = file.read(64)
        pages = pair(descriptor, 0xC, 0x2C)
        run(str(binary), str(image), "write-many", "cross.dat", str(pages))
        run("e2fsck", "-fn", str(image))
        old = file_contents(binary, image, "cross.dat", work)
        assert old == bytes([0x6D]) * (pages * 4096)
        verify(image, ("write", "cross.dat", str(len(old)), str(payload)), "cross.dat")
        run(str(binary), str(image), "write", "cross.dat", str(len(old)), str(payload))
        assert file_contents(binary, image, "cross.dat", work) == old + payload.read_bytes()
        verify(image, ("truncate", "cross.dat", "17"), "cross.dat")
        verify(image, ("remove", "cross.dat"), "cross.dat")
        run(str(binary), str(image), "remove", "cross.dat")
        run("e2fsck", "-fn", str(image))
        # The inode freed in group 64 must be immediately reusable.
        run(str(binary), str(image), "create", "reused.dat")
        assert "Inode: 4097 " in run("debugfs", "-R", "stat /reused.dat", str(image)).stdout
        run(str(binary), str(image), "write-many", "reused.dat", "1")
        run("e2fsck", "-fn", str(image))
        cases += 1
        print(f"PASS: {cases} multi-group allocation and crash-consistency cases", flush=True)


if __name__ == "__main__":
    main()
