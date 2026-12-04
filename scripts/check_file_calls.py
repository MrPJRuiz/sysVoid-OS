"""Check the real file-call dispatcher using a permission-aware host memory model."""
import argparse
from pathlib import Path
import tempfile
from check_mutations import ROOT,run


def main()->None:
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--quick',action='store_true',help='Accepted for the shared runner; every dispatcher guard runs')
    parser.parse_args()
    target=ROOT/'target/file-calls-host'
    run('cargo','build','--locked','--offline','--manifest-path',str(ROOT/'tools/storage-check/Cargo.toml'),'--target','x86_64-unknown-linux-gnu','--target-dir',str(target))
    binary=target/'x86_64-unknown-linux-gnu/debug/sysvoid-storage-check'
    with tempfile.TemporaryDirectory(prefix='sysvoid-file-calls-')as directory:
        work=Path(directory);source=work/'source';(source/'public').mkdir(parents=True);(source/'public').chmod(0o777)
        for name,size,byte in [('live.dat',8193,0x51),('other.dat',4096,0x65),('guard.dat',4096,0x5a)]: (source/'public'/name).write_bytes(bytes([byte])*size)
        image=work/'disk.img'
        with image.open('wb')as file:file.truncate(32*1024*1024)
        run('mke2fs','-q','-t','ext4','-b','4096','-I','256','-O','none,has_journal,filetype,extent,64bit,metadata_csum','-E','lazy_itable_init=0,lazy_journal_init=0','-d',str(source),str(image))
        for name,uid in [('live.dat',1000),('other.dat',1001)]:run(str(binary),str(image),'as','0','0','-','000','rw','chown','public/'+name,str(uid),str(uid))
        result=run(str(binary),str(image),'calls-test');print(result.stdout,end='')
        run('e2fsck','-fn',str(image))
        for name,byte in [('other.dat',0x65),('guard.dat',0x5a)]:
            output=work/f'{name}.bin';run('debugfs','-R',f'dump /public/{name} {output}',str(image));assert output.read_bytes()==bytes([byte])*4096
        output=work/'deleted.bin';run('debugfs','-R',f'dump /public/live.dat {output}',str(image));assert not output.exists()
        print('PASS: dispatcher preserved other files and reclaimed the unlinked inode')


if __name__=='__main__':main()
