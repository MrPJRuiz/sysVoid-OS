"""Validate inode-backed task handles, open-unlinked lifetime, and crash recovery."""
import argparse
from pathlib import Path
import re
import tempfile
from check_mutations import ROOT, run, clone_image, manifest


def main() -> None:
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--quick',action='store_true')
    args=parser.parse_args()
    target=ROOT/'target/handles-host'
    run('cargo','build','--locked','--offline','--manifest-path',str(ROOT/'tools/storage-check/Cargo.toml'),'--target','x86_64-unknown-linux-gnu','--target-dir',str(target))
    binary=target/'x86_64-unknown-linux-gnu/debug/sysvoid-storage-check'
    cases=0
    with tempfile.TemporaryDirectory(prefix='sysvoid-handles-') as directory:
        work=Path(directory); source=work/'source'; (source/'public').mkdir(parents=True)
        (source/'public').chmod(0o777)
        original=bytes((i*41)&255 for i in range(8193))
        other=bytes([0x65])*4096
        guard=bytes([0x5a])*4096
        for path,contents in (('public/live.dat',original),('public/other.dat',other),('guard.dat',guard)):
            (source/path).write_bytes(contents)
        base=work/'base.img'
        with base.open('wb') as file:file.truncate(32*1024*1024)
        run('mke2fs','-q','-t','ext4','-b','4096','-I','256','-O','none,has_journal,filetype,extent,64bit,metadata_csum','-E','lazy_itable_init=0,lazy_journal_init=0','-d',str(source),str(base))
        for name in ('live.dat','other.dat'):
            run(str(binary),str(base),'as','0','0','-','000','rw','chown','public/'+name,'1000','1000')
        payload=work/'payload.bin'; payload.write_bytes(bytes([0x93])*77)
        a,b,c=work/'a.bin',work/'b.bin',work/'c.bin'
        who='who 1 1000 1000'
        def script(image, lines, *, flags=(), ok=(0,), readonly=False):
            command=work/'commands.txt'; command.write_text('\n'.join(lines)+'\n')
            return run(str(binary),*flags,str(image),'handles-ro' if readonly else 'handles',str(command),ok=ok)
        def scenario(lines, check, *, image=base, readonly=False):
            nonlocal cases
            candidate=work/'case.img'; clone_image(image,candidate)
            result=script(candidate,lines,readonly=readonly)
            run('e2fsck','-fn',str(candidate))
            run('debugfs','-R',f'dump /guard.dat {c}',str(candidate))
            assert c.read_bytes()==guard
            check(candidate,result)
            cases+=1
        def dumped(image,path):
            extracted=work/'dump.bin'
            if extracted.exists():extracted.unlink()
            run('debugfs','-R',f'dump /{path} {extracted}',str(image))
            return extracted.read_bytes() if extracted.exists() else None
        def equal(actual,expected): assert actual==expected,(actual[:64] if isinstance(actual,bytes) else actual,expected[:64] if isinstance(expected,bytes) else expected)
        scenario([who,'open f public/live.dat rw',f'read f 17 {a}','seek f current -7',f'read f 5 {b}','seek f start 9000',f'write f {payload}','truncate f 9005','close f'],
            lambda i,r:(equal(a.read_bytes(),original[:17]),equal(b.read_bytes(),original[10:15]),equal(dumped(i,'public/live.dat'),original+bytes(9000-len(original))+payload.read_bytes()[:5])))
        scenario([who,'open f public/live.dat r','rename public/live.dat public/moved','create public/live.dat','open fresh public/live.dat w',f'write fresh {payload}',f'read f 8193 {a}','close f','close fresh'],
            lambda i,r:(equal(a.read_bytes(),original),equal(dumped(i,'public/moved'),original),equal(dumped(i,'public/live.dat'),payload.read_bytes())))
        scenario([who,'open f public/live.dat rw','open g public/live.dat r','unlink public/live.dat','stat f 8193 0',f'read g 8193 {a}',f'write f {payload}','truncate f 17','stat g 17 0','sync f','seek g start 0',f'read g 100 {b}','truncate f 9000','seek g start 17',f'read g 10 {c}','close f','seek g start 0',f'read g 17 {b}','close g'],
            lambda i,r:(equal(a.read_bytes(),original),equal(b.read_bytes(),payload.read_bytes()[:17]),equal(dumped(i,'public/live.dat'),None)))
        scenario([who,'open victim public/other.dat r','open source public/live.dat r','rename public/live.dat public/other.dat',f'read victim 4096 {a}',f'read source 8193 {b}','close victim','close source'],
            lambda i,r:(equal(a.read_bytes(),other),equal(b.read_bytes(),original),equal(dumped(i,'public/other.dat'),original)))
        scenario([who,'open f public/live.dat rw','open g public/other.dat rw','unlink public/live.dat','unlink public/other.dat','close f','create public/live.dat','seek g start 0',f'write g {payload}','truncate g 17',f'read g 1 {a}','close g'],
            lambda i,r:(equal(a.read_bytes(),b''),equal(dumped(i,'public/live.dat'),b''),equal(dumped(i,'public/other.dat'),None)))
        denied=[who,'open f public/live.dat rw','who 2 1000 1000',f'deny read f 1 {a}',f'deny write f {payload}','deny close f','deny truncate f 0','deny seek f start 0','deny stat f 8193 1','deny sync f','who 1 1001 1001',f'deny read f 1 {a}',who,'chmod public/live.dat 000',f'read f 1 {a}',f'write f {payload}','deny open forbidden public/live.dat r','chmod public/live.dat 600','close f','deny stat f 8193 1','deny sync f','open g public/live.dat r',f'deny read f 1 {a}',f'deny write g {payload}','deny truncate g 0','deny seek g current -1','deny seek g start 18446744073709551615','raw forged 18446744073709551615',f'deny read forged 1 {a}','who 0 1000 1000','deny open zero public/live.dat r',who,'close-task',f'deny read g 1 {a}']
        scenario(denied,lambda i,r:None)
        capacity=[who,*[f'open f{n} public/live.dat r' for n in range(32)],'deny open overflow public/live.dat r','close f7','open replacement public/live.dat r',f'deny read f7 1 {a}','close-task','open final public/live.dat r','close final']
        scenario(capacity,lambda i,r:equal(r.stderr,'events=0\n'))
        scenario([who,'open f public/live.dat a','who 2 1000 1000','open g public/live.dat ra','seek g start 0',f'write g {payload}',who,'seek f start 0',f'write f {payload}','close-task','who 2 1000 1000','seek g end -154',f'read g 154 {a}','close-task'],
            lambda i,r:(equal(a.read_bytes(),payload.read_bytes()*2),equal(dumped(i,'public/live.dat'),original+payload.read_bytes()*2)))
        scenario([who,'open f public/live.dat r','who 2 1000 1000','open g public/live.dat r','unlink public/live.dat',who,'close-task','who 2 1000 1000',f'read g 8193 {a}','close-task'],lambda i,r:equal(a.read_bytes(),original))
        scenario([who,'open f public/live.dat rw','unlink public/live.dat','truncate f 4294967313','seek f start 4294967296',f'write f {payload}','seek f start 4294967290',f'read f 100 {a}','close f'],lambda i,r:equal(a.read_bytes(),bytes(6)+payload.read_bytes()))
        scenario([who,'open f public/live.dat rw','unlink public/live.dat','who 9 0 0','trim',who,f'read f 8193 {a}','close-task'],lambda i,r:equal(a.read_bytes(),original))
        scenario([who,'open f public/live.dat r','deny open g public/live.dat w',f'deny write f {payload}','deny truncate f 0','deny unlink public/live.dat','stat f 8193 1','sync f',f'read f 8193 {a}','close f'],lambda i,r:(equal(a.read_bytes(),original),equal(r.stderr,'events=0\n')),readonly=True)
        # An unclosed mount releases its handles and reclaims unlinked files.
        scenario([who,'open f public/live.dat r','unlink public/live.dat'],lambda i,r:equal(dumped(i,'public/live.dat'),None))
        # Crash-time recovery loses volatile leases and reclaims their orphan inodes.
        crashed=work/'crashed.img'; clone_image(base,crashed)
        script(crashed,[who,'open f public/live.dat rw','unlink public/live.dat','powercut'])
        before=crashed.read_bytes()
        run(str(binary),str(crashed),'check-ro',ok=(1,)); assert crashed.read_bytes()==before
        reference=work/'reference.img';clone_image(crashed,reference)
        run('e2fsck','-fy',str(reference),ok=(0,1))
        run(str(binary),str(crashed),'check');run('e2fsck','-fn',str(crashed))
        assert manifest(crashed,work)==manifest(reference,work)
        cases+=1
        # Force an external tree, then keep and shrink it after its name is gone.
        fragmented=work/'fragmented.img';clone_image(base,fragmented)
        run(str(binary),str(fragmented),'fragment','public/live.dat','public/other.dat','16')
        scenario([who,'open f public/live.dat rw','unlink public/live.dat','truncate f 45001','seek f start 44000',f'write f {payload}','truncate f 17','seek f start 0',f'read f 32 {a}','close f'],lambda i,r:equal(a.read_bytes(),original[:17]),image=fragmented)
        # Cleanup can retire a non-head orphan on a different inode-table page.
        distant=work/'distant.img';clone_image(base,distant)
        for n in range(32):run(str(binary),str(distant),'create',f'public/filler{n}')
        run(str(binary),str(distant),'create','public/distant.dat')
        run(str(binary),str(distant),'write','public/distant.dat','0',str(payload))
        scenario([who,'open f public/distant.dat r','open g public/live.dat r','unlink public/distant.dat','unlink public/live.dat','close f',f'read g 8193 {a}','close g'],lambda i,r:equal(a.read_bytes(),original),image=distant)
        # Keep a later orphan open while reclaiming sixteen physical groups
        # behind it, including truncation of the still-open, nameless file.
        grouped=work/'grouped.img'
        with grouped.open('wb') as file:file.truncate(64*1024*1024)
        run('mke2fs','-q','-t','ext4','-b','4096','-I','256','-g','512','-N','1024','-J','size=4','-O','none,has_journal,filetype,extent,64bit,metadata_csum,sparse_super','-E','lazy_itable_init=1,lazy_journal_init=0','-d',str(source),str(grouped))
        for name in ('large.dat','small.dat'):run(str(binary),str(grouped),'create','public/'+name)
        run(str(binary),str(grouped),'write','public/small.dat','0',str(payload))
        blocks=[]
        for group in range(32):
            free=run('debugfs','-R',f'ffb 1 {group*512}',str(grouped)).stdout
            candidate=int(free.rsplit(':',1)[1].strip().split()[0])
            if candidate//512==group:blocks.append(candidate)
            if len(blocks)==16:break
        assert len(blocks)==16
        mapping=work/'mapping.txt'
        mapping.write_text('\n'.join([*(f'setb {block}' for block in blocks),'extent_open /public/large.dat',*(f'set_bmap {index} {block}' for index,block in enumerate(blocks)),'extent_close',f'set_inode_field /public/large.dat size {16*4096}'])+'\n')
        run('debugfs','-w','-f',str(mapping),str(grouped));run('e2fsck','-fy',str(grouped),ok=(0,1));run('e2fsck','-fn',str(grouped))
        for truncate in (False,True):
            commands=[who,'open f public/large.dat rw','open g public/small.dat r','unlink public/large.dat','unlink public/small.dat']
            if truncate:commands+=['truncate f 17','stat f 17 0','seek f start 0',f'read f 32 {b}']
            commands+=['close f',f'read g 77 {a}','close g']
            scenario(commands,lambda i,r:equal(a.read_bytes(),payload.read_bytes()),image=grouped)

        if not args.quick:
            programs=[
                [who,'open f public/live.dat rw','unlink public/live.dat',f'write f {payload}','sync f','truncate f 17','close f'],
                [who,'open f public/live.dat r','open g public/other.dat r','unlink public/live.dat','unlink public/other.dat','close f','close g'],
                [who,'open f public/live.dat r','open g public/other.dat r','rename public/live.dat public/other.dat','close g','close f'],
            ]
            # Every durable namespace state must match independent e2fsck recovery.
            for program_index,program in enumerate(programs):
                golden=work/'golden.img';clone_image(base,golden);script(golden,program)
                allowed_program={manifest(base,work),manifest(golden,work)}
                if program_index==1:
                    state=work/'intermediate.img';clone_image(base,state)
                    run(str(binary),str(state),'remove','public/live.dat')
                    allowed_program.add(manifest(state,work))
                for through in (False,True):
                    flags=('--write-through',) if through else ()
                    measured=work/'measured.img';clone_image(base,measured)
                    result=script(measured,program,flags=flags)
                    events=int(re.search(r'events=(\d+)',result.stderr)[1])
                    for event in range(1,events+1):
                        damaged=work/'failed.img';clone_image(base,damaged)
                        script(damaged,program,flags=(*flags,'--fail-at',str(event)),ok=(75,))
                        reference=work/'reference.img';clone_image(damaged,reference)
                        run('e2fsck','-fy',str(reference),ok=(0,1));run('e2fsck','-fn',str(reference))
                        expected=manifest(reference,work)
                        assert expected in allowed_program,(program,event,through)
                        run(str(binary),str(damaged),'check');run('e2fsck','-fn',str(damaged))
                        assert manifest(damaged,work)==expected,(program,event,through)
                        cases+=1
                print('PASS: open-handle mutation and close agree with e2fsck at every failure point',flush=True)
        print(f'PASS: {cases} descriptor, lifetime, task-isolation, append, and recovery cases',flush=True)


if __name__=='__main__':main()
