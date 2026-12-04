"""Qualify explorer dialog mutations and staged-copy interruption recovery."""
import argparse
from pathlib import Path
import re
import tempfile

from check_mutations import ROOT, clone_image, run


def dump(image, name, output):
    output.unlink(missing_ok=True)
    run('debugfs', '-R', f'dump /home/1000/{name} {output}', str(image))
    return output.read_bytes() if output.exists() else None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--quick', action='store_true', help='Sample interruption points instead of every write/flush event')
    args = parser.parse_args()
    target = ROOT / 'target/explorer-host'
    run('cargo', 'build', '--release', '--locked', '--offline', '--manifest-path', 'tools/storage-check/Cargo.toml', '--target', 'x86_64-unknown-linux-gnu', '--target-dir', str(target))
    binary = str(target / 'x86_64-unknown-linux-gnu/release/sysvoid-storage-check')
    with tempfile.TemporaryDirectory(prefix='sysvoid-explorer-ops-') as directory:
        work = Path(directory)
        base = work / 'base.img'
        with base.open('wb') as output:
            output.truncate(32 * 1024 * 1024)
        run('mke2fs', '-q', '-t', 'ext4', '-b', '4096', '-I', '256', '-O', 'none,has_journal,filetype,extent,64bit,metadata_csum', '-E', 'lazy_itable_init=0,lazy_journal_init=0', str(base))
        for command in [('accounts-test', 'setup'), ('accounts-test', 'create'), ('explorer-fixture',), ('explorer-mutation-fixture',)]:
            run(binary, str(base), *command)
        original = dump(base, 'max.bin', work / 'original.bin')
        assert len(original) == 65536
        before = base.read_bytes()
        run(binary, str(base), 'accounts-test-ro', 'explorer-operations-ro')
        assert base.read_bytes() == before
        scenario = work / 'scenario.img'
        clone_image(base, scenario)
        run(binary, str(scenario), 'accounts-test', 'explorer-operations')
        run('e2fsck', '-fn', str(scenario))
        cases = 0
        for through in (False, True):
            flags = ('--write-through',) if through else ()
            measured = work / 'measured.img'
            clone_image(base, measured)
            result = run(binary, *flags, str(measured), 'accounts-test', 'explorer-copy-fault')
            events = int(re.search(r'events=(\d+)', result.stderr)[1])
            assert dump(measured, 'Interrupted.bin', work / 'complete.bin') == original
            assert dump(measured, '.sysvoid-copy.part', work / 'partial.bin') is None
            run('e2fsck', '-fn', str(measured))
            points = sorted({1, 2, 3, events // 8, events // 4, events // 2, 3 * events // 4, events - 2, events - 1, events}) if args.quick else range(1, events + 1)
            for point in points:
                damaged = work / 'damaged.img'
                clone_image(base, damaged)
                run(binary, *flags, '--fail-at', str(point), str(damaged), 'accounts-test', 'explorer-copy-fault', ok=(75,))
                # The independent journal oracle and native replay must agree.
                oracle = work / 'oracle.img'
                clone_image(damaged, oracle)
                run('e2fsck', '-fy', str(oracle), ok=(0, 1))
                expected = dump(oracle, 'Interrupted.bin', work / 'expected.bin')
                expected_partial = dump(oracle, '.sysvoid-copy.part', work / 'expected-partial.bin')
                run(binary, str(damaged), 'prepare-accounts')
                actual = dump(damaged, 'Interrupted.bin', work / 'actual.bin')
                partial = dump(damaged, '.sysvoid-copy.part', work / 'actual-partial.bin')
                assert actual == expected and partial == expected_partial
                assert actual is None or actual == original
                assert partial is None or partial == original[:len(partial)]
                assert dump(damaged, 'max.bin', work / 'source.bin') == original
                run('e2fsck', '-fn', str(damaged))
                run(binary, str(damaged), 'accounts-test', 'check')
                cases += 1
            print(f'PASS: staged copy recovery, write-through={through}, {len(points)} interruption points', flush=True)
        print(f'PASS: explorer mutations, read-only preservation, and {cases} interrupted copies', flush=True)


if __name__ == '__main__':
    main()
