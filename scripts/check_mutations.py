"""Exercise the shared no_std ext4 writer, including power loss at every I/O event."""
import argparse
import hashlib
from pathlib import Path
import re
import struct
import shutil
import subprocess
import tempfile

from journal_fixture import crc32c

ROOT = Path(__file__).resolve().parents[1]


def run(*args: str, ok=(0,)) -> subprocess.CompletedProcess:
    result = subprocess.run(args, capture_output=True, text=True)
    if result.returncode not in ok:
        raise RuntimeError(f"Command failed ({result.returncode}): {args}\n{result.stdout}\n{result.stderr}")
    return result


def clone_image(source: Path, destination: Path) -> None:
    # Keep zero-filled disposable media sparse; use reflinks when supported.
    run("cp", "--reflink=auto", "--sparse=always", "--", str(source), str(destination))


def manifest(image: Path, work: Path) -> tuple:
    extracted = work / "extracted"
    shutil.rmtree(extracted, ignore_errors=True)
    extracted.mkdir()
    run("debugfs", "-R", f"rdump / {extracted}", str(image))
    entries = []
    for path in sorted(extracted.rglob("*")):
        relative = str(path.relative_to(extracted))
        if path.is_dir():
            entries.append((relative, "directory", path.stat().st_mode & 0o777))
        else:
            entries.append((relative, hashlib.sha256(path.read_bytes()).hexdigest(), path.stat().st_mode & 0o777))
    return tuple(entries)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--quick", action="store_true", help="Skip exhaustive failure injection")
    parser.add_argument("--target-dir", type=Path, default=ROOT / "tools/storage-check/target")
    args = parser.parse_args()
    run("cargo", "build", "--locked", "--offline", "--manifest-path", str(ROOT / "tools/storage-check/Cargo.toml"), "--target", "x86_64-unknown-linux-gnu", "--target-dir", str(args.target_dir))
    binary = args.target_dir / "x86_64-unknown-linux-gnu/debug/sysvoid-storage-check"
    cases = 0
    with tempfile.TemporaryDirectory(prefix="sysvoid-mutations-") as directory:
        work = Path(directory)
        source = work / "source"
        source.mkdir()
        original = bytes((index * 41 & 255) ^ (index // 4096) ^ 0x5A for index in range(8193))
        (source / "SYSVOID.TXT").write_bytes(original)
        base = work / "base.img"
        with base.open("wb") as file:
            file.truncate(32 * 1024 * 1024)
        run("mke2fs", "-q", "-t", "ext4", "-b", "4096", "-I", "256", "-O", "none,has_journal,filetype,extent,64bit,metadata_csum", "-E", "lazy_itable_init=0,lazy_journal_init=0", "-d", str(source), str(base))
        payload = work / "payload.bin"
        payload.write_bytes(bytes((i * 47 & 255) ^ 0x9A for i in range(4096)))
        run(str(binary), str(base), "check")
        for operation in (("mkdir", "system"), ("mkdir", "system/config"), ("create", "system/config/users"), ("write", "system/config/users", "0", str(payload))):
            run(str(binary), str(base), *operation)
        run("e2fsck", "-fn", str(base))
        operations = [
            ("link", "SYSVOID.TXT", "system/config/alias"),
            ("create", "system/config/new"),
            ("mkdir", "system/config/newdir"),
            ("write", "SYSVOID.TXT", "8193", str(payload)),
            ("write", "SYSVOID.TXT", "9000", str(payload)),
            ("write", "system/config/users", "3", str(payload)),
            ("truncate", "SYSVOID.TXT", "77"),
            ("truncate", "SYSVOID.TXT", "0"),
            ("truncate", "SYSVOID.TXT", "16000"),
            ("attributes", "system/config/users"),
            ("remove", "system/config/users"),
            ("rename", "system/config/users", "system/users"),
            ("rename", "SYSVOID.TXT", "system/config/users"),
            ("rename", "system/config", "config"),
        ]
        old = manifest(base, work)
        recovery_states = {}
        for operation in operations:
            golden = work / "golden.img"
            shutil.copyfile(base, golden)
            good = run(str(binary), str(golden), *operation)
            run("e2fsck", "-fn", str(golden))
            expected = manifest(golden, work)
            # Check the operation's specified result independently of the implementation.
            specified = {entry[0]: entry[1:] for entry in old}
            kind, path, *extra = operation
            if kind == "link":
                specified[extra[0]] = specified[path]
                assert "links=2 " in run(str(binary), str(golden), "stat", path).stdout
            elif kind == "create":
                specified[path] = (hashlib.sha256(b"").hexdigest(), 0o600)
            elif kind == "mkdir":
                specified[path] = ("directory", 0o700)
            elif kind in ("write", "truncate"):
                previous = original if path == "SYSVOID.TXT" else payload.read_bytes()
                if kind == "truncate":
                    length = int(extra[0])
                    contents = previous[:length] + bytes(max(0, length-len(previous)))
                else:
                    offset = int(extra[0]); contents = bytearray(previous)
                    contents.extend(bytes(max(0, offset-len(contents))))
                    contents[offset:offset+4096] = payload.read_bytes()
                specified[path] = (hashlib.sha256(contents).hexdigest(), specified[path][1])
            elif kind == "attributes":
                specified[path] = (specified[path][0], 0o640)
                attributes = run(str(binary), str(golden), "stat", path).stdout
                assert "uid=70000 gid=80000 mode=640" in attributes
            elif kind == "remove":
                del specified[path]
            elif kind == "rename":
                target = extra[0]
                for name in tuple(specified):
                    if name == path or name.startswith(path + "/"):
                        specified[target + name[len(path):]] = specified.pop(name)
            wanted = tuple((name, *value) for name, value in sorted(specified.items()))
            assert expected == wanted, (operation, expected, wanted)
            assert expected != old, operation
            cases += 1
            if args.quick:
                continue
            for through in (False, True):
                flags = ["--write-through"] if through else []
                measured = work / "measured.img"
                shutil.copyfile(base, measured)
                result = run(str(binary), *flags, str(measured), *operation)
                events = int(re.search(r"events=(\d+)", result.stderr)[1])
                for event in range(1, events + 1):
                    damaged = work / "damaged.img"
                    shutil.copyfile(base, damaged)
                    failed = run(str(binary), *flags, "--fail-at", str(event), str(damaged), *operation, ok=(75,))
                    if operation[0] == "write" and operation[1] == "SYSVOID.TXT" and not through:
                        raw = damaged.read_bytes()
                        sb_flags, = struct.unpack_from("<I", raw, 1024+0x60)
                        table, = struct.unpack_from("<I", raw, 4096+8)
                        journal_inode = table*4096 + 7*256
                        high, low = struct.unpack_from("<HI", raw, journal_inode+0x28+12+6)
                        journal = ((high << 32) | low)*4096
                        start, = struct.unpack_from(">I", raw, journal+28)
                        descriptor = raw[journal+4096:journal+8192]
                        count = 0; at = 12
                        if descriptor[:4] == bytes.fromhex("c03b3998"):
                            while count < 12:
                                tag, = struct.unpack_from(">I", descriptor, at+4); count += 1
                                at += 16 + (0 if tag & 2 else 16)
                                if tag & 8: break
                        commit = raw[journal+(count+2)*4096:journal+(count+2)*4096+4] if count else b""
                        state = (bool(sb_flags & 4), start, bool(count), commit == bytes.fromhex("c03b3998"))
                        if sb_flags & 4 and state not in recovery_states:
                            snapshot = work / f"recovery-{len(recovery_states)}.img"
                            shutil.copyfile(damaged, snapshot)
                            recovery_states[state] = (snapshot, expected)
                    run(str(binary), str(damaged), "check")
                    run("e2fsck", "-fn", str(damaged))
                    actual = manifest(damaged, work)
                    if actual not in (old, expected):
                        raise AssertionError(f"Nonatomic result: {operation}, event {event}, write-through={through}: {actual}")
                    cases += 1
            print(f"PASS: {operation[0]} {operation[1]} survives all injected failure points", flush=True)
        for snapshot, expected in recovery_states.values():
            measured = work / "measured-recovery.img"
            shutil.copyfile(snapshot, measured)
            result = run(str(binary), str(measured), "check")
            events = int(re.search(r"events=(\d+)", result.stderr)[1])
            for event in range(1, events + 1):
                damaged = work / "recovery-failed.img"
                shutil.copyfile(snapshot, damaged)
                run(str(binary), "--fail-at", str(event), str(damaged), "check", ok=(75,))
                run(str(binary), str(damaged), "check")
                run("e2fsck", "-fn", str(damaged))
                assert manifest(damaged, work) in (old, expected), ("recovery failure", event)
                cases += 1
        print(f"PASS: interrupted recovery tested in {len(recovery_states)} distinct durable states", flush=True)
        # Directory expansion and immediate inode/block reuse.
        expanded = work / "expanded.img"
        shutil.copyfile(base, expanded)
        names = ["system/config/" + str(i) + "x"*200 for i in range(24)]
        for name in names:
            run(str(binary), str(expanded), "create", name)
        run("e2fsck", "-fn", str(expanded))
        listing = run(str(binary), str(expanded), "list", "system/config").stdout.splitlines()
        found = {line.split(" ", 2)[2] for line in listing}
        assert found == {".", "..", "users", *(name.rsplit("/", 1)[1] for name in names)}
        for name in names:
            run(str(binary), str(expanded), "remove", name)
        run("e2fsck", "-fn", str(expanded))
        assert manifest(expanded, work) == old
        cases += 48
        # Discard must preserve every allocated block, including all journal blocks.
        trimmed = work / "trimmed.img"
        shutil.copyfile(base, trimmed)
        raw = trimmed.read_bytes()
        bitmap, = struct.unpack_from("<I", raw, 4096)
        allocation = raw[bitmap*4096:(bitmap+1)*4096]
        allocated = [block for block in range(len(raw)//4096) if allocation[block//8] & (1 << (block%8))]
        before = hashlib.sha256(b"".join(raw[b*4096:(b+1)*4096] for b in allocated)).digest()
        run(str(binary), str(trimmed), "trim")
        after = trimmed.read_bytes()
        assert hashlib.sha256(b"".join(after[b*4096:(b+1)*4096] for b in allocated)).digest() == before
        assert manifest(trimmed, work) == old
        run("e2fsck", "-fn", str(trimmed))
        cases += 1
        # Invalid operations must preserve every byte of the image.
        rejected = [
            ("remove", "system"), ("mkdir", "system/config"),
            ("create", "../escape"), ("create", "/absolute"),
            ("rename", "system", "system/config/cycle"),
            ("rename", "SYSVOID.TXT", "system"),
            ("write", "SYSVOID.TXT", str(2**64-1), str(payload)),
        ]
        for operation in rejected:
            candidate = work / "rejected.img"
            shutil.copyfile(base, candidate)
            before = candidate.read_bytes()
            run(str(binary), str(candidate), *operation, ok=(1,))
            if candidate.read_bytes() != before:
                raise AssertionError(f"Rejected operation changed the image: {operation}")
            cases += 1
        # Corrupt metadata must be refused before any write, even if CRCs were
        # recomputed around a semantically invalid bitmap or extent.
        baseline = base.read_bytes()
        table, = struct.unpack_from("<I", baseline, 4096+8)
        blockmap, inodemap = struct.unpack_from("<II", baseline, 4096)
        stat = run("debugfs", "-R", "stat /SYSVOID.TXT", str(base))
        number = int(re.search(r"Inode:\s+(\d+)", stat.stdout)[1])
        file_inode = table*4096 + (number-1)*256
        uuid_seed = crc32c(baseline[1024+104:1024+120])
        journal_inode = table*4096 + 7*256
        high, low = struct.unpack_from("<HI", baseline, journal_inode+0x28+12+6)
        journal = ((high << 32) | low)*4096
        damage_cases = ("block-bitmap", "inode-bitmap", "group", "journal", "reserved-block", "reserved-inode", "metadata-extent", "overlapping-extents", "journal-layout")
        for damage in damage_cases:
            corrupt = work / "corrupt.img"
            raw = bytearray(baseline)
            if damage in ("block-bitmap", "inode-bitmap", "group", "journal"):
                address = {"block-bitmap": blockmap*4096+100, "inode-bitmap": inodemap*4096+100, "group":4096+0x1E, "journal":journal+0xFC}[damage]
                raw[address] ^= 1
            elif damage in ("reserved-block", "reserved-inode"):
                inode = damage == "reserved-inode"
                bit = 7 if inode else table
                start = (inodemap if inode else blockmap)*4096
                raw[start+bit//8] &= ~(1 << (bit%8))
                lo, hi, sb, checksum_lo, checksum_hi, length = (0xE, 0x2E, 0x10, 0x1A, 0x3A, 1024) if inode else (0xC, 0x2C, 0xC, 0x18, 0x38, 4096)
                count = struct.unpack_from("<H", raw, 4096+lo)[0] + (struct.unpack_from("<H", raw, 4096+hi)[0] << 16) + 1
                struct.pack_into("<H", raw, 4096+lo, count & 0xFFFF)
                struct.pack_into("<H", raw, 4096+hi, count >> 16)
                struct.pack_into("<I", raw, 1024+sb, count)
                checksum = crc32c(raw[start:start+length], uuid_seed)
                struct.pack_into("<H", raw, 4096+checksum_lo, checksum & 0xFFFF)
                struct.pack_into("<H", raw, 4096+checksum_hi, checksum >> 16)
                struct.pack_into("<H", raw, 4096+0x1E, 0)
                checksum = crc32c(raw[4096:4160], crc32c(bytes(4), uuid_seed))
                struct.pack_into("<H", raw, 4096+0x1E, checksum & 0xFFFF)
                struct.pack_into("<I", raw, 1024+0x3FC, crc32c(raw[1024:2044]))
            elif damage == "journal-layout":
                length, = struct.unpack_from("<H", raw, journal_inode+0x34+4)
                struct.pack_into("<H", raw, journal_inode+0x2A, 2)
                struct.pack_into("<H", raw, journal_inode+0x34+4, length-1)
                struct.pack_into("<IHHI", raw, journal_inode+0x40, length-1, 1, 0, 1)
                struct.pack_into("<H", raw, journal_inode+0x7C, 0)
                struct.pack_into("<H", raw, journal_inode+0x82, 0)
                seed = crc32c(raw[journal_inode+0x64:journal_inode+0x68], crc32c(struct.pack("<I", 8), uuid_seed))
                checksum = crc32c(raw[journal_inode:journal_inode+256], seed)
                struct.pack_into("<H", raw, journal_inode+0x7C, checksum & 0xFFFF)
                struct.pack_into("<H", raw, journal_inode+0x82, checksum >> 16)
            else:
                if damage == "metadata-extent":
                    struct.pack_into("<HI", raw, file_inode+0x28+12+6, 0, 1)
                else:
                    physical, = struct.unpack_from("<I", raw, file_inode+0x28+12+8)
                    struct.pack_into("<H", raw, file_inode+0x2A, 2)
                    struct.pack_into("<H", raw, file_inode+0x34+4, 1)
                    struct.pack_into("<IHHI", raw, file_inode+0x40, 1, 2, 0, physical)
                generation = raw[file_inode+0x64:file_inode+0x68]
                seed = crc32c(generation, crc32c(struct.pack("<I", number), uuid_seed))
                struct.pack_into("<H", raw, file_inode+0x7C, 0)
                struct.pack_into("<H", raw, file_inode+0x82, 0)
                checksum = crc32c(raw[file_inode:file_inode+256], seed)
                struct.pack_into("<H", raw, file_inode+0x7C, checksum & 0xFFFF)
                struct.pack_into("<H", raw, file_inode+0x82, checksum >> 16)
            corrupt.write_bytes(raw)
            run(str(binary), str(corrupt), "write", "SYSVOID.TXT", "0", str(payload), ok=(1,))
            assert corrupt.read_bytes() == raw, damage
            cases += 1
        print("PASS: allocation, inode, journal, and semantic corruption guards preserve the entire image", flush=True)
        # Full disks must fail before publishing an allocation update.
        full = work / "full.img"
        shutil.copyfile(base, full)
        filler = work / "filler.bin"
        with filler.open("wb") as file:
            for _ in range(32):
                file.write(bytes([0x39]) * 1024 * 1024)
        run("debugfs", "-w", "-R", f"write {filler} /full", str(full))
        run("e2fsck", "-fn", str(full))
        before = hashlib.sha256(full.read_bytes()).digest()
        result = run(str(binary), str(full), "write", "SYSVOID.TXT", "8193", str(payload), ok=(1,))
        assert "no space left" in result.stderr
        assert hashlib.sha256(full.read_bytes()).digest() == before
        cases += 1
        # Inode exhaustion, including allocation across inode-table pages.
        tiny = work / "tiny.img"
        with tiny.open("wb") as file:
            file.truncate(8 * 1024 * 1024)
        run("mke2fs", "-q", "-t", "ext4", "-b", "4096", "-I", "256", "-N", "32", "-O", "none,has_journal,filetype,extent,64bit,metadata_csum", "-E", "lazy_itable_init=0,lazy_journal_init=0", str(tiny))
        run(str(binary), str(tiny), "check")
        exhausted = False
        for index in range(100):
            before = hashlib.sha256(tiny.read_bytes()).digest()
            result = run(str(binary), str(tiny), "create", f"entry-{index}", ok=(0, 1))
            if result.returncode == 1:
                assert "no free inodes" in result.stderr
                assert hashlib.sha256(tiny.read_bytes()).digest() == before
                exhausted = True
                break
        assert exhausted
        run("e2fsck", "-fn", str(tiny))
        cases += 1
        # A valid 256-byte inode may contain only the low checksum field.
        short_inode = work / "short-inode.img"
        raw = bytearray(baseline)
        raw[file_inode+0x80:file_inode+256] = bytes(128)
        struct.pack_into("<H", raw, file_inode+0x7C, 0)
        generation = raw[file_inode+0x64:file_inode+0x68]
        seed = crc32c(generation, crc32c(struct.pack("<I", number), uuid_seed))
        struct.pack_into("<H", raw, file_inode+0x7C, crc32c(raw[file_inode:file_inode+256], seed) & 0xFFFF)
        short_inode.write_bytes(raw)
        run("e2fsck", "-fn", str(short_inode))
        run(str(binary), str(short_inode), "write", "SYSVOID.TXT", "8193", str(payload))
        run("e2fsck", "-fn", str(short_inode))
        extracted = work / "short-result.bin"
        run(str(binary), str(short_inode), "read", "SYSVOID.TXT", str(extracted))
        assert extracted.read_bytes() == original + payload.read_bytes()
        cases += 1
        print("PASS: full-disk, inode-exhaustion, and short-inode-checksum boundaries", flush=True)
        print(f"PASS: {cases} mutation and crash-consistency cases", flush=True)


if __name__ == "__main__":
    main()
