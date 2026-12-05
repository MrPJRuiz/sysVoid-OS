"""Run the hosted storage suites against disposable images and e2fsprogs."""
import argparse
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
SUITES = ('mutations', 'groups', 'extents', 'orphans', 'sparse', 'maintenance', 'access', 'buffers', 'handles', 'file_calls', 'storage_ready', 'accounts', 'explorer', 'explorer_operations', 'recycle', 'large_copy', 'copy_control', 'cross_folder', 'tree_transfers')


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--quick', action='store_true', help='Run format, data, and guard checks without exhaustive interruption loops')
    parser.add_argument('--suite', choices=SUITES, action='append', help='Select a suite; repeat to select several. Default: all suites.')
    args = parser.parse_args()
    selected = list(dict.fromkeys(args.suite or SUITES))
    for name in selected:
        print(f'Running hosted storage suite: {name}', flush=True)
        command = [sys.executable, str(ROOT / f'scripts/check_{name}.py')]
        if args.quick:
            command.append('--quick')
        result = subprocess.run(command, cwd=ROOT)
        if result.returncode:
            raise SystemExit(result.returncode)
    print(f'PASS: {len(selected)} hosted storage suites', flush=True)


if __name__ == '__main__':
    main()
