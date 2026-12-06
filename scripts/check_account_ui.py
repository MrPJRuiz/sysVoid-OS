"""Drive actual QEMU keyboard events through graphical setup/login and reboot."""
import argparse
import json
from pathlib import Path
import shutil
import select
import subprocess
import tempfile
import time
from smoke_boot import make_nvme_fixture,outside_root_digest,EXT4_START,EXT4_SECTORS
from check_mutations import ROOT,run


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('code',type=Path);p.add_argument('vars',type=Path)
    p.add_argument('--qemu',default='qemu-system-x86_64')
    p.add_argument('--explorer',action='store_true')
    p.add_argument('--explorer-operations',action='store_true')
    p.add_argument('--recycle',action='store_true')
    p.add_argument('--stream-copy',action='store_true')
    p.add_argument('--copy-cancel',action='store_true')
    p.add_argument('--cross-folder',action='store_true')
    p.add_argument('--folder-transfers',action='store_true')
    p.add_argument('--large-folder',action='store_true')
    p.add_argument('--transfer-timeout',type=float,default=60)
    p.add_argument('--usb',action='store_true')
    p.add_argument('--usb-disconnect',action='store_true')
    p.add_argument('--account-settings',action='store_true')
    p.add_argument('--account-admin',action='store_true')
    p.add_argument('--account-picker',action='store_true')
    p.add_argument('--launcher',action='store_true')
    p.add_argument('--lock-session',action='store_true')
    p.add_argument('--desktop',action='store_true')
    p.add_argument('--desktop-abort',action='store_true')
    p.add_argument('--desktop-recovery',action='store_true')
    args=p.parse_args()
    if args.desktop_recovery:
        if any((args.desktop_abort,args.lock_session,args.launcher,args.account_picker,args.account_admin,args.account_settings,args.explorer,args.explorer_operations,args.recycle,args.stream_copy,args.copy_cancel,args.cross_folder,args.folder_transfers,args.large_folder,args.usb_disconnect)):
            p.error('--desktop-recovery uses its own authenticated workflow')
        args.usb=True
    if args.large_folder:args.folder_transfers=True
    if args.folder_transfers:args.cross_folder=True
    if args.cross_folder:args.copy_cancel=True
    if args.copy_cancel:args.stream_copy=True
    if args.stream_copy:args.recycle=True
    if args.recycle:args.explorer_operations=True
    if args.explorer_operations:args.explorer=True
    if args.lock_session and (args.launcher or args.account_picker or args.account_admin or args.account_settings or args.explorer or args.desktop_abort or args.usb_disconnect):p.error('--lock-session uses its own authenticated workflow')
    if args.launcher and (args.account_picker or args.account_admin or args.account_settings or args.explorer or args.desktop_abort or args.usb_disconnect):p.error('--launcher uses its own session workflow')
    if args.account_picker and (args.account_admin or args.account_settings or args.explorer or args.desktop_abort or args.usb_disconnect):p.error('--account-picker uses its own enabled-account fixture')
    if args.account_admin and (args.account_settings or args.explorer or args.desktop_abort or args.usb_disconnect):p.error('--account-admin uses its own account lifecycle fixture')
    if args.usb_disconnect or args.explorer or args.account_settings or args.account_admin or args.account_picker or args.launcher or args.lock_session:args.usb=True
    if args.desktop_abort or args.usb:args.desktop=True
    feature='usb-input-self-test'if args.usb else ('desktop-session-self-test'if args.desktop else 'account-ui-self-test')
    application='session-check'if args.desktop else 'boot-check'
    run('cargo','build','--release','--locked','--offline','--features',feature,'--target-dir','target/'+feature)
    run('cargo','build','--release','--locked','--offline','--manifest-path',f'apps/{application}/Cargo.toml','--target','x86_64-unknown-none','--target-dir','target')
    run('cargo','build','--release','--locked','--offline','--manifest-path','tools/storage-check/Cargo.toml','--target','x86_64-unknown-linux-gnu','--target-dir','target/accounts-host')
    account_binary=ROOT/'target/accounts-host/x86_64-unknown-linux-gnu/release/sysvoid-storage-check'
    captures=ROOT/'target/account-ui-captures';captures.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='sysvoid-account-ui-')as directory:
        work=Path(directory);boot=work/'esp/EFI/BOOT';boot.mkdir(parents=True)
        shutil.copyfile(ROOT/f'target/{feature}/x86_64-unknown-uefi/release/sysvoid.efi',boot/'BOOTX64.EFI')
        program=boot.parent/'SYSVOID';program.mkdir();shutil.copyfile(ROOT/f'target/x86_64-unknown-none/release/{application}',program/'BOOTCHK.ELF')
        if args.desktop_abort or args.desktop_recovery:
            executable=program/'BOOTCHK.ELF';payload=executable.read_bytes();marker=b'SYSVOID DESKTOP ABORT V1'+bytes(1);assert payload.count(marker)==1;executable.write_bytes(payload.replace(marker,marker[:-1]+bytes([2 if args.desktop_recovery else 1])))
        disk=work/'nvme.img';make_nvme_fixture(disk,'file-syscalls','superblock');outside=outside_root_digest(disk)
        shutil.copyfile(args.code,work/'code.fd')
        password='correct horse sysvoid battery'
        for reboot in ((False,)if args.desktop_abort or args.usb_disconnect else (False,True)):
            shutil.copyfile(args.vars,work/'vars.fd');log=work/'serial.log';log.unlink(missing_ok=True)
            command=[args.qemu,'-machine','q35,accel=tcg','-cpu','max','-m','256M','-drive','if=pflash,format=raw,readonly=on,file=code.fd','-drive','if=pflash,format=raw,file=vars.fd','-drive','format=raw,file=fat:rw:esp','-drive','if=none,id=nvme-disk,format=raw,cache=writeback,discard=unmap,file=nvme.img','-device','nvme,drive=nvme-disk,serial=sysvoid-write-test','-vga','std','-display','none','-serial','file:serial.log','-monitor','none','-qmp','stdio','-nic','none','-no-reboot']
            if args.usb:
                command[command.index('q35,accel=tcg')]='q35,accel=tcg,i8042=off'
                command+=['-device','qemu-xhci,id=xhci','-device','usb-kbd,id=usb-keyboard,bus=xhci.0,port=1','-device','usb-mouse,id=usb-mouse,bus=xhci.0,port=2']
            with subprocess.Popen(command,cwd=work,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,bufsize=0)as vm:
                try:
                    def response():
                        if not select.select([vm.stdout],[],[],10)[0]:raise RuntimeError('QMP response timeout')
                        line=vm.stdout.readline()
                        if not line:raise RuntimeError('QEMU exited: '+vm.stderr.read().decode())
                        return json.loads(line)
                    response()
                    serial=0
                    def qmp(execute,arguments=None):
                        nonlocal serial
                        serial+=1;request={'execute':execute,'id':serial}
                        if arguments is not None:request['arguments']=arguments
                        vm.stdin.write((json.dumps(request)+'\n').encode());vm.stdin.flush()
                        while True:
                            result=response()
                            if result.get('id')==serial:
                                if 'error'in result:raise RuntimeError(result)
                                return result
                    qmp('qmp_capabilities')
                    def wait(marker,count=1,timeout=60):
                        deadline=time.monotonic()+timeout
                        while time.monotonic()<deadline:
                            data=log.read_bytes()if log.exists()else b''
                            if data.count(marker)>=count:return
                            if b'CPU exception vector='in data or b'file syscall test failed:'in data:raise RuntimeError(data.decode())
                            time.sleep(.05)
                        qmp('screendump',{'filename':str(captures/'timeout.ppm')})
                        raise RuntimeError('Timed out waiting for '+repr(marker)+'\n'+data.decode())
                    def key(name):
                        qmp('send-key',{'keys':[{'type':'qcode','data':part} for part in name.split('+')],'hold-time':15});time.sleep(.09)
                    def text(value):
                        for char in value:key('shift+'+char.lower() if char.isupper() else ('spc' if char==' ' else ('dot' if char=='.' else char)))
                    position=[960,540]
                    def click(x,y):
                        qmp('input-send-event',{'events':[{'type':'rel','data':{'axis':'x','value':x-position[0]}},{'type':'rel','data':{'axis':'y','value':y-position[1]}}]})
                        position[:]=[x,y];time.sleep(.25)
                        qmp('input-send-event',{'events':[{'type':'btn','data':{'down':True,'button':'left'}}]});time.sleep(.12)
                        qmp('input-send-event',{'events':[{'type':'btn','data':{'down':False,'button':'left'}}]});time.sleep(.12)
                    def desktop_app(name):
                        click(120,1040);text(name);key('ret')
                    def sign_out():
                        click(120,1040);click(150,925)
                    def after(marker, action):
                        count=log.read_bytes().count(marker);action();wait(marker,count+1)
                    def choose_home(name,parent=None):
                        if parent is None:key('home');time.sleep(.35)
                        else:choose_home(parent);key('ret');time.sleep(.35)
                        qmp('stop')
                        try:
                            snapshot=work/'selection.img'
                            with disk.open('rb')as source,snapshot.open('wb')as output:
                                source.seek(EXT4_START*512);output.write(source.read(EXT4_SECTORS*512))
                            uid=1001 if reboot else 1000
                            names=[line.split(' ',2)[2]for line in run(str(account_binary),str(snapshot),'list',f'home/{uid}'+('/'+parent if parent else '')).stdout.splitlines()]
                            names=[item for item in names if item not in ('.','..','.recycle')]
                            index=names.index(name)
                        finally:qmp('cont')
                        for _ in range(index//16):click(820,190)
                        if parent is None and len(names)<=6:
                            click(610+(index%3)*400,480+(index//3)*235)
                        else:click(550,375+(index%16)*30)
                    def focus(index):
                        if args.usb:click(1150,380+index*120)
                        else:key('tab')
                    def submit():
                        if args.usb:click(1300,810)
                        else:key('ret')

                    def capture(name):
                        time.sleep(.1);path=captures/(name+'.ppm');qmp('screendump',{'filename':str(path)})
                        raw=path.read_bytes();assert raw.startswith(b'P6\n1920 1080\n255\n'),raw[:50]
                    wait(b'account UI login ready'if reboot else b'account UI setup ready')
                    if args.usb:
                        wait(b'native USB HID input ready after firmware handoff');wait(b'USB boot mouse configured')
                    capture('login-reboot'if reboot else 'setup')
                    if not reboot:
                        text('pj');focus(1);text(password);focus(2);text('different password');submit();wait(b'account UI confirmation rejected');capture('mismatch')
                        text(password);focus(2);text(password);submit();wait(b'account UI account created');capture('created')
                        text('wrong password');submit();wait(b'account UI login refused');capture('rejected')
                    else:
                        assert b'account UI setup ready'not in log.read_bytes();text('pj'if args.account_admin else 'guest');focus(1)
                    if args.account_picker:
                        if reboot:
                            click(650,840);capture('account-picker-next-page')
                            click(200,320);wait(b'local sign-in account selected',1)
                            text('secret to discard');key('pgup');click(200,320);wait(b'local sign-in account selected',2)
                        else:
                            text('secret to discard');click(200,250);wait(b'local sign-in account selected')
                        capture('account-picker-selected')
                    text('another private passphrase'if reboot and not args.account_admin else password);submit();wait(b'account UI authenticated');wait(b'uid=0x00000000000003e9'if reboot and not args.account_admin else b'uid=0x00000000000003e8');capture('session-reboot'if reboot else 'session')
                    if args.usb_disconnect:
                        qmp('device_del',{'id':'usb-keyboard'});wait(b'account UI unavailable');wait(b'file-call NVMe controller quiesced')
                        assert b'desktop application completed'not in log.read_bytes()
                    elif args.desktop:
                        if args.usb:desktop_app('diagnostics')
                        else:key('ret')
                        if args.desktop_recovery:
                            marker=b'desktop application fault contained; session retained and task resources released'
                            wait(marker,1);capture('desktop-recovered')
                            assert b'desktop application completed' not in log.read_bytes()
                            click(1770,953);wait(b'desktop selection updated');capture('desktop-recovery-dismissed')
                            click(300,1040);wait(b'explorer directory loaded');capture('desktop-recovery-files');key('esc');wait(b'explorer closed')
                            desktop_app('diagnostics');wait(marker,2);capture('desktop-recovered-again')
                            assert b'task 0x0000000000000001 terminated after user fault vector=0x000000000000000e 0x0000000000000007' in log.read_bytes()
                            assert b'task 0x0000000000000003 terminated after user fault vector=0x000000000000000e 0x0000000000000007' in log.read_bytes()
                            assert b'task 0x0000000000000004 exited with status=0x0000000000000007' in log.read_bytes()
                            assert b'account UI unavailable' not in log.read_bytes()
                            click(1770,953);wait(b'desktop selection updated',2)
                        elif args.desktop_abort:
                            wait(b'account UI unavailable');wait(b'file-call NVMe controller quiesced')
                            assert b'desktop application completed'not in log.read_bytes()
                        else:
                            wait(b'desktop application completed',1);capture('desktop-complete')
                            if args.usb:desktop_app('diagnostics')
                            else:key('ret')
                            wait(b'desktop application completed',2);capture('desktop-repeated')
                            assert b'task 0x0000000000000003'in log.read_bytes()
                            assert b'task 0x0000000000000004'in log.read_bytes()
                    if args.lock_session:
                        unlock_password='another private passphrase'if reboot else password
                        click(500,1040);wait(b'account settings ready');click(250,320);text('secret to discard');key('f2')
                        wait(b'desktop locked; capability revoked',1);capture('session-locked')
                        locked_pixels=(captures/'session-locked.ppm').read_bytes()[len(b'P6\n1920 1080\n255\n'):]
                        for x,y in ((300,350),(300,650),(125,890)):
                            assert locked_pixels[(y*1920+x)*3:(y*1920+x)*3+3]==bytes([6,6,8])
                        key('f1');key('esc');key('f10');click(300,350);click(120,1040)
                        assert log.read_bytes().count(b'desktop application completed')==2
                        assert log.read_bytes().count(b'account settings ready')==1
                        text('wrong unlock password');click(700,620);wait(b'desktop unlock refused');capture('session-unlock-refused')
                        text(unlock_password);key('ret');wait(b'desktop unlocked with fresh session',1);capture('session-unlocked')
                        key('f1');click(150,850);wait(b'desktop locked; capability revoked',2)
                        text(unlock_password);key('tab');key('ret');wait(b'desktop unlocked with fresh session',2)
                        click(300,1040);wait(b'explorer directory loaded');key('f2');wait(b'desktop locked; capability revoked',3)
                        click(700,480);text(unlock_password);click(700,620);wait(b'desktop unlocked with fresh session',3)
                        desktop_app('diagnostics');wait(b'desktop application completed',3)
                        assert b'task 0x0000000000000005'in log.read_bytes()and b'task 0x0000000000000006'in log.read_bytes()
                        key('f2');wait(b'desktop locked; capability revoked',4);click(1100,620)
                        wait(b'account UI logged out from lock screen');capture('session-lock-signed-out')
                    if args.launcher:
                        def launcher(mouse=False):
                            count=log.read_bytes().count(b'application launcher open or updated')
                            if mouse:click(120,1040)
                            else:key('f1')
                            wait(b'application launcher open or updated',count+1)
                        launcher(True);text('missing application');capture('launcher-no-results');key('ret')
                        assert b'account UI logged out'not in log.read_bytes()
                        key('esc');wait(b'application launcher closed',1)
                        launcher();text('explorer');capture('launcher-search');key('ret');wait(b'explorer directory loaded');capture('launcher-files')
                        key('esc');wait(b'explorer closed')
                        launcher();text('settings');key('ret');wait(b'account settings ready');capture('launcher-settings')
                        key('esc');wait(b'account settings closed')
                        launcher();text('diagnostics');key('ret');wait(b'desktop application completed',3)
                        assert b'task 0x0000000000000005'in log.read_bytes() and b'task 0x0000000000000006'in log.read_bytes()
                        launcher(True);capture('launcher-open');click(1800,500);wait(b'application launcher closed',2)
                        assert b'account UI logged out'not in log.read_bytes()
                        launcher();click(150,925);wait(b'account UI logged out');capture('launcher-signed-out')
                    if args.account_admin:
                        click(500,1040);wait(b'account settings ready');click(1200,240);wait(b'account administration ready');capture('account-admin-list')
                        requests=0
                        def handled():
                            nonlocal requests
                            requests+=1;wait(b'account administration request handled',requests)
                        def confirm(button):
                            click(1200,button);capture('account-admin-confirm');click(250,630);handled()
                        def create_local():
                            click(1200,260);click(250,320);text('localtest');click(250,440);text('local account private passphrase');click(250,560);text('local account private passphrase');click(250,750);handled()
                        if not reboot:
                            for button in (460,560,660):confirm(button)
                            capture('account-admin-last-administrator')
                            click(1200,360);click(250,320);text(password);click(250,440);text(password);click(250,750)
                            wait(b'account administration signed out revoked session');capture('account-admin-self-reset')
                            text('pj');focus(1);text(password);submit();wait(b'account UI authenticated',2)
                        else:
                            create_local();capture('account-admin-created')
                            # A duplicate request must leave the list and identities intact.
                            create_local();capture('account-admin-duplicate');key('esc')
                            click(250,365);click(1200,360)
                            click(250,320);text('reset account private passphrase');click(250,440);text('reset account private passphrase');click(250,750);handled();capture('account-admin-reset')
                            confirm(460);capture('account-admin-disabled');confirm(460)
                            confirm(560);capture('account-admin-promoted');confirm(560)
                            click(1200,660);click(700,630);capture('account-admin-remove-cancelled')
                            confirm(660);capture('account-admin-removed')
                            create_local();capture('account-admin-recreated')
                            click(1200,880);wait(b'account administration closed');click(700,730);wait(b'account settings closed')
                            sign_out();wait(b'account UI logged out')
                            text('localtest');focus(1);text('local account private passphrase');submit();wait(b'account UI authenticated',2);wait(b'uid=0x00000000000003eb')
                            click(500,1040);wait(b'account settings ready',2);capture('account-admin-standard-settings')
                            click(1200,240);time.sleep(.2);assert log.read_bytes().count(b'account administration ready')==1
                            key('esc');wait(b'account settings closed',2)
                    if args.account_settings:
                        click(500,1040);wait(b'account settings ready',1);capture('account-settings')
                        click(250,320);text('secret to discard');click(1725,140)
                        wait(b'account settings closed');capture('account-settings-cancelled')
                        if reboot:
                            click(500,1040);wait(b'account settings ready',2)
                            def change_fields(current,new,confirm):
                                for y,value in ((320,current),(440,new),(560,confirm)):
                                    click(250,y);text(value)
                                click(250,730)
                            updated='updated private sysvoid passphrase'
                            change_fields('another private passphrase',updated,'different confirmation')
                            wait(b'account password confirmation or policy rejected');capture('account-password-mismatch')
                            change_fields('wrong current password',updated,updated)
                            wait(b'account password change refused');capture('account-password-rejected')
                            change_fields('another private passphrase',updated,updated)
                            wait(b'account password changed; sign in again');capture('account-password-changed')
                            text('guest');focus(1);text('another private passphrase');submit();wait(b'account UI login refused')
                            text(updated);submit();wait(b'account UI authenticated',2);capture('account-password-new-login')
                            assert b'account UI unavailable'not in log.read_bytes()
                    if args.explorer:
                        click(300,1040);wait(b'explorer directory loaded',1);capture('explorer-home')
                        if reboot:
                            after(b'explorer directory loaded',lambda:click(820,190));capture('explorer-next-page')
                            after(b'explorer directory loaded',lambda:click(700,190))
                            choose_home('Documents');after(b'explorer directory loaded',lambda:key('ret'));capture('explorer-folder')
                            choose_home('readme.txt','Documents');after(b'explorer text preview ready',lambda:key('ret'));capture('explorer-document')
                            choose_home('welcome.txt');after(b'explorer text preview ready',lambda:key('ret'));capture('explorer-text')
                            choose_home('Denied.txt');after(b'explorer access refused',lambda:key('ret'));capture('explorer-denied')
                            choose_home('binary.bin');after(b'explorer unsupported preview',lambda:key('ret'));capture('explorer-binary')
                        else:
                            after(b'explorer directory loaded',lambda:click(260,350));capture('explorer-empty')
                        if args.explorer_operations:
                            # Keep creation tests in Downloads on both boots.
                            after(b'explorer directory loaded',lambda:click(260,405))
                            completed=0
                            def done(timeout=60):
                                nonlocal completed
                                completed+=1;wait(b'explorer operation completed',completed,timeout)
                            click(660,245);text('work');click(200,720);done();capture('explorer-created-folder')
                            click(490,245);text('draft');key('ret');done()
                            choose_home('draft','Downloads');click(980,245);text('copy');key('ret');done();capture('explorer-copied')
                            choose_home('copy','Downloads');click(820,245);text('renamed');key('ret');done();capture('explorer-renamed')
                            choose_home('renamed','Downloads');click(1160,245);done();capture('explorer-recycled')
                            click(260,735);wait(b'explorer recycle bin loaded',1);capture('recycle-bin')
                            click(1160,245);capture('recycle-permanent-confirmation')
                            click(450,720);wait(b'explorer recycle bin loaded',2)
                            click(490,245);done();capture('recycle-restored')
                            choose_home('draft','Downloads');click(1160,245);done()
                            click(260,735);wait(b'explorer recycle bin loaded',3)
                            click(1160,245);click(200,720);done();capture('recycle-permanently-deleted')
                            if args.stream_copy and reboot:
                                # Real 65,537-byte copy through native NVMe and USB.
                                choose_home('large.bin');click(980,245);text('streamed');key('ret');done();capture('stream-copy-completed')
                            if args.copy_cancel and reboot:
                                for attempt in range(2):
                                    choose_home('progress.bin');click(980,245);text('cancelledkey'if attempt==0 else 'cancelledmouse')
                                    if attempt==1:
                                        qmp('input-send-event',{'events':[{'type':'rel','data':{'axis':'x','value':200-position[0]}},{'type':'rel','data':{'axis':'y','value':720-position[1]}}]})
                                        position[:]=[200,720];time.sleep(.1)
                                    key('ret');wait(b'explorer copy advanced',2+attempt)
                                    if attempt==0:
                                        capture('copy-progress');key('esc')
                                    else:
                                        qmp('input-send-event',{'events':[{'type':'btn','data':{'down':True,'button':'left'}}]});time.sleep(.12)
                                        qmp('input-send-event',{'events':[{'type':'btn','data':{'down':False,'button':'left'}}]})
                                    wait(b'explorer copy cancelled',1+attempt);capture('copy-cancelled-'+str(attempt))
                                    assert log.read_bytes().count(b'explorer operation completed')==completed
                            if args.cross_folder and reboot:
                                choose_home('welcome.txt');click(980,245)
                                click(1100,440);capture('copy-destination-picker')
                                click(200,720);done();capture('cross-folder-copy-completed')
                                choose_home('welcome.txt');click(1100,190)
                                click(1100,460);capture('move-destination-picker')
                                click(200,720);done();capture('cross-folder-move-completed')
                            if args.folder_transfers and reboot:
                                choose_home('Tree');click(980,245);click(1100,440)
                                capture('folder-copy-picker');started=time.monotonic();click(200,720);done(args.transfer_timeout);elapsed=time.monotonic()-started;capture('folder-copy-complete')
                                print(f'PASS: native folder copy wall_seconds={elapsed:.3f}, large={args.large_folder}',flush=True)
                                print('\n'.join(line for line in log.read_text().splitlines()if 'transfer metrics'in line or 'transfer checkpoint'in line),flush=True)
                                choose_home('Tree');click(1100,190);click(1100,460)
                                capture('folder-move-picker');click(200,720);done();capture('folder-move-complete')
                                choose_home('CancelTree');click(980,245);text('CancelledTree')
                                click(1100,405);click(1100,460)
                                advanced=log.read_bytes().count(b'explorer copy advanced')
                                key('ret');wait(b'explorer copy advanced',advanced+1);capture('folder-copy-progress');key('esc')
                                wait(b'explorer copy cancelled',3);capture('folder-copy-cancelled')
                                assert log.read_bytes().count(b'explorer operation completed')==completed
                            assert b'account UI unavailable'not in log.read_bytes()
                        click(1730,140);wait(b'explorer closed');capture('explorer-closed')
                    if not args.desktop_abort and not args.usb_disconnect:
                        if args.launcher or args.lock_session:pass
                        elif args.usb:sign_out()
                        else:key('esc')
                        wait(b'account UI logged out',2 if args.account_admin and reboot else 1);capture('logged-out')
                        key('f10');wait(b'graphical account workflow finished and NVMe quiesced')
                    qmp('quit');vm.wait(timeout=10)
                    if args.usb:
                        assert log.read_bytes().count(b'USB pointer activated UI target')>=5
                        wait(b'xHCI controller quiesced; DMA frames retained')
                    for secret in (password,'another private passphrase','updated private sysvoid passphrase','secret to discard','local account private passphrase','reset account private passphrase','wrong unlock password'):
                        assert secret.encode()not in log.read_bytes()
                finally:
                    if vm.poll()is None:vm.terminate();vm.wait(timeout=10)
            assert outside_root_digest(disk)==outside
            root=work/'root.img'
            with disk.open('rb')as source,root.open('wb')as target:
                source.seek(EXT4_START*512);target.write(source.read(EXT4_SECTORS*512))
            run('e2fsck','-fn',str(root))
            record=work/'users.db';run('debugfs','-R',f'dump /system/accounts/users.db {record}',str(root));data=record.read_bytes();assert len(data)==(1440 if args.account_picker and reboot else 416 if args.account_admin and reboot else 288 if reboot else 160) and data[:8]==b'SVACCT01'and password.encode()not in data
            if args.account_picker and reboot:
                run(str(account_binary),str(root),'accounts-test','picker-persisted')
                print('PASS: native paged account selection, cleared password and disabled-account exclusion',flush=True)
            if args.account_admin and reboot:
                run(str(account_binary),str(root),'accounts-test','admin-persisted')
                for uid in (1002,1003):
                    result=run(str(account_binary),str(root),'stat',f'home/{uid}').stdout
                    assert 'mode=700'in result and f'uid={uid}'in result,result
                for secret in (b'local account private passphrase',b'reset account private passphrase',b'wrong unlock password'):assert secret not in data
                print('PASS: native account administration, fresh-ID login and retained private home',flush=True)
            if args.account_settings and reboot:
                assert b'updated private sysvoid passphrase'not in data
                run(str(account_binary),str(root),'accounts-test','settings-persisted')
                print('PASS: password change persists, rejects old password and preserves administrator login',flush=True)
            if args.explorer_operations:
                home='home/1001/Downloads'if reboot else 'home/1000/Downloads'
                survivors=[]
                for name in ('work','renamed','draft','copy'):
                    result=run(str(account_binary),str(root),'stat',home+'/'+name,ok=(0,1))
                    if result.returncode==0:
                        assert ('uid=1001'if reboot else 'uid=1000')in result.stdout
                        if 'directory=false'in result.stdout:assert 'size=0 'in result.stdout
                        survivors.append(name)
                assert set(survivors)=={'work','renamed'},survivors
                for name in ('.sysvoid-copy.part',):
                    run(str(account_binary),str(root),'stat',home+'/'+name,ok=(1,))
                binhome='home/1001'if reboot else 'home/1000'
                run(str(account_binary),str(root),'stat',binhome+'/.recycle/00000001',ok=(1,))
            if args.stream_copy and reboot:
                listing=run(str(account_binary),str(root),'stat','home/1001/streamed').stdout
                assert 'size=65537 'in listing and 'uid=1001'in listing,listing
                payload=work/'streamed.bin'
                run('debugfs','-R',f'dump /home/1001/streamed {payload}',str(root))
                assert payload.read_bytes()==bytes((i*37+11)%256 for i in range(65537))
            if args.copy_cancel and reboot:
                for name in ('cancelledkey','cancelledmouse','.sysvoid-copy.part'):
                    run(str(account_binary),str(root),'stat','home/1001/'+name,ok=(1,))
                original=work/'progress-source.bin'
                run('debugfs','-R',f'dump /home/1001/progress.bin {original}',str(root))
                assert original.read_bytes()==bytes((i*37+11)%256 for i in range(4*1024*1024+123))
            if args.cross_folder and reboot:
                for folder in ('Documents','Downloads'):
                    transferred=work/'transferred.bin'
                    run('debugfs','-R',f'dump /home/1001/{folder}/welcome.txt {transferred}',str(root))
                    assert transferred.read_bytes()==b'Private welcome for user 1001.\n'
                run(str(account_binary),str(root),'stat','home/1001/welcome.txt',ok=(1,))
            if args.folder_transfers and reboot:
                for folder in ('Documents','Downloads'):
                    for suffix,size in [('note.txt',31),('Nested/data.bin',8209),('Nested/empty',0)]+([('Nested/progress.bin',4*1024*1024+123)]if args.large_folder else []):
                        transferred=work/'folder-member.bin'
                        run('debugfs','-R',f'dump /home/1001/{folder}/Tree/{suffix} {transferred}',str(root))
                        seed=11 if suffix.endswith('progress.bin')else 1001
                        assert transferred.read_bytes()==bytes((i*37+seed)%256 for i in range(size))
                    run(str(account_binary),str(root),'stat',f'home/1001/{folder}/Tree/EmptyDir')
                original=work/'cancel-tree-original.bin'
                run('debugfs','-R',f'dump /home/1001/CancelTree/Nested/progress.bin {original}',str(root))
                assert original.read_bytes()==bytes((i*37+11)%256 for i in range(4*1024*1024+123))
                for name in ('Tree','Downloads/CancelledTree','Downloads/.sysvoid-copy.part','Documents/.sysvoid-copy.part'):
                    run(str(account_binary),str(root),'stat','home/1001/'+name,ok=(1,))
            if not reboot and not args.desktop_abort and not args.usb_disconnect:
                run(str(account_binary),str(root),'accounts-test','create')
                if args.account_picker:run(str(account_binary),str(root),'accounts-test','picker-fixture')
                if args.explorer:run(str(account_binary),str(root),'explorer-fixture')
                if args.stream_copy:run(str(account_binary),str(root),'explorer-mutation-fixture')
                if args.copy_cancel:run(str(account_binary),str(root),'copy-ui-fixture')
                if args.folder_transfers:
                    run(str(account_binary),str(root),'tree-transfer-fixture');run(str(account_binary),str(root),'tree-ui-fixture')
                    if args.large_folder:run(str(account_binary),str(root),'tree-ui-large-fixture')
                with disk.open('r+b')as target:
                    target.seek(EXT4_START*512);target.write(root.read_bytes())
            if args.desktop:
                listing=run('debugfs','-R',f'ls -p /home/{1001 if reboot else 1000}',str(root)).stdout
                assert 'session-'not in listing
            print(f'PASS: native account/desktop workflow and e2fsck; reboot={reboot}, aborted={args.desktop_abort}',flush=True)
        print('PASS: native desktop recovery notice, repeated launches, Files and reboot' if args.desktop_recovery else 'PASS: USB disconnect clears session and quiesces controllers'if args.usb_disconnect else 'PASS: aborted desktop task cleanup and fail-closed UI'if args.desktop_abort else 'PASS: native offline graphical account workflow and reboot')


if __name__=='__main__':main()
