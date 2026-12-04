"""Validate bounded orphan cleanup with sysVoid and independent e2fsck recovery."""
import argparse
import hashlib
from pathlib import Path
import re
import struct
import tempfile
from check_mutations import ROOT, run, manifest, clone_image
from journal_fixture import crc32c


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--quick", action="store_true")
    args = parser.parse_args()
    run("cargo", "build", "--locked", "--offline", "--manifest-path", str(ROOT / "tools/storage-check/Cargo.toml"), "--target", "x86_64-unknown-linux-gnu")
    binary = ROOT / "tools/storage-check/target/x86_64-unknown-linux-gnu/debug/sysvoid-storage-check"
    cases = 0
    with tempfile.TemporaryDirectory(prefix="sysvoid-orphans-") as directory:
        work = Path(directory)
        source = work / "source"
        source.mkdir()
        (source / "SYSVOID.TXT").write_bytes(bytes([0xA7])*8193)
        image = work / "base.img"
        with image.open("wb") as file:
            file.truncate(64*1024*1024)
        run("mke2fs", "-q", "-t", "ext4", "-b", "4096", "-I", "256", "-g", "512", "-N", "1024", "-J", "size=4", "-O", "none,has_journal,filetype,extent,64bit,metadata_csum,sparse_super", "-E", "lazy_itable_init=1,lazy_journal_init=0", "-d", str(source), str(image))
        run(str(binary), str(image), "create", "large.dat")
        # Let e2fsprogs construct a dense 64 KiB file whose sixteen data blocks
        # live in sixteen groups. This exceeds a twelve-block metadata transaction
        # without requiring a large amount of test data.
        blocks = []
        for group in range(32):
            free = run("debugfs", "-R", f"ffb 1 {group*512}", str(image)).stdout
            candidate = int(free.rsplit(":", 1)[1].strip().split()[0])
            if candidate//512 == group:
                blocks.append(candidate)
            if len(blocks) == 16:
                break
        assert len(blocks) == 16
        commands = work / "mapping.txt"
        commands.write_text("\n".join([
            *(f"setb {block}" for block in blocks),
            "extent_open /large.dat",
            *(f"set_bmap {index} {block}" for index, block in enumerate(blocks)),
            "extent_close",
            f"set_inode_field /large.dat size {16*4096}",
        ]) + "\n")
        run("debugfs", "-w", "-f", str(commands), str(image))
        run("e2fsck", "-fy", str(image), ok=(0, 1))
        run("e2fsck", "-fn", str(image))
        extracted = work / "fixture.bin"
        run(str(binary), str(image), "read", "large.dat", str(extracted))
        assert extracted.read_bytes() == bytes(16*4096)
        states = {}

        def verify(base: Path, operation: tuple[str, ...]) -> None:
            nonlocal cases
            old = manifest(base, work)
            golden = work / "golden.img"
            clone_image(base, golden)
            run(str(binary), str(golden), *operation)
            run("e2fsck", "-fn", str(golden))
            new = manifest(golden, work)
            assert old != new
            specified = {entry[0]: entry[1:] for entry in old}
            kind, path, *extra = operation
            if kind == "truncate":
                specified[path] = (hashlib.sha256(bytes(int(extra[0]))).hexdigest(), specified[path][1])
            elif kind == "remove":
                del specified[path]
            elif kind == "rename":
                specified[extra[0]] = specified.pop(path)
            assert new == tuple((path, *value) for path, value in sorted(specified.items()))
            cases += 1
            if args.quick:
                return
            for through in (False, True):
                options = ["--write-through"] if through else []
                measured = work / "measured.img"
                clone_image(base, measured)
                result = run(str(binary), *options, str(measured), *operation)
                count = int(re.search(r"events=(\d+)", result.stderr)[1])
                for event in range(1, count+1):
                    damaged = work / "damaged.img"
                    clone_image(base, damaged)
                    run(str(binary), *options, "--fail-at", str(event), str(damaged), *operation, ok=(75,))
                    oracle = work / "oracle.img"
                    clone_image(damaged, oracle)
                    run("e2fsck", "-fy", str(oracle), ok=(0, 1))
                    run("e2fsck", "-fn", str(oracle))
                    reference = manifest(oracle, work)
                    assert reference in (old, new), (operation, event, "e2fsck")
                    if kind == "remove" and not through:
                        with damaged.open("rb") as file:
                            file.seek(1024+0xe8)
                            head, = struct.unpack("<I", file.read(4))
                            if head:
                                file.seek(1024+0xC)
                                free, = struct.unpack("<I", file.read(4))
                                if free not in states:
                                    snapshot = work / f"cleanup-{len(states)}.img"
                                    clone_image(damaged, snapshot)
                                    states[free] = (snapshot, old, new)
                    run(str(binary), str(damaged), "check")
                    run("e2fsck", "-fn", str(damaged))
                    assert manifest(damaged, work) == reference, (operation, event, "sysVoid")
                    cases += 1
            print(f"PASS: {kind} across sixteen data groups agrees with e2fsck at every failure point", flush=True)

        verify(image, ("truncate", "large.dat", "77"))
        verify(image, ("truncate", "large.dat", "0"))
        verify(image, ("remove", "large.dat"))
        verify(image, ("rename", "SYSVOID.TXT", "large.dat"))
        # Interrupt cleanup again, including the beginning, middle, and final group.
        selected = sorted(states)
        selected = [selected[0], selected[len(selected)//2], selected[-1]] if selected else []
        for key in dict.fromkeys(selected):
            snapshot, old, new = states[key]
            measured = work / "recovery-measured.img"
            clone_image(snapshot, measured)
            result = run(str(binary), str(measured), "check")
            events = int(re.search(r"events=(\d+)", result.stderr)[1])
            for event in range(1, events+1):
                damaged = work / "recovery-failed.img"
                clone_image(snapshot, damaged)
                run(str(binary), "--fail-at", str(event), str(damaged), "check", ok=(75,))
                run(str(binary), str(damaged), "check")
                run("e2fsck", "-fn", str(damaged))
                assert manifest(damaged, work) in (old, new)
                cases += 1
        # Removing one hard link must leave the other link and its data intact.
        linked = work / "linked.img"
        clone_image(image, linked)
        run(str(binary), str(linked), "link", "large.dat", "alias.dat")
        run(str(binary), str(linked), "remove", "large.dat")
        assert "links=1 " in run(str(binary), str(linked), "stat", "alias.dat").stdout
        run(str(binary), str(linked), "read", "alias.dat", str(extracted))
        assert extracted.read_bytes() == bytes(16*4096)
        run("e2fsck", "-fn", str(linked))
        cases += 1
        # Reject invalid or cyclic chains before reclaiming any block.
        corrupt_base = work / "chain-base.img"
        clone_image(image, corrupt_base)
        run(str(binary), str(corrupt_base), "create", "other.dat")
        first = int(re.search(r"Inode:\s+(\d+)", run("debugfs", "-R", "stat /large.dat", str(corrupt_base)).stdout)[1])
        second = int(re.search(r"Inode:\s+(\d+)", run("debugfs", "-R", "stat /other.dat", str(corrupt_base)).stdout)[1])
        baseline = corrupt_base.read_bytes()
        table, = struct.unpack_from("<I", baseline, 4096+8)
        uuid_seed = crc32c(baseline[1024+104:1024+120])
        def set_next(raw: bytearray, number: int, following: int) -> None:
            offset = table*4096+(number-1)*256
            struct.pack_into("<I", raw, offset+0x14, following)
            struct.pack_into("<H", raw, offset+0x7C, 0)
            struct.pack_into("<H", raw, offset+0x82, 0)
            seed = crc32c(raw[offset+0x64:offset+0x68], crc32c(struct.pack("<I", number), uuid_seed))
            checksum = crc32c(raw[offset:offset+256], seed)
            struct.pack_into("<H", raw, offset+0x7C, checksum & 0xFFFF)
            struct.pack_into("<H", raw, offset+0x82, checksum >> 16)
        for kind in ("reserved", "unallocated", "cycle", "two-node-cycle"):
            raw = bytearray(baseline)
            head = 8 if kind == "reserved" else second+1 if kind == "unallocated" else first
            if kind == "cycle":
                set_next(raw, first, first)
            if kind == "two-node-cycle":
                set_next(raw, first, second)
                set_next(raw, second, first)
            struct.pack_into("<I", raw, 1024+0xE8, head)
            struct.pack_into("<I", raw, 2044, crc32c(raw[1024:2044]))
            damaged = work / "bad-chain.img"
            damaged.write_bytes(raw)
            run(str(binary), str(damaged), "check", ok=(1,))
            assert damaged.read_bytes() == raw, kind
            cases += 1
        print(f"PASS: {cases} orphan cleanup, restart, and hard-link cases", flush=True)


if __name__ == "__main__":
    main()
