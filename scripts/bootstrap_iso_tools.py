"""Build the pinned ISO packagers locally; existing system packages are untouched."""
import hashlib
import os
from pathlib import Path
import subprocess
import tarfile
from bootstrap_tests import DEST, download

SOURCES = (
    ('mtools-4.0.50', 'https://ftp.gnu.org/gnu/mtools/mtools-4.0.50.tar.gz', '7f078accae7551c6b3a316ccd8296357329f7bbbc09583dcd1a2bbaeb081a7a4'),
    ('xorriso-1.5.8', 'https://ftp.gnu.org/gnu/xorriso/xorriso-1.5.8.pl02.tar.gz', 'b1455ecafbf0692ddafe1d71002a96f2ce2d77f4deae602678261ce033f97bc8'),
)


def main():
    DEST.mkdir(exist_ok=True)
    archives = DEST / 'iso-src'
    archives.mkdir(exist_ok=True)
    prefix = DEST / 'iso'
    for name, url, expected in SOURCES:
        archive = archives / url.rsplit('/', 1)[1]
        download(url, archive)
        if hashlib.sha256(archive.read_bytes()).hexdigest() != expected:
            raise SystemExit('ISO tool source checksum mismatch: ' + archive.name)
        source = archives / name
        if not source.exists():
            with tarfile.open(archive) as package:
                package.extractall(archives, filter='data')
        with (DEST / (name + '-build.log')).open('w') as log:
            for command in (['./configure', '--prefix=' + str(prefix)], ['make', f'-j{min(4, os.cpu_count() or 1)}'], ['make', 'install']):
                subprocess.run(command, cwd=source, check=True, stdout=log, stderr=subprocess.STDOUT)
    subprocess.run([str(prefix / 'bin/mformat'), '-V'], check=True)
    subprocess.run([str(prefix / 'bin/xorriso'), '-version'], check=True)
    print(f'Add {prefix / "bin"} to PATH before packaging an ISO.')


if __name__ == '__main__':
    main()
