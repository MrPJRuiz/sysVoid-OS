"""Qualify staged folder copies, cancellation cleanup and atomic folder moves."""
import argparse
from pathlib import Path
import re
import shutil
import tempfile
from check_mutations import ROOT, run, clone_image


def tree(image, name, work):
    output = work / 'dump'
    shutil.rmtree(output, ignore_errors=True)
    output.mkdir()
    run('debugfs', '-R', f'rdump /home/1000/{name} {output}', str(image))
    root = output / name.rsplit('/', 1)[-1]
    if not root.is_dir():
        return None
    result = {'': ('directory', root.stat().st_mode & 0o777)}
    for path in sorted(root.rglob('*')):
        result[path.relative_to(root).as_posix()] = ('directory' if path.is_dir() else path.read_bytes(), path.stat().st_mode & 0o777)
    return result


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--quick', action='store_true')
    args = p.parse_args()
    target = ROOT / 'target/explorer-host'
    run('cargo', 'build', '--release', '--locked', '--offline', '--manifest-path', 'tools/storage-check/Cargo.toml', '--target', 'x86_64-unknown-linux-gnu', '--target-dir', str(target))
    binary = str(target / 'x86_64-unknown-linux-gnu/release/sysvoid-storage-check')
    with tempfile.TemporaryDirectory(prefix='sysvoid-tree-transfer-') as directory:
        work = Path(directory)
        base = work / 'base.img'
        with base.open('wb') as output:
            output.truncate(32 * 1024 * 1024)
        run('mke2fs', '-q', '-t', 'ext4', '-b', '4096', '-I', '256', '-O', 'none,has_journal,filetype,extent,64bit,metadata_csum', '-E', 'lazy_itable_init=0,lazy_journal_init=0', str(base))
        for command in [('accounts-test', 'setup'), ('accounts-test', 'create'), ('explorer-fixture',), ('tree-transfer-fixture',)]:
            run(binary, str(base), *command)
        original = tree(base, 'Tree', work)
        before = base.read_bytes()
        run(binary, str(base), 'accounts-test-ro', 'tree-transfer-ro')
        assert base.read_bytes() == before
        scenario = work / 'scenario.img'
        clone_image(base, scenario)
        run(binary, str(scenario), 'accounts-test', 'tree-transfer')
        run('e2fsck', '-fn', str(scenario))
        assert tree(scenario, 'Tree', work) is None
        assert tree(scenario, 'Documents/Tree', work) == original
        assert tree(scenario, 'Downloads/MovedTree', work) == original
        cases = 0
        for op in ('tree-copy-fault', 'tree-move-fault', 'tree-cancel-fault'):
            for through in (False, True):
                flags = ('--write-through',) if through else ()
                measured = work / 'measured.img'
                clone_image(base, measured)
                result = run(binary, *flags, str(measured), 'accounts-test', op)
                events = int(re.search(r'events=(\d+)', result.stderr)[1])
                run('e2fsck', '-fn', str(measured))
                points = sorted({1, events // 4, events // 2, 3 * events // 4, events - 1, events}) if args.quick else range(1, events + 1)
                for point in points:
                    damaged = work / 'damaged.img'
                    clone_image(base, damaged)
                    run(binary, *flags, '--fail-at', str(point), str(damaged), 'accounts-test', op, ok=(75,))
                    oracle = work / 'oracle.img'
                    clone_image(damaged, oracle)
                    run('e2fsck', '-fy', str(oracle), ok=(0, 1))
                    names = ('Tree', 'Documents/Tree', 'Documents/.sysvoid-copy.part')
                    expected = [tree(oracle, n, work) for n in names]
                    run(binary, str(damaged), 'prepare-accounts')
                    actual = [tree(damaged, n, work) for n in names]
                    assert actual == expected
                    source, destination, stage = actual
                    if op == 'tree-move-fault':
                        assert (source is None) != (destination is None)
                        assert (source if source is not None else destination) == original
                        assert stage is None
                    else:
                        assert source == original
                        assert destination is None or destination == original
                        if stage is not None:
                            for name, (data, mode) in stage.items():
                                assert name in original
                                old, old_mode = original[name]
                                assert mode == old_mode
                                assert data == old if data == 'directory' else isinstance(old, bytes) and old.startswith(data)
                    run('e2fsck', '-fn', str(damaged))
                    run(binary, str(damaged), 'accounts-test', 'check')
                    cases += 1
        large = work / 'large-tree.img'
        clone_image(base, large)
        run(binary, str(large), 'tree-big-fixture')
        expected_large = tree(large, 'Tree', work)
        run(binary, str(large), 'accounts-test', 'tree-copy-fault')
        assert tree(large, 'Tree', work) == expected_large
        assert tree(large, 'Documents/Tree', work) == expected_large
        run('e2fsck', '-fn', str(large))
        print('PASS: complete multi-file folder copy with a 4 MiB nested binary', flush=True)
        print(f'PASS: nested folder transfer, preflight guards, cancellation and {cases} interrupted copy/move/cleanup cases', flush=True)


if __name__ == '__main__':
    main()
