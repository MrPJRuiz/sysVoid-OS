"""Qualify private standard-folder creation and read-only preservation."""
from pathlib import Path
import tempfile
from check_mutations import ROOT, run

def main():
    target = ROOT / 'target/theme-host'
    run('cargo', 'build', '--release', '--locked', '--offline', '--manifest-path', 'tools/storage-check/Cargo.toml', '--target', 'x86_64-unknown-linux-gnu', '--target-dir', str(target))
    binary = target / 'x86_64-unknown-linux-gnu/release/sysvoid-storage-check'
    with tempfile.TemporaryDirectory(prefix='sysvoid-theme-') as directory:
        image = Path(directory) / 'root.img'
        with image.open('wb') as f: f.truncate(32 * 1024 * 1024)
        run('mke2fs', '-q', '-t', 'ext4', '-b', '4096', '-I', '256', '-O', 'none,has_journal,filetype,extent,64bit,metadata_csum', '-E', 'lazy_itable_init=0,lazy_journal_init=0', str(image))
        for action in ('setup', 'create'): run(str(binary), str(image), 'accounts-test', action)
        before = image.read_bytes()
        run(str(binary), str(image), 'accounts-test-ro', 'explorer-folders-ro')
        assert image.read_bytes() == before
        run(str(binary), str(image), 'accounts-test', 'explorer-folders')
        run('e2fsck', '-fn', str(image))
        before = image.read_bytes()
        run(str(binary), str(image), 'accounts-test', 'explorer-folders')
        assert image.read_bytes() == before
    print('PASS: private standard folders, idempotence, account isolation and byte-preserving read-only behavior')

if __name__ == '__main__': main()
