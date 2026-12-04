"""Exercise credential-bound storage operations and byte-preserving access denials."""
import argparse
from pathlib import Path
import re
import struct
import tempfile
from check_mutations import ROOT, run, clone_image, manifest
from journal_fixture import crc32c


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--quick', action='store_true')
    args = parser.parse_args()
    target = ROOT / 'target/access-host'
    run('cargo','build','--locked','--offline','--manifest-path',str(ROOT/'tools/storage-check/Cargo.toml'),'--target','x86_64-unknown-linux-gnu','--target-dir',str(target))
    binary = target/'x86_64-unknown-linux-gnu/debug/sysvoid-storage-check'
    cases = 0
    root = ('0','0','-','000','rw')
    alice = ('1000','1000','2000','027','rw')
    bob = ('1001','1001','-','022','rw')
    member = ('1002','1002','2000','022','rw')
    def call(image, who, *operation, ok=(0,), flags=()):
        return run(str(binary),*flags,str(image),'as',*who,*operation,ok=ok)
    with tempfile.TemporaryDirectory(prefix='sysvoid-access-') as directory:
        work = Path(directory)
        base = work/'base.img'
        with base.open('wb') as file: file.truncate(32*1024*1024)
        run('mke2fs','-q','-t','ext4','-b','4096','-I','256','-O','none,has_journal,filetype,extent,64bit,metadata_csum','-E','lazy_itable_init=0,lazy_journal_init=0',str(base))
        # A clean foreign journal can be inspected without normalizing it.
        before=base.read_bytes()
        result=run(str(binary),str(base),'check-ro')
        assert base.read_bytes()==before and 'events=0' in result.stderr
        cases+=1
        for reason in ('dirty','orphan'):
            pending=work/'pending.img'; raw=bytearray(before)
            if reason=='dirty':
                flags=struct.unpack_from('<I',raw,1024+0x60)[0]
                struct.pack_into('<I',raw,1024+0x60,flags|4)
            else:
                struct.pack_into('<I',raw,1024+0xe8,12)
            struct.pack_into('<I',raw,2044,crc32c(raw[1024:2044]))
            pending.write_bytes(raw)
            result=run(str(binary),str(pending),'check-ro',ok=(1,))
            assert pending.read_bytes()==raw and 'events=0' in result.stderr
            cases+=1
        payload = work/'payload.bin'; payload.write_bytes(b'private account data\n')
        output = work/'output.bin'
        for name, uid, gid, mode in (('alice',1000,1000,'700'),('bob',1001,1001,'700'),('shared',0,2000,'770'),('public',0,0,'777'),('sticky',0,0,'1777'),('search',0,0,'711'),('blocked',0,0,'700')):
            call(base,root,'mkdir',name,mode)
            call(base,root,'chown',name,str(uid),str(gid))
        for path, uid, gid, mode in (('alice/notes',1000,1000,'600'),('shared/group.dat',1000,2000,'660'),('public/alice.dat',1000,1000,'600'),('public/bob.dat',1001,1001,'600'),('sticky/alice.dat',1000,1000,'600'),('sticky/bob.dat',1001,1001,'600'),('search/known',0,0,'644'),('blocked/leak',0,0,'666')):
            call(base,root,'create',path,mode)
            call(base,root,'write',path,'0',str(payload))
            call(base,root,'chown',path,str(uid),str(gid))
        run('e2fsck','-fn',str(base))
        def verify(who, operation, allowed, check=None, image=base):
            nonlocal cases
            candidate = work/'case.img'; clone_image(image,candidate)
            before = candidate.read_bytes()
            result = call(candidate,who,*operation,ok=(0,) if allowed else (1,))
            if not allowed:
                assert candidate.read_bytes() == before, operation
                assert 'events=0' in result.stderr, (operation,result.stderr)
            elif check:
                check(candidate,result)
            run('e2fsck','-fn',str(candidate))
            cases += 1
        def readback(image,result): assert output.read_bytes() == payload.read_bytes()
        verify(alice,('read','alice/notes',str(output)),True,readback)
        verify(bob,('read','alice/notes',str(output)),False)
        verify(member,('read','shared/group.dat',str(output)),True,readback)
        verify(bob,('read','shared/group.dat',str(output)),False)
        # Search does not require permission to enumerate names; a readable child
        # still cannot bypass an unsearchable ancestor.
        verify(bob,('read','search/known',str(output)),True,readback)
        verify(bob,('list','search'),False)
        verify(bob,('read','blocked/leak',str(output)),False)
        verify(bob,('stat','blocked/leak'),False)
        for operation in (('write','alice/notes','0',str(payload)),('truncate','alice/notes','0'),('chmod','alice/notes','777'),('chown','alice/notes','1001','1001'),('remove','alice/notes'),('rename','alice/notes','public/stolen'),('link','alice/notes','public/alias'),('create','alice/new','666'),('mkdir','alice/new','777'),('trim',)):
            verify(bob,operation,False)
        # Namespace authority comes from the directory, not the target write bit.
        verify(bob,('remove','public/alice.dat'),True)
        verify(bob,('rename','public/alice.dat','public/moved'),True)
        verify(bob,('remove','sticky/alice.dat'),False)
        verify(bob,('rename','sticky/alice.dat','public/moved'),False)
        verify(alice,('rename','public/alice.dat','sticky/bob.dat'),False)
        verify(alice,('remove','sticky/alice.dat'),True)
        verify(root,('remove','sticky/alice.dat'),True)
        verify(alice,('link','public/alice.dat','public/alias'),True)
        verify(bob,('link','public/alice.dat','public/alias'),False)
        verify(alice,('chown','alice/notes','1001','1000'),False)
        verify(alice,('chown','alice/notes','1000','9999'),False)
        verify(alice,('chown','alice/notes','1000','2000'),True)
        verify(alice,('chmod','alice/notes','640'),True)
        verify(alice,('chmod','alice/notes','4755'),False)
        verify(alice,('create','alice/new','666'),True,lambda i,r: assert_mode(i,'alice/new','uid=1000 gid=1000 mode=640'))
        verify(alice,('mkdir','alice/new','777'),True,lambda i,r: assert_mode(i,'alice/new','uid=1000 gid=1000 mode=750'))
        for who in (root,alice):
            readonly=(*who[:4],'ro')
            for operation in (('write','alice/notes','0',str(payload)),('truncate','alice/notes','0'),('create','alice/new','600'),('remove','alice/notes'),('rename','alice/notes','alice/moved'),('link','alice/notes','alice/alias'),('chmod','alice/notes','777'),('chown','alice/notes','0','0'),('trim',)):
                verify(readonly,operation,False)
            verify(readonly,('read','alice/notes',str(output)),True,readback)
        for bad in ('/absolute','alice//notes','alice/../notes','alice/./notes','alice/notes/','a'*256,'/'.join(['a']*17)):
            verify(root,('create',bad,'600'),False)
        # Owner class takes precedence even if group/other grant wider access.
        precedence=work/'precedence.img'; clone_image(base,precedence)
        call(precedence,root,'chmod','alice/notes','066')
        verify(alice,('read','alice/notes',str(output)),False,image=precedence)
        # Unsupported set-ID semantics fail closed when imported from foreign ext4.
        special=work/'special.img'; clone_image(base,special)
        run('debugfs','-w','-R','set_inode_field /public/alice.dat mode 0104755',str(special))
        verify(root,('read','public/alice.dat',str(output)),False,image=special)
        for value in ('small', 'x'*300):
            attributes=work/'attributes.img'; clone_image(base,attributes)
            run('debugfs','-w','-R','feature ext_attr',str(attributes))
            run('debugfs','-w','-R',f'ea_set /public/alice.dat user.test {value}',str(attributes))
            assert 'user.test' in run('debugfs','-R','ea_list /public/alice.dat',str(attributes)).stdout
            verify(root,('read','public/alice.dat',str(output)),False,image=attributes)
            verify(alice,('chmod','public/alice.dat','644'),False,image=attributes)
            verify(alice,('link','public/alice.dat','public/alias'),False,image=attributes)
        directory_attributes=work/'directory-attributes.img'; clone_image(base,directory_attributes)
        run('debugfs','-w','-R','feature ext_attr',str(directory_attributes))
        run('debugfs','-w','-R','ea_set /public user.test small',str(directory_attributes))
        assert 'user.test' in run('debugfs','-R','ea_list /public',str(directory_attributes)).stdout
        verify(root,('create','public/new','600'),False,image=directory_attributes)
        directory_owner=work/'directory-owner.img'; clone_image(base,directory_owner)
        call(directory_owner,root,'chown','sticky','1002','1002')
        verify(member,('remove','sticky/bob.dat'),True,image=directory_owner)
        moving=work/'moving.img'; clone_image(base,moving)
        call(moving,root,'mkdir','public/move','500')
        call(moving,root,'chown','public/move','1000','1000')
        verify(alice,('rename','public/move','public/moved'),True,image=moving)
        verify(alice,('rename','public/move','alice/moved'),False,image=moving)
        verify(alice,('remove','public/move'),True,image=moving)
        # High ownership bits and the last supplementary group must survive.
        high=('70000','80000',','.join(map(str,range(2000,2016))),'077','rw')
        elevated=work/'elevated.img'; clone_image(base,elevated)
        call(elevated,root,'chmod','shared','777')
        verify(high,('create','shared/high','666'),True,lambda i,r: assert_mode(i,'shared/high','uid=70000 gid=80000 mode=600'),image=elevated)
        call(elevated,root,'chown','shared/group.dat','1000','2015')
        verify(high,('read','shared/group.dat',str(output)),True,readback,image=elevated)
        too_many=(*high[:2],','.join(map(str,range(17))),*high[3:])
        verify(too_many,('stat','shared'),False,image=elevated)
        for who, operation in ((alice,('create','alice/crash','600')),(alice,('write','alice/notes','5000',str(payload))),(alice,('rename','public/alice.dat','public/renamed')),(alice,('chmod','alice/notes','640'))):
            golden=work/'golden.img'; clone_image(base,golden)
            result=call(golden,who,*operation)
            old,new=manifest(base,work),manifest(golden,work)
            if not args.quick:
                for through in (False,True):
                    flags=('--write-through',) if through else ()
                    measured=work/'measured.img'; clone_image(base,measured)
                    result=call(measured,who,*operation,flags=flags)
                    events=int(re.search(r'events=(\d+)',result.stderr)[1])
                    for event in range(1,events+1):
                        damaged=work/'failed.img'; clone_image(base,damaged)
                        call(damaged,who,*operation,ok=(75,),flags=(*flags,'--fail-at',str(event)))
                        run(str(binary),str(damaged),'check')
                        run('e2fsck','-fn',str(damaged))
                        assert manifest(damaged,work) in (old,new)
                        cases+=1
            cases+=1
        print(f'PASS: {cases} credential, traversal, mount, ownership, sticky-directory, and recovery cases',flush=True)



def assert_mode(image,path,expected):
    # Read the independent inode oracle, not the access layer's own response.
    stat=run('debugfs','-R',f'stat /{path}',str(image)).stdout
    uid,gid,mode=re.search(r'uid=(\d+) gid=(\d+) mode=(\d+)',expected).groups()
    assert re.search(rf'User:\s+{uid}\s+Group:\s+{gid}\b',stat),stat
    assert f'Mode:  0{mode}' in stat,stat


if __name__ == '__main__': main()
