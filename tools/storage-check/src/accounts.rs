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
