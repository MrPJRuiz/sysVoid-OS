"""Exercise local accounts using the shared kernel code and real Argon2id."""
import argparse
from pathlib import Path
import re
import tempfile
from check_mutations import ROOT,run,clone_image


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--quick',action='store_true')
    args=parser.parse_args()
    target=ROOT/'target/accounts-host'
    run('cargo','build','--release','--locked','--offline','--manifest-path',str(ROOT/'tools/storage-check/Cargo.toml'),'--target','x86_64-unknown-linux-gnu','--target-dir',str(target))
    binary=target/'x86_64-unknown-linux-gnu/release/sysvoid-storage-check'
    cases=0
    with tempfile.TemporaryDirectory(prefix='sysvoid-accounts-')as directory:
        work=Path(directory);base=work/'base.img'
        with base.open('wb')as output:output.truncate(32*1024*1024)
        run('mke2fs','-q','-t','ext4','-b','4096','-I','256','-O','none,has_journal,filetype,extent,64bit,metadata_csum','-E','lazy_itable_init=0,lazy_journal_init=0',str(base))
        run(str(binary),str(base),'prepare-accounts')
        scenario=work/'scenario.img';clone_image(base,scenario)
        run(str(binary),str(scenario),'accounts-test','scenario');run('e2fsck','-fn',str(scenario));cases+=1
        setup=work/'setup.img';clone_image(base,setup)
        run(str(binary),str(setup),'accounts-test','setup');run(str(binary),str(setup),'accounts-test','check');run('e2fsck','-fn',str(setup));cases+=1
        locked=work/'locked.img';clone_image(setup,locked)
        run(str(binary),str(locked),'accounts-test','lock-check');run('e2fsck','-fn',str(locked));cases+=1
        before=setup.read_bytes();run(str(binary),str(setup),'accounts-test-ro','lock-read-only');assert setup.read_bytes()==before;cases+=1
        picker=work/'picker.img';clone_image(setup,picker)
        run(str(binary),str(picker),'accounts-test','picker-check');run('e2fsck','-fn',str(picker));cases+=1
        panel=work/'panel.img';clone_image(setup,panel)
        run(str(binary),str(panel),'accounts-test','admin-panel');run('e2fsck','-fn',str(panel))
        for uid in (1001,1002):
            result=run(str(binary),str(panel),'stat',f'home/{uid}').stdout
            assert 'mode=700'in result and f'uid={uid}'in result,result
        cases+=1
        before=setup.read_bytes();run(str(binary),str(setup),'accounts-test-ro','check');assert setup.read_bytes()==before;cases+=1
        # Malformed data never resets setup or creates an authenticated identity.
        raw=work/'database.bin';run('debugfs','-R',f'dump /system/accounts/users.db {raw}',str(setup))
        db=raw.read_bytes();assert b'correct horse'not in db;assert len(db)==160
        for offset,value in [(0,0),(8,0),(12,0),(24,1),(32,0),(44,255),(45,1),(136,1)]:
            invalid=work/'invalid.img';clone_image(setup,invalid)
            damaged=bytearray(db);damaged[offset]=value;raw.write_bytes(damaged)
            run(str(binary),str(invalid),'replace-account','users.db',str(raw))
            before=invalid.read_bytes();run(str(binary),str(invalid),'accounts-test','check',ok=(1,));assert invalid.read_bytes()==before;cases+=1
        administrative=work/'administrative.img';clone_image(setup,administrative)
        run(str(binary),str(administrative),'accounts-test','create')
        for through in (False,True):
            flags=('--write-through',)if through else ()
            for operation,source in [('setup',base),('create',setup),('password-change',setup),('admin-reset',administrative),('admin-disable',administrative),('admin-role',administrative),('admin-remove',administrative)]:
                measured=work/'measured.img';clone_image(source,measured)
                result=run(str(binary),*flags,str(measured),'accounts-test',operation)
                events=int(re.search(r'events=(\d+)',result.stderr)[1])
                if args.quick:points=sorted({1,events//2,events})
                else:points=range(1,events+1)
                for event in points:
                    candidate=work/'failed.img';clone_image(source,candidate)
                    run(str(binary),*flags,'--fail-at',str(event),str(candidate),'accounts-test',operation,ok=(75,))
                    oracle=work/'oracle.img';clone_image(candidate,oracle)
                    run('e2fsck','-fy',str(oracle),ok=(0,1))
                    reference=work/'reference.db'
                    if reference.exists():reference.unlink()
                    run('debugfs','-R',f'dump /system/accounts/users.db {reference}',str(oracle))
                    expected=reference.read_bytes()if reference.exists()else None
                    run(str(binary),str(candidate),'prepare-accounts')
                    actual=work/'actual.db'
                    if actual.exists():actual.unlink()
                    run('debugfs','-R',f'dump /system/accounts/users.db {actual}',str(candidate))
                    assert (actual.read_bytes()if actual.exists()else None)==expected
                    # Recovery must leave a canonical old or new DB, never partial.
                    run('e2fsck','-fn',str(candidate))
                    if operation=='create':run(str(binary),str(candidate),'accounts-test','check')
                    elif operation.startswith('admin-'):run(str(binary),str(candidate),'accounts-test','admin-state')
                    elif operation=='password-change':run(str(binary),str(candidate),'accounts-test','password-state')
                    else:
                        run(str(binary),str(candidate),'accounts-test','recover-setup')
                    cases+=1
                print(f'PASS: account {operation} recovery, write-through={through}',flush=True)
        print(f'PASS: {cases} account lifecycle, isolation, schema and recovery cases',flush=True)


if __name__=='__main__':main()
