use crate::{
    Result, access,
    accounts::*,
    ext4::write::{Device, Filesystem},
    storage_setup,
};
struct Secure;
impl Entropy for Secure {
    fn fill(&mut self, out: &mut [u8]) -> Result<()> {
        use std::io::Read;
        std::fs::File::open("/dev/urandom")
            .and_then(|mut f| f.read_exact(out))
            .map_err(|_| &b"host entropy failed"[..])
    }
}
const PASSWORD: &[u8] = b"correct horse sysvoid battery";
const SECOND: &[u8] = b"another private passphrase";
pub fn run<D: Device>(fs: &mut Filesystem<'_, D>, args: &[String]) -> Result<()> {
    let now = 1796342400;
    let mut mount = access::Mount::new(fs, false);
    if !mount.is_read_only() {
        storage_setup::prepare(&mut mount, now)?;
    }
    let mut workspace = vec![argon2::Block::default(); WORK_BLOCKS];
    let mut entropy = Secure;
    let mut service = Service::open(&mut mount, &mut entropy)?;
    match args.first().map(String::as_str).unwrap_or("scenario") {
        "setup" => {
            assert!(service.needs_setup()?);
            service.setup(b"pj", PASSWORD, &mut entropy, &mut workspace, now)?;
        }
        operation @ ("admin-reset" | "admin-disable" | "admin-role" | "admin-remove") => {
            crate::admin::mutation(&mut service, &mut entropy, &mut workspace, now, operation)?;
        }
        "lock-read-only" => {
            let old = service.login(b"pj", PASSWORD, &mut workspace, 1)?;
            service.lock(&old)?;
            assert!(service.credentials(&old).is_err());
            let fresh = service.unlock(b"pj", 1000, PASSWORD, &mut workspace, 2)?;
            assert_eq!(service.profile(&fresh)?.uid, 1000);
            assert!(service.credentials(&old).is_err());
        }
        "lock-check" => {
            let old = service.login(b"pj", PASSWORD, &mut workspace, 1)?;
            let other = service.login(b"pj", PASSWORD, &mut workspace, 2)?;
            service.create(
                &other,
                b"guest",
                SECOND,
                false,
                &mut entropy,
                &mut workspace,
                now,
            )?;
            service.lock(&old)?;
            assert!(service.credentials(&old).is_err());
            assert!(service.with_access(&old, |_| Ok(())).is_err());
            assert!(service.with_tasks(&[(1, &old)], |_, _| Ok(())).is_err());
            assert!(service.credentials(&other).is_ok());
            assert!(
                matches!(service.unlock(b"pj",1000,b"wrong password",&mut workspace,3),Err(e)if e==INVALID_LOGIN)
            );
            assert!(
                matches!(service.unlock(b"pj",1001,PASSWORD,&mut workspace,4),Err(e)if e==INVALID_LOGIN)
            );
            assert!(
                matches!(service.unlock(b"guest",1000,SECOND,&mut workspace,5),Err(e)if e==INVALID_LOGIN)
            );
            let mut active = service.unlock(b"pj", 1000, PASSWORD, &mut workspace, 6)?;
            for time in 7..31 {
                service.lock(&active)?;
                assert!(service.credentials(&active).is_err());
                active = service.unlock(b"pj", 1000, PASSWORD, &mut workspace, time)?;
            }
            assert!(service.credentials(&old).is_err());
            service.logout(active)?;
            service.set_access(&other, b"guest", false, false, now)?;
            assert!(
                service
                    .unlock(b"guest", 1001, SECOND, &mut workspace, 31)
                    .is_err()
            );
            service.remove(&other, b"guest", now)?;
            assert_eq!(
                service.create(
                    &other,
                    b"guest",
                    SECOND,
                    false,
                    &mut entropy,
                    &mut workspace,
                    now
                )?,
                1002
            );
            assert!(
                service
                    .unlock(b"guest", 1001, SECOND, &mut workspace, 32)
                    .is_err()
            );
            let guest = service.unlock(b"guest", 1002, SECOND, &mut workspace, 33)?;
            service.logout(guest)?;
            service.reset_password(
                &other,
                b"guest",
                PASSWORD,
                &mut entropy,
                &mut workspace,
                now,
            )?;
            assert!(
                service
                    .unlock(b"guest", 1002, SECOND, &mut workspace, 34)
                    .is_err()
            );
            let guest = service.unlock(b"guest", 1002, PASSWORD, &mut workspace, 35)?;
            service.logout(guest)?;
            for time in 100..105 {
                assert!(
                    matches!(service.unlock(b"pj",1000,b"wrong",&mut workspace,time),Err(e)if e==INVALID_LOGIN)
                );
            }
            assert!(
                matches!(service.unlock(b"pj",1000,PASSWORD,&mut workspace,105),Err(e)if e==THROTTLED)
            );
            assert!(
                matches!(service.unlock(b"pj",1000,PASSWORD,&mut workspace,1),Err(e)if e==THROTTLED)
            );
            service.unlock(b"pj", 1000, PASSWORD, &mut workspace, 1000)?;
        }
        "picker-check" => {
            let admin = service.login(b"pj", PASSWORD, &mut workspace, 1)?;
            service.create(
                &admin,
                b"guest",
                SECOND,
                false,
                &mut entropy,
                &mut workspace,
                now,
            )?;
            let mut labels = [LoginName::EMPTY; MAX_USERS];
            assert_eq!(service.login_names(&mut labels)?, 2);
            assert_eq!(&labels[0].name[..labels[0].length], b"pj");
            assert_eq!(&labels[1].name[..labels[1].length], b"guest");
            assert!(service.login_names(&mut labels[..1]).is_err());
            let guest = service.login(b"guest", SECOND, &mut workspace, 2)?;
            let mut profiles = [Profile {
                uid: 0,
                gid: 0,
                administrator: false,
                enabled: false,
                name: [0; 32],
                name_len: 0,
            }; MAX_USERS];
            assert!(service.list(&guest, &mut profiles).is_err());
            service.set_access(&admin, b"guest", false, false, now)?;
            assert_eq!(service.login_names(&mut labels)?, 1);
            assert!(
                labels[1..]
                    .iter()
                    .all(|n| n.length == 0 && n.name.iter().all(|&b| b == 0))
            );
            service.set_access(&admin, b"guest", true, false, now)?;
            assert_eq!(service.login_names(&mut labels)?, 2);
            service.remove(&admin, b"guest", now)?;
            assert_eq!(service.login_names(&mut labels)?, 1);
        }
        "picker-fixture" => {
            let admin = service.login(b"pj", PASSWORD, &mut workspace, 1)?;
            for i in 2..10 {
                let name = format!("user{i}");
                service.create(
                    &admin,
                    name.as_bytes(),
                    SECOND,
                    false,
                    &mut entropy,
                    &mut workspace,
                    now,
                )?;
            }
            service.create(
                &admin,
                b"disabled",
                SECOND,
                false,
                &mut entropy,
                &mut workspace,
                now,
            )?;
            service.set_access(&admin, b"disabled", false, false, now)?;
        }
        "picker-persisted" => {
            let mut labels = [LoginName::EMPTY; MAX_USERS];
            assert_eq!(service.login_names(&mut labels)?, 10);
            assert!(!labels.iter().any(|n| &n.name[..n.length] == b"disabled"));
            let guest = service.login(b"guest", SECOND, &mut workspace, 1)?;
            assert_eq!(service.profile(&guest)?.uid, 1001);
            assert!(
                service
                    .login(b"disabled", SECOND, &mut workspace, 2)
                    .is_err()
            );
        }
        "admin-state" => {
            let admin = service.login(b"pj", PASSWORD, &mut workspace, 1)?;
            let mut list = [Profile {
                uid: 0,
                gid: 0,
                administrator: false,
                enabled: false,
                name: [0; 32],
                name_len: 0,
            }; MAX_USERS];
            let n = service.list(&admin, &mut list)?;
            assert!((1..=2).contains(&n));
            if n == 2 {
                assert_eq!(&list[1].name[..list[1].name_len], b"guest");
                assert_eq!(list[1].uid, 1001);
                if list[1].enabled {
                    if service.login(b"guest", SECOND, &mut workspace, 2).is_err() {
                        service.login(b"guest", PASSWORD, &mut workspace, 3)?;
                    }
                } else {
                    assert!(service.login(b"guest", SECOND, &mut workspace, 2).is_err());
                    assert!(
                        service
                            .login(b"guest", PASSWORD, &mut workspace, 3)
                            .is_err()
                    );
                }
            }
        }
        "admin-persisted" => {
            service.login(b"pj", PASSWORD, &mut workspace, 1)?;
            let guest = service.login(b"guest", SECOND, &mut workspace, 2)?;
            assert_eq!(service.profile(&guest)?.uid, 1001);
            let local = service.login(
                b"localtest",
                b"local account private passphrase",
                &mut workspace,
                3,
            )?;
            assert_eq!(service.profile(&local)?.uid, 1003);
            assert!(!service.profile(&local)?.administrator);
            assert!(
                service
                    .login(
                        b"localtest",
                        b"reset account private passphrase",
                        &mut workspace,
                        4
                    )
                    .is_err()
            );
        }
        "admin-panel" => {
            crate::admin::scenario(&mut service, &mut entropy, &mut workspace, now)?;
        }
        "password-change" => {
            let s = service.login(b"pj", PASSWORD, &mut workspace, 1)?;
            let second = service.login(b"pj", PASSWORD, &mut workspace, 2)?;
            service.change_password(&s, PASSWORD, SECOND, &mut entropy, &mut workspace, 3, now)?;
            assert!(service.credentials(&s).is_err());
            assert!(service.credentials(&second).is_err());
        }
        "password-state" => {
            if service.login(b"pj", PASSWORD, &mut workspace, 1).is_err() {
                service.login(b"pj", SECOND, &mut workspace, 2)?;
            } else {
                assert!(service.login(b"pj", SECOND, &mut workspace, 2).is_err());
            }
        }
        "settings-persisted" => {
            assert!(service.login(b"guest", SECOND, &mut workspace, 1).is_err());
            let s = service.login(
                b"guest",
                b"updated private sysvoid passphrase",
                &mut workspace,
                2,
            )?;
            assert_eq!(service.profile(&s)?.uid, 1001);
            assert!(!service.profile(&s)?.administrator);
            service.login(b"pj", PASSWORD, &mut workspace, 3)?;
        }
        "recover-setup" => {
            if service.needs_setup()? {
                service.setup(b"pj", PASSWORD, &mut entropy, &mut workspace, now)?;
            }
            let s = service.login(b"pj", PASSWORD, &mut workspace, 1)?;
            assert_eq!(service.profile(&s)?.uid, 1000);
        }
        "check" => {
            assert!(!service.needs_setup()?);
            let s = service.login(b"pj", PASSWORD, &mut workspace, 1)?;
            assert_eq!(service.profile(&s)?.uid, 1000);
            let mut profiles = [Profile {
                uid: 0,
                gid: 0,
                administrator: false,
                enabled: false,
                name: [0; 32],
                name_len: 0,
            }; MAX_USERS];
            let count = service.list(&s, &mut profiles)?;
            assert!((1..=2).contains(&count));
            if count == 2 {
                assert_eq!(&profiles[1].name[..profiles[1].name_len], b"guest");
                assert_eq!(profiles[1].uid, 1001);
                assert!(!profiles[1].administrator);
                service.login(b"guest", SECOND, &mut workspace, 2)?;
            }
        }
        "create" => {
            let s = service.login(b"pj", PASSWORD, &mut workspace, 1)?;
            service.create(
                &s,
                b"guest",
                SECOND,
                false,
                &mut entropy,
                &mut workspace,
                now,
            )?;
        }
        "tree-transfer" | "tree-transfer-ro" | "tree-copy-fault" | "tree-move-fault"
        | "tree-cancel-fault" => {
            let admin = service.login(b"pj", PASSWORD, &mut workspace, 1)?;
            if args[0].ends_with("fault") {
                let result =
                    service.with_access(&admin, |a| crate::tree_transfers::fault(a, &args[0], now));
                if result.is_err() {
                    assert!(service.profile(&admin).is_err());
                }
                return result;
            }
            let guest = service.login(b"guest", SECOND, &mut workspace, 2)?;
            for (s, uid) in [(&admin, 1000), (&guest, 1001)] {
                service.with_access(s, |a| {
                    crate::tree_transfers::run(a, uid, now, args[0].ends_with("-ro"))
                })?;
                service.profile(s)?;
            }
            println!(
                "PASS: folder copy/move, whole-tree qualification, progress, cancellation, collisions, cycles and private accounts"
            );
        }
        "cross-folder" | "cross-folder-ro" | "cross-copy-fault" | "cross-move-fault" => {
            let admin = service.login(b"pj", PASSWORD, &mut workspace, 1)?;
            if args[0].ends_with("fault") {
                let op = if args[0] == "cross-copy-fault" {
                    crate::explorer::Operation::Copy
                } else {
                    crate::explorer::Operation::Move
                };
                let result =
                    service.with_access(&admin, |a| crate::cross_folder::fault(a, op, now));
                if result.is_err() {
                    assert!(service.profile(&admin).is_err());
                }
                return result;
            }
            let guest = service.login(b"guest", SECOND, &mut workspace, 2)?;
            for (s, uid) in [(&admin, 1000), (&guest, 1001)] {
                service.with_access(s, |a| {
                    crate::cross_folder::run(a, uid, now, args[0].ends_with("-ro"))
                })?;
                service.profile(s)?;
            }
            println!(
                "PASS: home-confined destination picker, cross-folder copy/move, permissions, collisions, stale confirmation and cancellation"
            );
        }
        "copy-control" | "copy-cancel-fault" | "copy-control-fault" => {
            use crate::explorer::{Action, Explorer, Operation};
            let admin = service.login(b"pj", PASSWORD, &mut workspace, 1)?;
            if args[0] != "copy-control" {
                let result = service.with_access(&admin, |a| {
                    let mut e = Explorer::new(1000)?;
                    e.load(a)?;
                    crate::explorer_checks::select(&mut e, a, b"large.bin")?;
                    e.perform_at(a, Action::Begin(Operation::Copy), now)?;
                    crate::explorer_checks::type_text(&mut e, b"Cancelled.bin");
                    e.perform_with_progress(a, Action::Submit, now, |p| {
                        if p.completed == 0 || p.cancelling {
                            return Ok(true);
                        }
                        if args[0] == "copy-control-fault" {
                            Err(b"copy control input failed")
                        } else {
                            Ok(false)
                        }
                    })?;
                    assert!(e.operation_cancelled());
                    Ok(())
                });
                if result.is_err() {
                    assert!(service.profile(&admin).is_err());
                } else {
                    service.profile(&admin)?;
                }
                return result;
            }
            let guest = service.login(b"guest", SECOND, &mut workspace, 2)?;
            for (token, uid) in [(&admin, 1000), (&guest, 1001)] {
                service.with_access(token, |a| {
                    let source = format!("home/{uid}/large.bin");
                    let original = crate::explorer_checks::bytes(a, source.as_bytes())?;
                    for limit in [0, 1, 4096, 65536, 65537] {
                        let mut e = Explorer::new(uid)?;
                        e.load(a)?;
                        crate::explorer_checks::select(&mut e, a, b"large.bin")?;
                        e.perform_at(a, Action::Begin(Operation::Copy), now)?;
                        crate::explorer_checks::type_text(&mut e, b"Cancelled.bin");
                        let mut previous = 0;
                        let mut cancelling = false;
                        e.perform_with_progress(a, Action::Submit, now, |p| {
                            assert!(p.completed >= previous && p.completed <= p.total);
                            assert_eq!(p.total, 65537);
                            previous = p.completed;
                            if p.cancelling {
                                cancelling = true;
                                return Ok(true);
                            }
                            Ok(p.completed < limit)
                        })?;
                        assert!(e.operation_cancelled());
                        assert!(!e.operation_completed());
                        assert!(!e.dialog_open());
                        assert_eq!(cancelling, limit != 0);
                        assert!(
                            a.metadata(format!("home/{uid}/Cancelled.bin").as_bytes())
                                .is_err()
                        );
                        assert!(
                            a.metadata(format!("home/{uid}/.sysvoid-copy.part").as_bytes())
                                .is_err()
                        );
                        assert_eq!(
                            crate::explorer_checks::bytes(a, source.as_bytes())?,
                            original
                        );
                    }
                    // Successful progress is monotonic and reaches the exact tail.
                    let mut e = Explorer::new(uid)?;
                    e.load(a)?;
                    crate::explorer_checks::select(&mut e, a, b"large.bin")?;
                    e.perform_at(a, Action::Begin(Operation::Copy), now)?;
                    crate::explorer_checks::type_text(&mut e, b"Controlled.bin");
                    let mut done = 0;
                    let mut calls = 0;
                    e.perform_with_progress(a, Action::Submit, now, |p| {
                        assert!(!p.cancelling && p.completed >= done);
                        done = p.completed;
                        calls += 1;
                        Ok(true)
                    })?;
                    assert!(e.operation_completed());
                    assert_eq!(done, 65537);
                    assert_eq!(calls, 18);
                    assert_eq!(
                        crate::explorer_checks::bytes(
                            a,
                            format!("home/{uid}/Controlled.bin").as_bytes()
                        )?,
                        original
                    );
                    a.remove(format!("home/{uid}/Controlled.bin").as_bytes(), now)?;
                    Ok(())
                })?;
                service.profile(token)?;
            }
            println!(
                "PASS: monotonic copy progress, exact tail, early/mid/final cancellation and account isolation"
            );
        }
        "large-copy" => {
            let admin = service.login(b"pj", PASSWORD, &mut workspace, 1)?;
            let result = service.with_access(&admin, |a| {
                use crate::explorer::{Explorer, Operation};
                let size = a.metadata(b"home/1000/Huge.bin")?.size;
                let mut e = Explorer::new(1000)?;
                e.load(a)?;
                crate::explorer_checks::select(&mut e, a, b"Huge.bin")?;
                crate::explorer_checks::operation(
                    &mut e,
                    a,
                    Operation::Copy,
                    b"HugeCopy.bin",
                    now,
                )?;
                assert!(e.operation_completed());
                let m = a.metadata(b"home/1000/HugeCopy.bin")?;
                assert_eq!(
                    (m.size, m.uid, m.gid, m.mode & 0o777),
                    (size, 1000, 1000, 0o600)
                );
                Ok(())
            });
            if result.is_err() {
                assert!(service.profile(&admin).is_err());
            } else {
                service.profile(&admin)?;
            }
            return result;
        }
        "recycle" | "recycle-check" | "recycle-fault" | "restore-fault" => {
            let admin = service.login(b"pj", PASSWORD, &mut workspace, 1)?;
            if args[0] == "recycle-check" {
                service.with_access(&admin, |a| {
                    let mut e = crate::explorer::Explorer::new(1000)?;
                    e.load(a)?;
                    e.perform(a, crate::explorer::Action::Bin)?;
                    assert!(e.row_count() <= 1);
                    Ok(())
                })?;
                service.profile(&admin)?;
                return Ok(());
            }
            if args[0] != "recycle" {
                let result = service.with_access(&admin, |a| {
                    crate::recycle_checks::fault(a, args[0] == "restore-fault", now)
                });
                if result.is_err() {
                    assert!(service.profile(&admin).is_err());
                }
                return result;
            }
            let guest = service.login(b"guest", SECOND, &mut workspace, 2)?;
            for (token, uid) in [(&admin, 1000), (&guest, 1001)] {
                service.with_access(token, |a| crate::recycle_checks::run(a, uid, now))?;
                service.profile(token)?;
            }
            println!(
                "PASS: recycle, durable restore, collisions, cancellation, subtree purge and account boundaries"
            );
        }
        "explorer-operations" | "explorer-operations-ro" | "explorer-copy-fault" => {
            let admin = service.login(b"pj", PASSWORD, &mut workspace, 1)?;
            if args[0] == "explorer-copy-fault" {
                let result =
                    service.with_access(&admin, |a| crate::explorer_checks::copy_for_fault(a, now));
                if result.is_err() {
                    assert!(service.profile(&admin).is_err());
                }
                return result;
            }
            let guest = service.login(b"guest", SECOND, &mut workspace, 2)?;
            for (token, uid) in [(&admin, 1000), (&guest, 1001)] {
                service.with_access(token, |a| {
                    crate::explorer_checks::run(a, uid, now, args[0].ends_with("-ro"))
                })?;
                service.profile(token)?;
            }
            println!(
                "PASS: explorer mutations, cancellation, no overwrite, confirmation, stale dialogs and permission gates"
            );
        }
        "explorer-folders" | "explorer-folders-ro" => {
            use crate::explorer::{Explorer, FOLDERS};
            let admin = service.login(b"pj", PASSWORD, &mut workspace, 1)?;
            let guest = service.login(b"guest", SECOND, &mut workspace, 2)?;
            let readonly = args[0].ends_with("-ro");
            for (token, uid) in [(&admin, 1000), (&guest, 1001)] {
                let mut browser = Explorer::new(uid)?;
                service.with_access(token, |a| {
                    browser.prepare_folders(a, now)?;
                    let epoch = a.namespace_epoch();
                    browser.prepare_folders(a, now)?;
                    assert_eq!(a.namespace_epoch(), epoch);
                    for folder in FOLDERS {
                        let path = format!("home/{uid}/{}", core::str::from_utf8(folder).unwrap());
                        if readonly { assert!(a.metadata(path.as_bytes()).is_err()); }
                        else {
                            let m = a.metadata(path.as_bytes())?;
                            assert!(m.directory);
                            assert_eq!((m.uid, m.gid, m.mode & 0o777), (uid, uid, 0o700));
                        }
                    }
                    Ok(())
                })?;
            }
            let mut wrong = Explorer::new(1000)?;
            service.with_access(&guest, |a| { assert!(wrong.prepare_folders(a, now).is_err()); Ok(()) })?;
        }
        "explorer" | "explorer-stale" => {
            use crate::explorer::{Action, Explorer, Mode};
            let admin = service.login(b"pj", PASSWORD, &mut workspace, 1)?;
            let guest = service.login(b"guest", SECOND, &mut workspace, 2)?;
            fn find(e: &Explorer, name: &[u8]) -> usize {
                (0..e.row_count())
                    .find(|&i| e.entry_name(i) == Some(name))
                    .unwrap()
            }
            for (token, uid) in [(&admin, 1000), (&guest, 1001)] {
                let mut browser = Explorer::new(uid)?;
                service.with_access(token, |a| browser.load(a))?;
                assert_eq!(browser.row_count(), 16);
                let welcome = find(&browser, b"welcome.txt");
                service.with_access(token, |a| browser.perform(a, Action::Open(welcome)))?;
                assert_eq!(browser.mode, Mode::Preview);
                assert_eq!(
                    browser.preview_bytes(),
                    format!("Private welcome for user {uid}.\n").as_bytes()
                );
                service.with_access(token, |a| browser.perform(a, Action::Up))?;
                let denied = find(&browser, b"Denied.txt");
                service.with_access(token, |a| browser.perform(a, Action::Open(denied)))?;
                assert!(browser.denied());
                assert!(browser.preview_bytes().is_empty());
                service.profile(token)?;
                let binary = find(&browser, b"binary.bin");
                service.with_access(token, |a| browser.perform(a, Action::Open(binary)))?;
                assert_eq!(browser.mode, Mode::Unsupported);
                assert!(browser.preview_bytes().is_empty());
                service.with_access(token, |a| browser.perform(a, Action::Home))?;
                service.with_access(token, |a| browser.perform(a, Action::Next))?;
                assert_eq!(browser.row_count(), 9);
                assert_eq!(browser.entry_name(0), Some(b"entry-11.txt" as &[u8]));
                service.with_access(token, |a| browser.perform(a, Action::Previous))?;
                let docs = find(&browser, b"Documents");
                service.with_access(token, |a| browser.perform(a, Action::Open(docs)))?;
                assert_eq!(browser.row_count(), 1);
                service.with_access(token, |a| browser.perform(a, Action::Open(0)))?;
                assert_eq!(
                    browser.preview_bytes(),
                    format!("Private document for user {uid}.\n").as_bytes()
                );
                service.with_access(token, |a| browser.perform(a, Action::Home))?;
                service.with_access(token, |a| browser.perform(a, Action::Up))?;
                assert_eq!(browser.row_count(), 16);
                service.with_access(token, |a| {
                    let mut out = [0; 64];
                    let other = if uid == 1000 { 1001 } else { 1000 };
                    assert!(
                        a.read(format!("home/{other}/welcome.txt").as_bytes(), 0, &mut out)
                            .is_err()
                    );
                    Ok(())
                })?;
                if args[0] == "explorer-stale" {
                    let selected = find(&browser, b"welcome.txt");
                    let path = format!("home/{uid}/changed.txt");
                    service.with_access(token, |a| a.create(path.as_bytes(), false, 0o600, now))?;
                    service.with_access(token, |a| browser.perform(a, Action::Open(selected)))?;
                    assert_eq!(browser.mode, Mode::Directory);
                    assert!(browser.preview_bytes().is_empty());
                    service.with_access(token, |a| a.remove(path.as_bytes(), now))?;
                }
            }
            let mut cached = Explorer::new(1000)?;
            service.with_access(&admin, |a| cached.load(a))?;
            let index = find(&cached, b"welcome.txt");
            service.with_access(&admin, |a| cached.perform(a, Action::Open(index)))?;
            assert!(!cached.preview_bytes().is_empty());
            service.with_access(&guest, |a| {
                assert!(cached.load(a).is_err());
                Ok(())
            })?;
            assert!(cached.preview_bytes().is_empty());
            assert_eq!(cached.row_count(), 0);
            println!(
                "PASS: read-only explorer pages, previews, permission gates and home confinement"
            );
        }
        "scenario" => {
            assert!(service.needs_setup()?);
            assert!(
                service
                    .setup(b"root", PASSWORD, &mut entropy, &mut workspace, now)
                    .is_err()
            );
            assert!(
                service
                    .setup(b"pj", b"short", &mut entropy, &mut workspace, now)
                    .is_err()
            );
            assert_eq!(
                service.setup(b"pj", PASSWORD, &mut entropy, &mut workspace, now)?,
                1000
            );
            assert!(
                service
                    .setup(b"other", PASSWORD, &mut entropy, &mut workspace, now)
                    .is_err()
            );
            let admin = service.login(b"pj", PASSWORD, &mut workspace, 1)?;
            assert!(service.profile(&admin)?.administrator);
            assert!(service.set_access(&admin, b"pj", false, true, now).is_err());
            assert!(service.remove(&admin, b"pj", now).is_err());
            assert_eq!(
                service.create(
                    &admin,
                    b"guest",
                    SECOND,
                    false,
                    &mut entropy,
                    &mut workspace,
                    now
                )?,
                1001
            );
            let guest = service.login(b"guest", SECOND, &mut workspace, 2)?;
            assert!(!service.profile(&guest)?.administrator);
            assert!(
                service
                    .create(
                        &guest,
                        b"intruder",
                        SECOND,
                        true,
                        &mut entropy,
                        &mut workspace,
                        now
                    )
                    .is_err()
            );
            assert!(
                service
                    .reset_password(&guest, b"pj", SECOND, &mut entropy, &mut workspace, now)
                    .is_err()
            );
            assert!(service.set_access(&guest, b"pj", true, false, now).is_err());
            assert!(service.remove(&guest, b"pj", now).is_err());
            let credentials = service.credentials(&guest)?;
            assert!(service.with_tasks(&[(0, &guest)], |_, _| Ok(())).is_err());
            assert!(
                service
                    .with_tasks(&[(1, &guest), (1, &admin)], |_, _| Ok(()))
                    .is_err()
            );
            service.with_tasks(&[(2, &guest)], |mount, identities| {
                assert_eq!(identities.len(), 1);
                let mut user = mount.task_access(identities[0].0, &identities[0].1)?;
                assert!(user.read_dir(b"system/accounts", 0, |_| true).is_err());
                user.create(b"home/1001/during-session", false, 0o600, now)?;
                Ok(())
            })?;
            assert!(
                service
                    .change_password(
                        &guest,
                        b"wrong",
                        PASSWORD,
                        &mut entropy,
                        &mut workspace,
                        3,
                        now
                    )
                    .is_err()
            );
            service.change_password(
                &guest,
                SECOND,
                PASSWORD,
                &mut entropy,
                &mut workspace,
                4,
                now,
            )?;
            assert!(service.credentials(&guest).is_err());
            assert!(service.with_tasks(&[(2, &guest)], |_, _| Ok(())).is_err());
            assert!(service.login(b"guest", SECOND, &mut workspace, 5).is_err());
            let guest = service.login(b"guest", PASSWORD, &mut workspace, 6)?;
            service.set_access(&admin, b"guest", false, false, now)?;
            assert!(service.credentials(&guest).is_err());
            assert!(
                service
                    .login(b"guest", PASSWORD, &mut workspace, 7)
                    .is_err()
            );
            service.set_access(&admin, b"guest", true, false, now)?;
            let guest = service.login(b"guest", PASSWORD, &mut workspace, 8)?;
            service.logout(guest)?;
            service.remove(&admin, b"guest", now)?;
            assert_eq!(
                service.create(
                    &admin,
                    b"newuser",
                    SECOND,
                    false,
                    &mut entropy,
                    &mut workspace,
                    now
                )?,
                1002
            );
            for time in 9..14 {
                assert!(
                    matches!(service.login(b"missing",b"wrong",&mut workspace,time),Err(e) if e==INVALID_LOGIN)
                );
            }
            assert!(
                matches!(service.login(b"pj",PASSWORD,&mut workspace,14),Err(e) if e==THROTTLED)
            );
            assert!(
                matches!(service.login(b"pj",PASSWORD,&mut workspace,1),Err(e) if e==THROTTLED)
            );
            let admin = service.login(b"pj", PASSWORD, &mut workspace, 1000)?;
            let mut profiles = [Profile {
                uid: 0,
                gid: 0,
                administrator: false,
                enabled: false,
                name: [0; 32],
                name_len: 0,
            }; MAX_USERS];
            assert_eq!(service.list(&admin, &mut profiles)?, 2);
            assert_eq!(profiles[1].uid, 1002);
            drop(service);
            let mut user = mount.access(&credentials);
            user.create(b"home/1001/private", false, 0o600, now)?;
            assert!(user.read_dir(b"home/1000", 0, |_| true).is_err());
            assert!(user.read_dir(b"system/accounts", 0, |_| true).is_err());
            let mut service = Service::open(&mut mount, &mut entropy)?;
            assert!(service.credentials(&admin).is_err());
            let s = service.login(b"pj", PASSWORD, &mut workspace, 1)?;
            service.logout(s)?;
            let mut sessions = Vec::new();
            for time in 2..18 {
                sessions.push(service.login(b"pj", PASSWORD, &mut workspace, time)?);
            }
            assert!(service.login(b"pj", PASSWORD, &mut workspace, 18).is_err());
            service.logout(sessions.pop().unwrap())?;
            service.login(b"pj", PASSWORD, &mut workspace, 19)?;
        }
        _ => return Err(b"unknown account test"),
    }
    println!("PASS: account operation, persistence and authorization");
    Ok(())
}
