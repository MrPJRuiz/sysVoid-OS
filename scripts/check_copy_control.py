"""Qualify progress/cancel controls, cleanup failures and controller errors."""
import argparse
from pathlib import Path
import re
import tempfile
from check_mutations import ROOT, run, clone_image


def extract(image, name, out):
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
    with tempfile.TemporaryDirectory(prefix='sysvoid-copy-control-') as directory:
        work = Path(directory)
        base = work / 'base.img'
        with base.open('wb') as output:
            output.truncate(32 * 1024 * 1024)
        run('mke2fs', '-q', '-t', 'ext4', '-b', '4096', '-I', '256', '-O', 'none,has_journal,filetype,extent,64bit,metadata_csum', '-E', 'lazy_itable_init=0,lazy_journal_init=0', str(base))
        for command in [('accounts-test', 'setup'), ('accounts-test', 'create'), ('explorer-fixture',), ('explorer-mutation-fixture',)]:
            run(binary, str(base), *command)
        original = extract(base, 'large.bin', work / 'source.bin')
        scenario = work / 'scenario.img'
        clone_image(base, scenario)
        run(binary, str(scenario), 'accounts-test', 'copy-control')
        run('e2fsck', '-fn', str(scenario))
        failed = work / 'input-failed.img'
        clone_image(base, failed)
        result = run(binary, str(failed), 'accounts-test', 'copy-control-fault', ok=(1,))
        assert 'copy control input failed' in result.stderr
        assert extract(failed, 'Cancelled.bin', work / 'final.bin') is None
        assert extract(failed, '.sysvoid-copy.part', work / 'partial.bin') == original[:4096]
        assert extract(failed, 'large.bin', work / 'source.bin') == original
        run('e2fsck', '-fn', str(failed))
        cases = 0
        for through in (False, True):
            flags = ('--write-through',) if through else ()
            measured = work / 'measured.img'
            clone_image(base, measured)
            result = run(binary, *flags, str(measured), 'accounts-test', 'copy-cancel-fault')
            events = int(re.search(r'events=(\d+)', result.stderr)[1])
            assert extract(measured, '.sysvoid-copy.part', work / 'partial.bin') is None
            points = sorted({1, events // 2, events - 2, events - 1, events}) if args.quick else range(1, events + 1)
            for point in points:
                damaged = work / 'damaged.img'
                clone_image(base, damaged)
                run(binary, *flags, '--fail-at', str(point), str(damaged), 'accounts-test', 'copy-cancel-fault', ok=(75,))
                oracle = work / 'oracle.img'
                clone_image(damaged, oracle)
                run('e2fsck', '-fy', str(oracle), ok=(0, 1))
                expected = extract(oracle, '.sysvoid-copy.part', work / 'oracle-partial.bin')
                run(binary, str(damaged), 'prepare-accounts')
                partial = extract(damaged, '.sysvoid-copy.part', work / 'partial.bin')
                assert partial == expected
                assert partial is None or partial == original[:len(partial)]
                assert extract(damaged, 'Cancelled.bin', work / 'final.bin') is None
                assert extract(damaged, 'large.bin', work / 'source.bin') == original
                run('e2fsck', '-fn', str(damaged))
                run(binary, str(damaged), 'accounts-test', 'check')
                cases += 1
        print(f'PASS: progress/cancel endpoints, input failure and {cases} interrupted cancellation/cleanup cases', flush=True)


if __name__ == '__main__':
    main()
