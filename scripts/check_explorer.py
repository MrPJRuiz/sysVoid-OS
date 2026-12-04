"""Qualify the exact native explorer against private ext4 home directories."""
import argparse
from pathlib import Path
import tempfile
from check_mutations import ROOT,run,clone_image


def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument("--quick",action="store_true");parser.parse_args()
    target=ROOT/'target/explorer-host'
    run('cargo','build','--release','--locked','--offline','--manifest-path','tools/storage-check/Cargo.toml','--target','x86_64-unknown-linux-gnu','--target-dir',str(target))
    binary=target/'x86_64-unknown-linux-gnu/release/sysvoid-storage-check'
    with tempfile.TemporaryDirectory(prefix='sysvoid-explorer-')as directory:
        work=Path(directory);image=work/'root.img'
        with image.open('wb')as output:output.truncate(32*1024*1024)
        run('mke2fs','-q','-t','ext4','-b','4096','-I','256','-O','none,has_journal,filetype,extent,64bit,metadata_csum','-E','lazy_itable_init=0,lazy_journal_init=0',str(image))
        run(str(binary),str(image),'accounts-test','setup');run(str(binary),str(image),'accounts-test','create');run(str(binary),str(image),'explorer-fixture')
        before=image.read_bytes()
        run(str(binary),str(image),'accounts-test','explorer');assert image.read_bytes()==before
        run(str(binary),str(image),'accounts-test-ro','explorer');assert image.read_bytes()==before
        run(str(binary),str(image),'accounts-test','explorer-stale');run('e2fsck','-fn',str(image))
        print('PASS: explorer isolation, text/binary/denied previews, pagination, stale names and byte-preserving read-only browsing')


if __name__=='__main__':main()
