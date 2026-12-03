"""Build a bounded JBD2 fixture and check replay with e2fsprogs."""

import shutil
import struct
import subprocess
from pathlib import Path

BLOCK_SIZE = 4096
MAGIC = 0xC03B3998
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
    payload = JOURNAL_PAYLOAD
    commit_present = mode != "ext4-journal-uncommitted"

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
        struct.pack_into(">I", superblock, 28, 1)
        struct.pack_into(">III", superblock, 36, 0, 0x12, 0)
        superblock[48:64] = uuid
        superblock[80] = 4
        struct.pack_into(">I", superblock, 0xFC, 0)
        struct.pack_into(">I", superblock, 0xFC, crc32c(superblock[:1024]))

        def transaction(tid: int, data: bytes, committed: bool) -> tuple[bytes, bytes, bytes]:
            descriptor = bytearray(BLOCK_SIZE)
            checksum = crc32c(data, crc32c(struct.pack(">I", tid), seed))
            struct.pack_into(">7I", descriptor, 0, MAGIC, 1, tid, target, 8, 0, checksum)
            descriptor[28:44] = uuid
            struct.pack_into(">I", descriptor, BLOCK_SIZE - 4, crc32c(descriptor, seed))
            commit = bytearray(BLOCK_SIZE)
            if committed:
                struct.pack_into(">III", commit, 0, MAGIC, 2, tid)
                struct.pack_into(">I", commit, 16, crc32c(commit, seed))
            return descriptor, data, commit

        records = [superblock]
        if mode == "ext4-journal-tail":
            records.extend(transaction(sequence, bytes([0x67]) * BLOCK_SIZE, True))
            sequence = (sequence + 1) & 0xFFFFFFFF
        records.extend(transaction(sequence, payload, commit_present))
        if mode == "ext4-journal-tail":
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
    if extracted.read_bytes() != expected:
        raise SystemExit("e2fsck replay did not produce the expected file contents")

    if mode == "ext4-journal-corrupt":
        with image.open("r+b") as disk:
            disk.seek(journal[2] * BLOCK_SIZE)
            disk.write(bytes([payload[0] ^ 1]))
