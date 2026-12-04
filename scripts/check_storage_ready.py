"""Qualify persistent private storage before implementing local accounts."""
import argparse
from pathlib import Path
import re
import struct
import tempfile
from check_mutations import ROOT,run,clone_image

READY=b'SYSVOID ACCOUNT STORAGE V1\n'

def main()->None:
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--quick',action='store_true')
    args=parser.parse_args()
    target=ROOT/'target/storage-ready-host'
    run('cargo','build','--locked','--offline','--manifest-path',str(ROOT/'tools/storage-check/Cargo.toml'),'--target','x86_64-unknown-linux-gnu','--target-dir',str(target))
    binary=target/'x86_64-unknown-linux-gnu/debug/sysvoid-storage-check'
    cases=0
    with tempfile.TemporaryDirectory(prefix='sysvoid-storage-ready-')as directory:
        work=Path(directory);base=work/'base.img'
        with base.open('wb')as file:file.truncate(32*1024*1024)
        run('mke2fs','-q','-t','ext4','-b','4096','-I','256','-O','none,has_journal,filetype,extent,64bit,metadata_csum','-E','lazy_itable_init=0,lazy_journal_init=0',str(base))
        run(str(binary),str(base),'check')
        blank=base.read_bytes()
        run(str(binary),str(base),'prepare-accounts-ro',ok=(1,));assert base.read_bytes()==blank
        prepared=work/'prepared.img';clone_image(base,prepared)
        run(str(binary),str(prepared),'prepare-accounts');run('e2fsck','-fn',str(prepared))
        def dump(image,path):
            output=work/'dump.bin'
            if output.exists():output.unlink()
            run('debugfs','-R',f'dump /{path} {output}',str(image))
            return output.read_bytes()if output.exists()else None
        def verify(image):
            run(str(binary),str(image),'verify-accounts')
            for path,mode in [('system','0755'),('system/accounts','0700'),('home','0755'),('tmp','01777'),('.sysvoid','0700')]:
                stat=run('debugfs','-R',f'stat /{path}',str(image)).stdout
                assert f'Mode:  {mode}'in stat,stat
                assert re.search(r'User:\s+0\s+Group:\s+0\b',stat),stat
            assert dump(image,'system/accounts/storage-ready')==READY
            run('e2fsck','-fn',str(image))
        verify(prepared)
        before=prepared.read_bytes()
        assert 'events=0'in run(str(binary),str(prepared),'prepare-accounts').stderr
        run(str(binary),str(prepared),'verify-accounts-ro');assert prepared.read_bytes()==before
        # Application exhaustion leaves room for privileged account records and homes.
        for kind in ('blocks','inodes'):
            reserved=work/f'reserve-{kind}.img';clone_image(base,reserved)
            if kind=='inodes':
                run('mke2fs','-q','-F','-t','ext4','-b','4096','-I','256','-N','128','-O','none,has_journal,filetype,extent,64bit,metadata_csum','-E','lazy_itable_init=0,lazy_journal_init=0',str(reserved))
            run(str(binary),str(reserved),'reserve-test',kind)
            verify(reserved)
            assert dump(reserved,'system/accounts/users.db')==bytes([0x87])*65536
            stat=run('debugfs','-R','stat /home/1001',str(reserved)).stdout
            assert re.search(r'User:\s+1001\s+Group:\s+1001\b',stat),stat
            cases+=1
        # Non-root users cannot read, enumerate, create, or replace store records.
        denied=[('list','system/accounts'),('read','system/accounts/storage-ready',str(work/'denied.bin')),('create','system/accounts/new','600'),('remove','system/accounts/storage-ready')]
        for operation in denied:
            run(str(binary),str(prepared),'as','1000','1000','-','077','rw',*operation,ok=(1,));assert prepared.read_bytes()==before;cases+=1
        # Preserve suspicious preexisting ownership/modes/links/content/attributes.
        for operation in [('attributes','system/accounts'),('attributes','system/accounts/storage-ready'),('link','system/accounts/storage-ready','alias')]:
            invalid=work/'invalid.img';clone_image(prepared,invalid)
            run(str(binary),str(invalid),*operation);contents=invalid.read_bytes()
            run(str(binary),str(invalid),'prepare-accounts',ok=(1,));assert invalid.read_bytes()==contents;cases+=1
        invalid=work/'bad-directory-links.img';clone_image(prepared,invalid)
        run('debugfs','-w','-R','set_inode_field /system/accounts links_count 1',str(invalid))
        contents=invalid.read_bytes();run(str(binary),str(invalid),'prepare-accounts',ok=(1,));assert invalid.read_bytes()==contents;cases+=1
        bad=work/'bad.bin';bad.write_bytes(b'bad readiness data')
        invalid=work/'invalid.img';clone_image(prepared,invalid)
        run(str(binary),str(invalid),'write','system/accounts/storage-ready','0',str(bad))
        contents=invalid.read_bytes();run(str(binary),str(invalid),'prepare-accounts',ok=(1,));assert invalid.read_bytes()==contents;cases+=1
        invalid=work/'attributes.img';clone_image(prepared,invalid)
        run('debugfs','-w','-R','feature ext_attr',str(invalid));run('debugfs','-w','-R','ea_set /system/accounts user.test foreign',str(invalid))
        assert 'user.test'in run('debugfs','-R','ea_list /system/accounts',str(invalid)).stdout
        contents=invalid.read_bytes();run(str(binary),str(invalid),'prepare-accounts',ok=(1,));assert invalid.read_bytes()==contents;cases+=1
        old=work/'old.bin';old.write_bytes(b'old account-record fixture\n')
        new=work/'new.bin';new.write_bytes(bytes((i*29)&255 for i in range(9001)))
        stored=work/'stored.img';clone_image(prepared,stored)
        run(str(binary),str(stored),'replace-account','users.db',str(old));verify(stored)
        output=work/'record.bin'
        run(str(binary),str(stored),'read-account-ro','users.db',str(output));assert output.read_bytes()==old.read_bytes()
        for name in ('','../escape','nested/file','.','..','storage-ready','.account-update','x'*256):
            contents=stored.read_bytes();run(str(binary),str(stored),'replace-account',name,str(new),ok=(1,));assert stored.read_bytes()==contents;cases+=1
        huge=work/'huge.bin';huge.write_bytes(bytes(65537))
        contents=stored.read_bytes();run(str(binary),str(stored),'replace-account','users.db',str(huge),ok=(1,));assert stored.read_bytes()==contents
        run(str(binary),str(stored),'replace-account-ro','users.db',str(new),ok=(1,));assert stored.read_bytes()==contents
        # Suspicious destination/staging objects are preserved, never repaired.
        for path in ('system/accounts/users.db','system/accounts/.account-update'):
            invalid=work/'bad-record.img';clone_image(stored,invalid)
            if path.endswith('.account-update'):run(str(binary),str(invalid),'create',path)
            else:run(str(binary),str(invalid),'attributes',path)
            snapshot=invalid.read_bytes();run(str(binary),str(invalid),'replace-account','users.db',str(new),ok=(1,));assert invalid.read_bytes()==snapshot;cases+=1
        # A full volume must preserve the old active record and remain retryable.
        full=work/'full.img';clone_image(stored,full)
        run(str(binary),str(full),'create','filler.dat')
        with full.open('rb')as file:file.seek(1024+12);free=struct.unpack('<I',file.read(4))[0]
        run(str(binary),str(full),'write-many','filler.dat',str(free-4))
        maximum=work/'maximum.bin';maximum.write_bytes(bytes([0x87])*65536)
        run(str(binary),str(full),'replace-account','users.db',str(maximum),ok=(1,))
        run(str(binary),str(full),'read-account','users.db',str(output));assert output.read_bytes()==old.read_bytes();run('e2fsck','-fn',str(full))
        run(str(binary),str(full),'remove','filler.dat')
        run(str(binary),str(full),'replace-account','users.db',str(maximum));verify(full);assert dump(full,'system/accounts/users.db')==maximum.read_bytes();cases+=1
        # Inode exhaustion has the same old-or-new publication guarantee.
        inode_full=work/'inode-full.img'
        with inode_full.open('wb')as file:file.truncate(32*1024*1024)
        run('mke2fs','-q','-t','ext4','-b','4096','-I','256','-N','128','-O','none,has_journal,filetype,extent,64bit,metadata_csum','-E','lazy_itable_init=0,lazy_journal_init=0',str(inode_full))
        run(str(binary),str(inode_full),'prepare-accounts');run(str(binary),str(inode_full),'replace-account','users.db',str(old));run(str(binary),str(inode_full),'mkdir','many')
        with inode_full.open('rb')as file:file.seek(1024+16);free=struct.unpack('<I',file.read(4))[0]
        run(str(binary),str(inode_full),'create-many','many',str(free))
        snapshot=inode_full.read_bytes();run(str(binary),str(inode_full),'replace-account','users.db',str(new),ok=(1,));assert inode_full.read_bytes()==snapshot
        run(str(binary),str(inode_full),'read-account','users.db',str(output));assert output.read_bytes()==old.read_bytes()
        run(str(binary),str(inode_full),'remove','many/entry-0');run(str(binary),str(inode_full),'replace-account','users.db',str(new));verify(inode_full);cases+=1
        homes=work/'homes.img';clone_image(prepared,homes)
        for uid,gid in ((1000,1000),(1001,1001),(70000,80000)):
            run(str(binary),str(homes),'prepare-home',str(uid),str(gid))
            assert 'events=0'in run(str(binary),str(homes),'prepare-home',str(uid),str(gid)).stderr
            stat=run('debugfs','-R',f'stat /home/{uid}',str(homes)).stdout
            assert re.search(rf'User:\s+{uid}\s+Group:\s+{gid}\b',stat),stat
            assert 'Mode:  0700'in stat
            run(str(binary),str(homes),'as',str(uid),str(gid),'-','077','rw','create',f'home/{uid}/private','600')
            snapshot=homes.read_bytes();run(str(binary),str(homes),'as','1002','1002','-','077','rw','list',f'home/{uid}',ok=(1,));assert homes.read_bytes()==snapshot
            cases+=1
        for uid,gid in ((0,1000),(1000,0),(4294967295,1000)):
            snapshot=homes.read_bytes();run(str(binary),str(homes),'prepare-home',str(uid),str(gid),ok=(1,));assert homes.read_bytes()==snapshot;cases+=1
        snapshot=homes.read_bytes();run(str(binary),str(homes),'prepare-home','1000','2000',ok=(1,));assert homes.read_bytes()==snapshot
        run(str(binary),str(homes),'as','0','0','-','000','rw','mkdir','home/1234','700')
        run(str(binary),str(homes),'as','0','0','-','000','rw','create','home/1234/root-data','600')
        snapshot=homes.read_bytes();run(str(binary),str(homes),'prepare-home','1234','1234',ok=(1,));assert homes.read_bytes()==snapshot;cases+=2
        if not args.quick:
            for through in (False,True):
                flags=('--write-through',)if through else ()
                measured=work/'home-measured.img';clone_image(prepared,measured)
                result=run(str(binary),*flags,str(measured),'prepare-home','1000','1000');events=int(re.search(r'events=(\d+)',result.stderr)[1])
                for event in range(1,events+1):
                    damaged=work/'home-failed.img';clone_image(prepared,damaged)
                    run(str(binary),*flags,'--fail-at',str(event),str(damaged),'prepare-home','1000','1000',ok=(75,))
                    run(str(binary),str(damaged),'prepare-home','1000','1000');verify(damaged)
                    stat=run('debugfs','-R','stat /home/1000',str(damaged)).stdout;assert re.search(r'User:\s+1000\s+Group:\s+1000\b',stat)
                    cases+=1
            print('PASS: private homes retain ownership and restart safely at every interruption',flush=True)
        # First setup may leave a validated partial layout; retry must complete it.
        if not args.quick:
            for through in (False,True):
                flags=('--write-through',)if through else ()
                measured=work/'measured.img';clone_image(base,measured)
                result=run(str(binary),*flags,str(measured),'prepare-accounts')
                events=int(re.search(r'events=(\d+)',result.stderr)[1])
                for event in range(1,events+1):
                    damaged=work/'failed.img';clone_image(base,damaged)
                    run(str(binary),*flags,'--fail-at',str(event),str(damaged),'prepare-accounts',ok=(75,))
                    run(str(binary),str(damaged),'prepare-accounts');verify(damaged);cases+=1
            print('PASS: private storage setup restarts at every I/O/persistence/flush event',flush=True)
        for through in (False,True):
            flags=('--write-through',)if through else ()
            golden=work/'golden.img';clone_image(stored,golden)
            result=run(str(binary),*flags,str(golden),'replace-account','users.db',str(new));verify(golden)
            assert dump(golden,'system/accounts/users.db')==new.read_bytes()
            assert dump(golden,'system/accounts/.account-update')is None
            if not args.quick:
                events=int(re.search(r'events=(\d+)',result.stderr)[1])
                for event in range(1,events+1):
                    damaged=work/'failed.img';clone_image(stored,damaged)
                    run(str(binary),*flags,'--fail-at',str(event),str(damaged),'replace-account','users.db',str(new),ok=(75,))
                    oracle=work/'oracle.img';clone_image(damaged,oracle)
                    run('e2fsck','-fy',str(oracle),ok=(0,1));run('e2fsck','-fn',str(oracle))
                    expected=dump(oracle,'system/accounts/users.db');assert expected in (old.read_bytes(),new.read_bytes())
                    run(str(binary),str(damaged),'verify-accounts');run(str(binary),str(damaged),'read-account','users.db',str(output));assert output.read_bytes()==expected
                    run(str(binary),str(damaged),'replace-account','users.db',str(new));verify(damaged)
                    assert dump(damaged,'system/accounts/users.db')==new.read_bytes();assert dump(damaged,'system/accounts/.account-update')is None
                    cases+=1
            cases+=1
        # Boundary, empty record, reboot-style reopen, and allocated-data TRIM guard.
        maximum=work/'maximum.bin';maximum.write_bytes(bytes([0x87])*65536)
        run(str(binary),str(stored),'replace-account','users.db',str(maximum));run(str(binary),str(stored),'read-account-ro','users.db',str(output));assert output.read_bytes()==maximum.read_bytes()
        result=run(str(binary),str(stored),'maintain-accounts','1796342400');assert 'Completed'in result.stdout
        run(str(binary),str(stored),'read-account-ro','users.db',str(output));assert output.read_bytes()==maximum.read_bytes()
        assert 'NotDue'in run(str(binary),str(stored),'maintain-accounts','1796342401').stdout
        empty=work/'empty.bin';empty.write_bytes(b'')
        run(str(binary),str(stored),'replace-account','empty.db',str(empty));run(str(binary),str(stored),'read-account-ro','empty.db',str(output));assert output.read_bytes()==b''
        verify(stored);cases+=5
        print(f'PASS: {cases} account-storage provisioning, atomic-record, isolation, and maintenance cases',flush=True)


if __name__=='__main__':main()
