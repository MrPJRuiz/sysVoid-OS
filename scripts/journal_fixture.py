"""Build a bounded JBD2 fixture and check replay with e2fsprogs."""

import shutil
import struct
import subprocess
from pathlib import Path

BLOCK_SIZE = 4096
MAGIC = 0xC03B3998
MULTI_PAYLOAD = struct.pack(">I", MAGIC) + bytes([0x91]) * (BLOCK_SIZE - 4)
JOURNAL_PAYLOAD = bytes(((index * 79) & 0xFF) ^ 0x33 for index in range(BLOCK_SIZE))


def crc32c(data: bytes, crc: int = 0xFFFFFFFF) -> int:
    for byte in data:
        crc ^= byte
        for _ in range(8):
            crc = (crc >> 1) ^ (0x82F63B78 if crc & 1 else 0)
    return crc


def make_journal_fixture(image: Path, mode: str, debugfs: str, e2fsck: str) -> None:
    def block_map(file: str, index: int) -> int:
        address = int(subprocess.check_output(
            [debugfs, "-R", f"bmap {file} {index}", str(image)], text=True,
            stderr=subprocess.DEVNULL,
        ).strip())
        if not 0 < address < image.stat().st_size // BLOCK_SIZE:
            raise SystemExit("Invalid physical block in JBD2 fixture")
        return address

    journal = [block_map("<8>", index) for index in range(11)]
    target = block_map("/SYSVOID.TXT", 1)
    if len(set([target, *journal])) != len(journal) + 1:
        raise SystemExit("Overlapping JBD2 fixture blocks")
    multi = mode.startswith("ext4-journal-multi") or mode in ("ext4-journal-publish-multi", "ext4-journal-prepare-multi")
    second_target = block_map("/SYSVOID.TXT", 0) if multi else None
    payload = JOURNAL_PAYLOAD
    commit_present = mode not in ("ext4-journal-uncommitted", "ext4-journal-multi-uncommitted")

    with image.open("r+b") as disk:
        disk.seek(1024)
        filesystem = bytearray(disk.read(1024))
        uuid = bytes(filesystem[104:120])
        seed = crc32c(uuid)
        flags, = struct.unpack_from("<I", filesystem, 0x60)
        struct.pack_into("<I", filesystem, 0x60, flags | 4)
        struct.pack_into("<I", filesystem, 0x3FC, crc32c(filesystem[:0x3FC]))
        disk.seek(1024)
        disk.write(filesystem)

        disk.seek(journal[0] * BLOCK_SIZE)
        superblock = bytearray(disk.read(BLOCK_SIZE))
        sequence, = struct.unpack_from(">I", superblock, 24)
        start = 1
        if mode == "ext4-journal-wrap":
            length, = struct.unpack_from(">I", superblock, 16)
            start = length - 2
            # Descriptor and data precede the end; commit and terminator follow it.
            journal = [journal[0], block_map("<8>", start), block_map("<8>", start + 1), *journal[1:9]]
            if len(set([target, *journal])) != len(journal) + 1:
                raise SystemExit("Overlapping wrapped journal fixture blocks")
        if mode == "ext4-journal-sequence-wrap":
            sequence = 0xFFFFFFFF
            struct.pack_into(">I", superblock, 24, sequence)
        struct.pack_into(">I", superblock, 28, start)
        struct.pack_into(">III", superblock, 36, 0, 0x12, 0)
        superblock[48:64] = uuid
        superblock[80] = 4
        struct.pack_into(">I", superblock, 0xFC, 0)
        struct.pack_into(">I", superblock, 0xFC, crc32c(superblock[:1024]))

        def transaction(tid: int, data: bytes, committed: bool) -> tuple[bytes, ...]:
            descriptor = bytearray(BLOCK_SIZE)
            checksum = crc32c(data, crc32c(struct.pack(">I", tid), seed))
            struct.pack_into(">7I", descriptor, 0, MAGIC, 1, tid, target, 0 if multi else 8, 0, checksum)
            descriptor[28:44] = uuid
            if multi:
                # Checksum covers escaped bytes stored in the journal, before restoration.
                escaped = bytes(4) + MULTI_PAYLOAD[4:]
                checksum = crc32c(escaped, crc32c(struct.pack(">I", tid), seed))
                struct.pack_into(">4I", descriptor, 44, second_target, 0xB, 0, checksum)
            struct.pack_into(">I", descriptor, BLOCK_SIZE - 4, crc32c(descriptor, seed))
            commit = bytearray(BLOCK_SIZE)
            if committed:
                struct.pack_into(">III", commit, 0, MAGIC, 2, tid)
                struct.pack_into(">I", commit, 16, crc32c(commit, seed))
            return (descriptor, data, escaped, commit) if multi else (descriptor, data, commit)

        records = [superblock]
        if mode in ("ext4-journal-tail", "ext4-journal-sequence-wrap"):
            records.extend(transaction(sequence, bytes([0x67]) * BLOCK_SIZE, True))
            sequence = (sequence + 1) & 0xFFFFFFFF
        records.extend(transaction(sequence, payload, commit_present))
        if mode in ("ext4-journal-tail", "ext4-journal-sequence-wrap"):
            records.extend(transaction((sequence + 1) & 0xFFFFFFFF, bytes([0xA7]) * BLOCK_SIZE, False))
        if mode == "ext4-journal-multi-tail":
            records.extend(transaction((sequence + 1) & 0xFFFFFFFF, bytes([0xA7]) * BLOCK_SIZE, False))
        records.extend([bytes(BLOCK_SIZE)] * (len(journal) - len(records)))
        for physical, block in zip(journal, records, strict=True):
            disk.seek(physical * BLOCK_SIZE)
            disk.write(block)

    # Replay a separate copy with the reference implementation.
    reference = image.with_name("ext4-reference.img")
    shutil.copyfile(image, reference)
    result = subprocess.run([e2fsck, "-fy", str(reference)], check=False)
    if result.returncode not in (0, 1):
        raise SystemExit("e2fsck failed to recover the reference fixture")
    subprocess.run([e2fsck, "-fn", str(reference)], check=True)
    extracted = image.with_name("journal-reference.txt")
    subprocess.run(
        [debugfs, "-R", f"dump /SYSVOID.TXT {extracted.name}", str(reference)],
        cwd=image.parent, check=True,
    )
    expected = bytearray((image.parent / "ext4-source" / "SYSVOID.TXT").read_bytes())
    if commit_present:
        expected[BLOCK_SIZE:2 * BLOCK_SIZE] = payload
        if multi:
            expected[:BLOCK_SIZE] = MULTI_PAYLOAD
    if extracted.read_bytes() != expected:
        raise SystemExit("e2fsck replay did not produce the expected file contents")

    corrupt = {
        "ext4-journal-corrupt": (2, 0),
        "ext4-journal-multi-corrupt": (3, 100),
        "ext4-journal-descriptor-corrupt": (1, 100),
        "ext4-journal-commit-corrupt": (3, 100),
    }
    if mode in corrupt:
        index, offset = corrupt[mode]
        with image.open("r+b") as disk:
            disk.seek(journal[index] * BLOCK_SIZE + offset)
            original = disk.read(1)
            disk.seek(-1, 1)
            disk.write(bytes([original[0] ^ 1]))

    if mode in ("ext4-journal-publish", "ext4-journal-prepare", "ext4-journal-publish-multi", "ext4-journal-prepare-multi", "ext4-journal-publish-guard"):
        with image.open("r+b") as disk:
            for index in range(1, 5 if multi else 4):
                disk.seek(journal[index] * BLOCK_SIZE)
                record = disk.read(BLOCK_SIZE)
                (image.parent / f"journal-publish-{index}.bin").write_bytes(record)
                disk.seek(journal[index] * BLOCK_SIZE)
                disk.write(bytes(BLOCK_SIZE))

    if mode in ("ext4-journal-target", "ext4-journal-multi-duplicate"):
        with image.open("r+b") as disk:
            disk.seek(journal[1] * BLOCK_SIZE)
            descriptor = bytearray(disk.read(BLOCK_SIZE))
            if mode == "ext4-journal-target":
                struct.pack_into(">I", descriptor, 12, target + 100)
            else:
                struct.pack_into(">I", descriptor, 44, target)
            struct.pack_into(">I", descriptor, BLOCK_SIZE - 4, 0)
            struct.pack_into(">I", descriptor, BLOCK_SIZE - 4, crc32c(descriptor, seed))
            disk.seek(journal[1] * BLOCK_SIZE)
            disk.write(descriptor)

    if mode == "ext4-journal-hole":
        # A valid inode checksum must not turn a missing journal descriptor into
        # an ordinary zero-filled sparse-file page. Keep its physical contents.
        with image.open("r+b") as disk:
            disk.seek(BLOCK_SIZE)
            descriptor = disk.read(64)
            table = struct.unpack_from("<I", descriptor, 8)[0] | struct.unpack_from("<I", descriptor, 0x28)[0] << 32
            address = table*BLOCK_SIZE + 7*256
            disk.seek(address)
            inode = bytearray(disk.read(256))
            count = struct.unpack_from("<H", inode, 0x2a)[0]
            depth = struct.unpack_from("<H", inode, 0x2e)[0]
            entries = [struct.unpack_from("<IHHI", inode, 0x34+12*i) for i in range(count)]
            if depth != 0 or not 1 <= count <= 3 or entries[0][0] != 0 or entries[0][1] <= 2:
                raise SystemExit("Unexpected journal extent layout for hole fixture")
            first, length, high, low = entries[0]
            physical = (high << 32) | low
            entries = [(0, 1, high, low), (2, length-2, (physical+2)>>32, (physical+2)&0xffffffff), *entries[1:]]
            struct.pack_into("<H", inode, 0x2a, len(entries))
            for index, entry in enumerate(entries):
                struct.pack_into("<IHHI", inode, 0x34+12*index, *entry)
            inode[0x7c:0x7e] = bytes(2)
            inode[0x82:0x84] = bytes(2)
            inode_seed = crc32c(inode[0x64:0x68], crc32c(struct.pack("<I", 8), seed))
            checksum = crc32c(inode, inode_seed)
            struct.pack_into("<H", inode, 0x7c, checksum & 0xffff)
            struct.pack_into("<H", inode, 0x82, checksum >> 16)
            disk.seek(address)
            disk.write(inode)
