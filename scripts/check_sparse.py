"""Check sparse extents, zero exposure, and interruption recovery against e2fsprogs."""
import argparse
from pathlib import Path
import re
import struct
import tempfile
from check_mutations import ROOT, run, manifest, clone_image


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--quick', action='store_true')
    args = parser.parse_args()
    target = ROOT / 'target/sparse-host'
    run('cargo', 'build', '--locked', '--offline', '--manifest-path', str(ROOT / 'tools/storage-check/Cargo.toml'), '--target', 'x86_64-unknown-linux-gnu', '--target-dir', str(target))
    binary = target / 'x86_64-unknown-linux-gnu/debug/sysvoid-storage-check'
    cases = 0
    with tempfile.TemporaryDirectory(prefix='sysvoid-sparse-') as directory:
        work = Path(directory)
        base = work / 'base.img'
        with base.open('wb') as file:
            file.truncate(32*1024*1024)
        run('mke2fs', '-q', '-t', 'ext4', '-b', '4096', '-I', '256', '-O', 'none,has_journal,filetype,extent,64bit,metadata_csum', '-E', 'lazy_itable_init=0,lazy_journal_init=0', str(base))
        payload = work / 'payload.bin'
        payload.write_bytes(bytes([0x93])*4096)
        run(str(binary), str(base), 'create', 'sparse.dat')
        expected = bytearray()
        # Insert out of order, including a leading hole and an external leaf.
        for offset in (40960, 8192, 73728, 24576, 57344):
            run(str(binary), str(base), 'write', 'sparse.dat', str(offset), str(payload))
            expected.extend(bytes(max(0, offset+4096-len(expected))))
            expected[offset:offset+4096] = payload.read_bytes()
            run('e2fsck', '-fn', str(base))
        extracted = work / 'data.bin'
        run(str(binary), str(base), 'read', 'sparse.dat', str(extracted))
        assert extracted.read_bytes() == expected
        stat = run('debugfs', '-R', 'stat /sparse.dat', str(base)).stdout
        assert '(ETB0):' in stat and 'Blockcount: 48' in stat, stat
        cases += 1

        def verify(image: Path, operation: tuple[str, ...], contents: bytes | None) -> None:
            nonlocal cases
            old = manifest(image, work)
            golden = work / 'golden.img'
            clone_image(image, golden)
            run(str(binary), str(golden), *operation)
            run('e2fsck', '-fn', str(golden))
            new = manifest(golden, work)
            if contents is not None:
                run(str(binary), str(golden), 'read', 'sparse.dat', str(extracted))
                assert extracted.read_bytes() == contents
                run('debugfs', '-R', f'dump /sparse.dat {extracted}', str(golden))
                assert extracted.read_bytes() == contents
            assert old != new
            cases += 1
            if args.quick:
                return
            for through in (False, True):
                flags = ['--write-through'] if through else []
                measured = work / 'measured.img'
                clone_image(image, measured)
                result = run(str(binary), *flags, str(measured), *operation)
                events = int(re.search(r'events=(\d+)', result.stderr)[1])
                for event in range(1, events+1):
                    damaged = work / 'damaged.img'
                    clone_image(image, damaged)
                    run(str(binary), *flags, '--fail-at', str(event), str(damaged), *operation, ok=(75,))
                    oracle = work / 'oracle.img'
                    clone_image(damaged, oracle)
                    run('e2fsck', '-fy', str(oracle), ok=(0, 1))
                    run('e2fsck', '-fn', str(oracle))
                    reference = manifest(oracle, work)
                    assert reference in (old, new), (operation, event, through)
                    run(str(binary), str(damaged), 'check')
                    run('e2fsck', '-fn', str(damaged))
                    assert manifest(damaged, work) == reference
                    cases += 1
            print(f'PASS: sparse {operation[0]} agrees with e2fsck at every failure point', flush=True)

        for offset in (0, 4095, 16384, 90000):
            after = bytearray(expected)
            after.extend(bytes(max(0, offset+4096-len(after))))
            after[offset:offset+4096] = payload.read_bytes()
            verify(base, ('write', 'sparse.dat', str(offset), str(payload)), bytes(after))
        verify(base, ('truncate', 'sparse.dat', '100000'), bytes(expected)+bytes(100000-len(expected)))
        verify(base, ('truncate', 'sparse.dat', '45001'), bytes(expected[:45001]))
        verify(base, ('truncate', 'sparse.dat', '17001'), bytes(expected[:17001]))
        verify(base, ('remove', 'sparse.dat'), None)
        # Foreign ext4 may retain nonzero bytes after EOF in an allocated page.
        stale = work / 'stale.img'
        clone_image(base, stale)
        run(str(binary), str(stale), 'remove', 'sparse.dat')
        run(str(binary), str(stale), 'create', 'sparse.dat')
        run(str(binary), str(stale), 'write', 'sparse.dat', '0', str(payload))
        run('debugfs', '-w', '-R', 'set_inode_field /sparse.dat size 17', str(stale))
        run('e2fsck', '-fn', str(stale))
        verify(stale, ('truncate', 'sparse.dat', '8192'), bytes([0x93])*17+bytes(8192-17))
        verify(stale, ('write', 'sparse.dat', '10000', str(payload)), bytes([0x93])*17+bytes(10000-17)+payload.read_bytes())
        # A >4 GiB logical file still occupies only a handful of physical pages.
        huge = work / 'huge.img'
        clone_image(base, huge)
        length = 2**32 + 123
        run(str(binary), str(huge), 'truncate', 'sparse.dat', str(length))
        offset = 2**32 + 5
        run(str(binary), str(huge), 'write', 'sparse.dat', str(offset), str(payload))
        run(str(binary), str(huge), 'read-range', 'sparse.dat', str(2**32-32), '4200', str(extracted))
        assert extracted.read_bytes() == bytes(37)+payload.read_bytes()
        assert f'size={offset+4096}' in run(str(binary), str(huge), 'stat', 'sparse.dat').stdout
        logical = offset//4096
        physical = int(run('debugfs', '-R', f'bmap /sparse.dat {logical}', str(huge)).stdout.strip())
        assert physical > 0
        with huge.open('rb') as file:
            file.seek(physical*4096)
            assert file.read(4096) == bytes(5)+bytes([0x93])*(4096-5)
        run('e2fsck', '-fn', str(huge))
        run(str(binary), str(huge), 'truncate', 'sparse.dat', '7')
        run('e2fsck', '-fn', str(huge))
        run(str(binary), str(huge), 'remove', 'sparse.dat')
        run('e2fsck', '-fn', str(huge))
        cases += 1
        # Exercise the final representable logical page without a huge host image.
        edge = work / 'edge.img'; clone_image(base, edge)
        maximum = (2**32-1)*4096
        one = work / 'one.bin'; one.write_bytes(b'Z')
        run(str(binary), str(edge), 'truncate', 'sparse.dat', str(maximum))
        run(str(binary), str(edge), 'write', 'sparse.dat', str(maximum-1), str(one))
        run(str(binary), str(edge), 'read-range', 'sparse.dat', str(maximum-2), '4', str(extracted))
        assert extracted.read_bytes() == b'\0Z'
        run('e2fsck', '-fn', str(edge))
        for operation in (
            ('truncate', 'sparse.dat', str(maximum+1)),
            ('write', 'sparse.dat', str(maximum), str(one)),
            ('write', 'sparse.dat', str(2**64-1), str(one)),
        ):
            before = edge.read_bytes()
            run(str(binary), str(edge), *operation, ok=(1,))
            assert edge.read_bytes() == before
            cases += 1
        run('debugfs', '-w', '-R', f'set_inode_field /sparse.dat size {2**64-1}', str(edge))
        before = edge.read_bytes()
        run(str(binary), str(edge), 'stat', 'sparse.dat', ok=(1,))
        run(str(binary), str(edge), 'write', 'sparse.dat', '0', str(one), ok=(1,))
        assert edge.read_bytes() == before
        cases += 2
        print(f'PASS: {cases} sparse extent, zero-exposure, large-file, and recovery cases', flush=True)


if __name__ == '__main__':
    main()
