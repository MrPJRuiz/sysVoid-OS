"""Verify persistent weekly TRIM deadlines, ownership guards, and retry safety."""
import argparse
from pathlib import Path
import re
import tempfile
from check_mutations import ROOT, run, clone_image


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--quick', action='store_true')
    args = parser.parse_args()
    target = ROOT / 'target/maintenance-host'
    run('cargo', 'build', '--locked', '--offline', '--manifest-path', str(ROOT / 'tools/storage-check/Cargo.toml'), '--target', 'x86_64-unknown-linux-gnu', '--target-dir', str(target))
    binary = target / 'x86_64-unknown-linux-gnu/debug/sysvoid-storage-check'
    cases = 0
    now = 1_796_342_400
    week = 604800
    with tempfile.TemporaryDirectory(prefix='sysvoid-maintenance-') as directory:
        work = Path(directory)
        source = work / 'source'; source.mkdir()
        live = bytes((i*37)&255 for i in range(8193))
        (source / 'live.dat').write_bytes(live)
        base = work / 'base.img'
        with base.open('wb') as file: file.truncate(16*1024*1024)
        run('mke2fs', '-q', '-t', 'ext4', '-b', '4096', '-I', '256', '-O', 'none,has_journal,filetype,extent,64bit,metadata_csum', '-E', 'lazy_itable_init=0,lazy_journal_init=0', '-d', str(source), str(base))
        run(str(binary), str(base), 'check')
        before = base.read_bytes()
        assert 'Unsupported' in run(str(binary), '--no-discard', str(base), 'trim-due', str(now)).stdout
        assert base.read_bytes() == before
        cases += 1
        good = work / 'good.img'; clone_image(base, good)
        result = run(str(binary), str(good), 'trim-due', str(now))
        assert 'Completed { blocks:' in result.stdout
        run('e2fsck', '-fn', str(good))
        data = work / 'data.bin'
        run(str(binary), str(good), 'read', 'live.dat', str(data)); assert data.read_bytes() == live
        stamp = work / 'stamp.bin'
        run(str(binary), str(good), 'read', '.sysvoid/trim-state', str(stamp))
        assert int.from_bytes(stamp.read_bytes()[8:16], 'little') == now
        for timestamp in (now-1, now, now+week-1):
            before = good.read_bytes()
            result = run(str(binary), str(good), 'trim-due', str(timestamp))
            assert 'NotDue' in result.stdout and 'events=0' in result.stderr
            assert good.read_bytes() == before
            cases += 1
        renewal = work / 'renewal.img'; clone_image(good, renewal)
        assert 'Completed' in run(str(binary), str(renewal), 'trim-due', str(now+week)).stdout
        run('e2fsck', '-fn', str(renewal))
        cases += 1
        # Ownership, file type, mode, link count, and checksum guards.
        for operation in (
            ('attributes', '.sysvoid'),
            ('attributes', '.sysvoid/trim-state'),
            ('link', '.sysvoid/trim-state', 'alias'),
            ('write', '.sysvoid/trim-state', '0', str(source/'live.dat')),
        ):
            damaged = work / 'guard.img'; clone_image(good, damaged)
            if operation[0] == 'write':
                bad = work / 'bad.bin'; bad.write_bytes(bytes(24))
                operation = ('write', '.sysvoid/trim-state', '0', str(bad))
            run(str(binary), str(damaged), *operation)
            before = damaged.read_bytes()
            run(str(binary), str(damaged), 'trim-due', str(now+week), ok=(1,))
            assert damaged.read_bytes() == before
            cases += 1
        # Include every metadata/timestamp event after discard and samples during
        # the discard itself. This is logical event failure, not SSD torn sectors.
        if not args.quick:
            for original, timestamp in ((base, now), (good, now+week)):
                for through in (False, True):
                    flags = ['--write-through'] if through else []
                    measured = work / 'measured.img'; clone_image(original, measured)
                    result = run(str(binary), *flags, str(measured), 'trim-due', str(timestamp))
                    events = int(re.search(r'events=(\d+)', result.stderr)[1])
                    selected = set(range(1, min(events, 90)+1))
                    selected.update(range(max(1, events-300), events+1))
                    selected.update((events//4, events//2, 3*events//4))
                    for event in sorted(selected):
                        damaged = work / 'damaged.img'; clone_image(original, damaged)
                        run(str(binary), *flags, '--fail-at', str(event), str(damaged), 'trim-due', str(timestamp), ok=(75,))
                        run(str(binary), str(damaged), 'check')
                        run('e2fsck', '-fn', str(damaged))
                        run(str(binary), str(damaged), 'read', 'live.dat', str(data))
                        assert data.read_bytes() == live
                        # Retry must either complete or find an already durable success.
                        result = run(str(binary), str(damaged), 'trim-due', str(timestamp))
                        assert 'Completed' in result.stdout or 'NotDue' in result.stdout
                        run('e2fsck', '-fn', str(damaged))
                        run(str(binary), str(damaged), 'read', '.sysvoid/trim-state', str(stamp))
                        assert int.from_bytes(stamp.read_bytes()[8:16], 'little') == timestamp
                        cases += 1
                    print('PASS: scheduled TRIM restart preserves live data and publishes only durable success', flush=True)
        print(f'PASS: {cases} weekly TRIM deadline, guard, and retry cases', flush=True)


if __name__ == '__main__': main()
