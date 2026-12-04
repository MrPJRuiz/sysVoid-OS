"""Copy a real 100 MB binary through the authenticated native explorer service."""
import argparse
import hashlib
import re
from pathlib import Path
import tempfile
from check_mutations import ROOT, run, clone_image

SIZE = 100_000_123  # Includes a partial final filesystem page.


def digest(path):
    with path.open('rb') as source:
        return hashlib.file_digest(source, 'sha256').digest()


def extract(image, name, output):
    output.unlink(missing_ok=True)
    run('debugfs', '-R', f'dump /home/1000/{name} {output}', str(image))
    return output.exists()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--quick', action='store_true')
    args = parser.parse_args()
    target = ROOT / 'target/explorer-host'
    run('cargo', 'build', '--release', '--locked', '--offline', '--manifest-path', 'tools/storage-check/Cargo.toml', '--target', 'x86_64-unknown-linux-gnu', '--target-dir', str(target))
    binary = str(target / 'x86_64-unknown-linux-gnu/release/sysvoid-storage-check')
    with tempfile.TemporaryDirectory(prefix='sysvoid-large-copy-') as directory:
        work = Path(directory)
        seed = work / 'seed'
        seed.mkdir()
        original = seed / 'source.bin'
        with original.open('wb') as output:
            left = SIZE
            index = 0
            while left:
                size = min(left, 1024 * 1024)
                output.write(hashlib.shake_256(b'sysvoid-copy-' + index.to_bytes(8, 'little')).digest(size))
                left -= size
                index += 1
        expected = digest(original)
        for megabytes in (512, 128):
            image = work / 'base.img'
            with image.open('wb') as output:
                output.truncate(megabytes * 1024 * 1024)
            run('mke2fs', '-q', '-t', 'ext4', '-b', '4096', '-I', '256', '-O', 'none,has_journal,filetype,extent,64bit,metadata_csum', '-E', 'lazy_itable_init=0,lazy_journal_init=0', '-d', str(seed), str(image))
            run(binary, str(image), 'accounts-test', 'setup')
            run(binary, str(image), 'large-copy-fixture')
            run('e2fsck', '-fn', str(image))
            if megabytes == 512:
                pristine = work / 'pristine.img'
                clone_image(image, pristine)
                result = run(binary, str(image), 'accounts-test', 'large-copy')
                assert extract(image, 'HugeCopy.bin', work / 'copy.bin')
                assert (work / 'copy.bin').stat().st_size == SIZE
                assert digest(work / 'copy.bin') == expected
                assert not extract(image, '.sysvoid-copy.part', work / 'partial.bin')
                print(f'PASS: {SIZE:,}-byte authenticated copy matches independent SHA-256', flush=True)
                events = int(re.search(r'events=(\d+)', result.stderr)[1])
                for point in (events // 2, events - 1):
                    damaged = work / 'damaged.img'
                    clone_image(pristine, damaged)
                    run(binary, '--fail-at', str(point), str(damaged), 'accounts-test', 'large-copy', ok=(75,))
                    oracle = work / 'oracle.img'
                    clone_image(damaged, oracle)
                    run('e2fsck', '-fy', str(oracle), ok=(0, 1))
                    def state(candidate):
                        values=[]
                        for name in ('Huge.bin', 'HugeCopy.bin', '.sysvoid-copy.part'):
                            out = work / 'state.bin'
                            values.append((out.stat().st_size, digest(out)) if extract(candidate, name, out) else None)
                        return values
                    expected_state = state(oracle)
                    run(binary, str(damaged), 'prepare-accounts')
                    actual = state(damaged)
                    assert actual == expected_state
                    assert actual[0] == (SIZE, expected)
                    assert actual[1] is None or actual[1] == (SIZE, expected)
                    if extract(damaged, '.sysvoid-copy.part', work / 'partial.bin'):
                        with original.open('rb') as source, (work / 'partial.bin').open('rb') as copied:
                            while chunk := copied.read(1024 * 1024):
                                assert source.read(len(chunk)) == chunk
                    run('e2fsck', '-fn', str(damaged))
                print('PASS: mid-copy and final-publication power loss on the 100 MB file', flush=True)
            else:
                result = run(binary, str(image), 'accounts-test', 'large-copy', ok=(1,))
                assert any(reason in result.stderr for reason in ('no space left on device', 'filesystem system block reserve reached')), result.stderr
                run(binary, str(image), 'prepare-accounts')
                assert not extract(image, 'HugeCopy.bin', work / 'copy.bin')
                assert extract(image, '.sysvoid-copy.part', work / 'partial.bin')
                partial = work / 'partial.bin'
                assert partial.stat().st_size < SIZE
                with original.open('rb') as source, partial.open('rb') as copied:
                    while chunk := copied.read(1024 * 1024):
                        assert source.read(len(chunk)) == chunk
                print('PASS: out-of-space copy leaves a private partial file and never publishes the final name', flush=True)
            assert extract(image, 'Huge.bin', work / 'source-check.bin')
            assert digest(work / 'source-check.bin') == expected
            run('e2fsck', '-fn', str(image))
        print('PASS: large streaming copy and disk-full source preservation', flush=True)


if __name__ == '__main__':
    main()
