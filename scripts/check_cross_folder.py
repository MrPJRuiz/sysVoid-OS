"""Qualify the home-confined folder picker and atomic cross-folder operations."""
import argparse
from pathlib import Path
import re
import tempfile
from check_mutations import ROOT, run, clone_image


def contents(image, name, out):
    out.unlink(missing_ok=True)
    run('debugfs', '-R', f'dump /home/1000/{name} {out}', str(image))
    return out.read_bytes() if out.exists() else None


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--quick', action='store_true')
    args = p.parse_args()
    target = ROOT / 'target/explorer-host'
    run('cargo', 'build', '--release', '--locked', '--offline', '--manifest-path', 'tools/storage-check/Cargo.toml', '--target', 'x86_64-unknown-linux-gnu', '--target-dir', str(target))
    binary = str(target / 'x86_64-unknown-linux-gnu/release/sysvoid-storage-check')
    with tempfile.TemporaryDirectory(prefix='sysvoid-cross-folder-') as directory:
        work = Path(directory)
        base = work / 'base.img'
        with base.open('wb') as output:
            output.truncate(32 * 1024 * 1024)
        run('mke2fs', '-q', '-t', 'ext4', '-b', '4096', '-I', '256', '-O', 'none,has_journal,filetype,extent,64bit,metadata_csum', '-E', 'lazy_itable_init=0,lazy_journal_init=0', str(base))
        for command in [('accounts-test', 'setup'), ('accounts-test', 'create'), ('explorer-fixture',), ('explorer-mutation-fixture',), ('cross-folder-fixture',)]:
            run(binary, str(base), *command)
        before = base.read_bytes()
        run(binary, str(base), 'accounts-test-ro', 'cross-folder-ro')
        assert base.read_bytes() == before
        scenario = work / 'scenario.img'
        clone_image(base, scenario)
        run(binary, str(scenario), 'accounts-test', 'cross-folder')
        run('e2fsck', '-fn', str(scenario))
        cases = 0
        for op, name in [('cross-copy-fault', 'large.bin'), ('cross-move-fault', 'welcome.txt')]:
            original = contents(base, name, work / 'original.bin')
            for through in (False, True):
                flags = ('--write-through',) if through else ()
                measured = work / 'measured.img'
                clone_image(base, measured)
                result = run(binary, *flags, str(measured), 'accounts-test', op)
                events = int(re.search(r'events=(\d+)', result.stderr)[1])
                assert contents(measured, 'Documents/' + name, work / 'copy.bin') == original
                run('e2fsck', '-fn', str(measured))
                points = sorted({1, events // 4, events // 2, 3 * events // 4, events - 1, events}) if args.quick else range(1, events + 1)
                for point in points:
                    damaged = work / 'damaged.img'
                    clone_image(base, damaged)
                    run(binary, *flags, '--fail-at', str(point), str(damaged), 'accounts-test', op, ok=(75,))
                    oracle = work / 'oracle.img'
                    clone_image(damaged, oracle)
                    run('e2fsck', '-fy', str(oracle), ok=(0, 1))
                    names = (name, 'Documents/' + name, 'Documents/.sysvoid-copy.part')
                    expected = [contents(oracle, n, work / 'oracle.bin') for n in names]
                    run(binary, str(damaged), 'prepare-accounts')
                    actual = [contents(damaged, n, work / 'actual.bin') for n in names]
                    assert actual == expected
                    source, destination, stage = actual
                    if op == 'cross-move-fault':
                        assert (source is None) != (destination is None)
                        assert (source if source is not None else destination) == original
                        assert stage is None
                    else:
                        assert source == original
                        assert destination is None or destination == original
                        assert stage is None or stage == original[:len(stage)]
                    assert contents(damaged, '.sysvoid-copy.part', work / 'wrong-stage.bin') is None
                    run('e2fsck', '-fn', str(damaged))
                    run(binary, str(damaged), 'accounts-test', 'check')
                    cases += 1
        print(f'PASS: destination picker, cross-folder copy/move, read-only preservation and {cases} interrupted transfers', flush=True)


if __name__ == '__main__':
    main()
