"""Check user-buffer ranges and four-level page permissions in the host harness."""
import argparse
from pathlib import Path
import subprocess


def main() -> None:
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--quick',action='store_true',help='Accepted for the common hosted runner; these bounded checks always run in full')
    parser.parse_args()
    root=Path(__file__).resolve().parents[1]
    subprocess.run(['cargo','test','--locked','--offline','--manifest-path',str(root/'tools/storage-check/Cargo.toml'),'--target','x86_64-unknown-linux-gnu','user_buffer::tests'],cwd=root,check=True)


if __name__ == '__main__': main()
