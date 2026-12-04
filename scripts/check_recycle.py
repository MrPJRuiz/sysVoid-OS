"""Exercise private recycle bins, restore, purge and interrupted durable moves."""
import argparse
from pathlib import Path
import re
import tempfile
from check_mutations import ROOT, run, clone_image


def snapshot(image, work):
    result = []
    for index, name in enumerate(('home/1000/welcome.txt', 'home/1000/.recycle/00000001/item', 'home/1000/.recycle/00000001/info', 'system/accounts/users.db')):
        out = work / f'file-{index}'
        out.unlink(missing_ok=True)
        run('debugfs', '-R', f'dump /{name} {out}', str(image))
        result.append(out.read_bytes() if out.exists() else None)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--quick', action='store_true')
    args = parser.parse_args()
    target = ROOT / 'target/explorer-host'
    run('cargo', 'build', '--release', '--locked', '--offline', '--manifest-path', 'tools/storage-check/Cargo.toml', '--target', 'x86_64-unknown-linux-gnu', '--target-dir', str(target))
    binary = str(target / 'x86_64-unknown-linux-gnu/release/sysvoid-storage-check')
    with tempfile.TemporaryDirectory(prefix='sysvoid-recycle-') as directory:
        work = Path(directory)
        base = work / 'base.img'
        with base.open('wb') as output:
            output.truncate(32 * 1024 * 1024)
        run('mke2fs', '-q', '-t', 'ext4', '-b', '4096', '-I', '256', '-O', 'none,has_journal,filetype,extent,64bit,metadata_csum', '-E', 'lazy_itable_init=0,lazy_journal_init=0', str(base))
        for command in [('accounts-test', 'setup'), ('accounts-test', 'create'), ('explorer-fixture',)]:
            run(binary, str(base), *command)
        initial = snapshot(base, work)
        before = base.read_bytes()
        run(binary, str(base), 'accounts-test-ro', 'explorer-operations-ro')
        assert base.read_bytes() == before
        scenario = work / 'scenario.img'
        clone_image(base, scenario)
        run(binary, str(scenario), 'accounts-test', 'recycle')
        run('e2fsck', '-fn', str(scenario))
        deleted = work / 'deleted.img'
        clone_image(base, deleted)
        run(binary, str(deleted), 'accounts-test', 'recycle-fault')
        cases = 0
        for op, source in [('recycle-fault', base), ('restore-fault', deleted)]:
            for through in (False, True):
                flags = ('--write-through',) if through else ()
                measured = work / 'measured.img'
                clone_image(source, measured)
                result = run(binary, *flags, str(measured), 'accounts-test', op)
                events = int(re.search(r'events=(\d+)', result.stderr)[1])
                points = sorted({1, 2, 3, events // 4, events // 2, 3 * events // 4, events - 1, events}) if args.quick else range(1, events + 1)
                for point in points:
                    damaged = work / 'damaged.img'
                    clone_image(source, damaged)
                    run(binary, *flags, '--fail-at', str(point), str(damaged), 'accounts-test', op, ok=(75,))
                    oracle = work / 'oracle.img'
                    clone_image(damaged, oracle)
                    run('e2fsck', '-fy', str(oracle), ok=(0, 1))
                    expected = snapshot(oracle, work)
                    run(binary, str(damaged), 'prepare-accounts')
                    actual = snapshot(damaged, work)
                    assert actual == expected
                    original, recycled, _, database = actual
                    assert (original is None) != (recycled is None)
                    assert (original if original is not None else recycled) == initial[0]
                    assert database == initial[3]
                    run('e2fsck', '-fn', str(damaged))
                    # Incomplete containers remain browseable after recovery.
                    run(binary, str(damaged), 'accounts-test', 'recycle-check')
                    cases += 1
                print(f'PASS: {op}, write-through={through}, {len(points)} interruptions', flush=True)
        print(f'PASS: recycle/restore/purge scenarios and {cases} interrupted moves', flush=True)


if __name__ == '__main__':
    main()
