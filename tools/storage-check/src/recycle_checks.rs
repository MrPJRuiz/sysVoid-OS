use crate::{
    Result,
    access::Access,
    account_form::Key,
    explorer::{Action, Explorer, Operation},
    explorer_checks::{bytes, operation, select},
    ext4::write::Device,
};
pub fn select_bin<D: Device>(
    e: &mut Explorer,
    a: &mut Access<'_, '_, '_, D>,
    label: &[u8],
) -> Result<()> {
    e.perform(a, Action::Bin)?;
    loop {
        if let Some(i) = (0..e.row_count()).find(|&i| e.entry_label(i) == Some(label)) {
            for _ in 0..i {
                e.input(Key::Down);
            }
            return Ok(());
        }
        let first = e.entry_name(0).map(|n| n.to_vec());
        e.perform(a, Action::Next)?;
        if first.as_deref() == e.entry_name(0) {
            panic!("missing bin label: {:?}", label);
        }
    }
}
pub fn run<D: Device>(a: &mut Access<'_, '_, '_, D>, uid: u32, now: u32) -> Result<()> {
    let home = format!("home/{uid}");
    let path = |name: &str| format!("{home}/{name}").into_bytes();
    let mut e = Explorer::new(uid)?;
    e.load(a)?;
    e.perform(a, Action::Bin)?;
    assert_eq!(e.row_count(), 0); // opening an unused bin creates nothing
    assert!(a.metadata(&path(".recycle")).is_err());
    let other = if uid == 1000 { 1001 } else { 1000 };
    assert_eq!(
        a.read_dir(format!("home/{other}/.recycle").as_bytes(), 0, |_| true)
            .unwrap_err(),
        b"filesystem permission denied"
    );
    let original = bytes(a, &path("welcome.txt"))?;
    select(&mut e, a, b"welcome.txt")?;
    e.perform_at(a, Action::Begin(Operation::Delete), now)?;
    assert!(e.operation_completed());
    assert!(!e.dialog_open());
    assert!(a.metadata(&path("welcome.txt")).is_err());
    let m = a.metadata(&path(".recycle"))?;
    assert_eq!((m.uid, m.mode & 0o777), (uid, 0o700));
    assert_eq!(bytes(a, &path(".recycle/00000001/item"))?, original);
    assert!((0..e.row_count()).all(|i| e.entry_name(i) != Some(b".recycle")));
    // Reopen the UI state as after a reboot; restoration uses durable metadata.
    e = Explorer::new(uid)?;
    select_bin(&mut e, a, b"welcome.txt")?;
    e.perform_at(a, Action::Begin(Operation::Restore), now)?;
    assert!(e.operation_completed());
    assert!(!e.dialog_open());
    assert_eq!(bytes(a, &path("welcome.txt"))?, original);
    assert_eq!(e.row_count(), 0);
    // Restore collision must retain both the new original and the recycled file.
    select(&mut e, a, b"welcome.txt")?;
    e.perform_at(a, Action::Begin(Operation::Delete), now)?;
    a.create(&path("welcome.txt"), false, 0o600, now)?;
    a.write_at(&path("welcome.txt"), 0, b"replacement", now)?;
    select_bin(&mut e, a, b"welcome.txt")?;
    e.perform_at(a, Action::Begin(Operation::Restore), now)?;
    assert!(!e.operation_completed());
    assert!(!e.dialog_open());
    assert_eq!(bytes(a, &path("welcome.txt"))?, b"replacement");
    assert_eq!(bytes(a, &path(".recycle/00000001/item"))?, original);
    a.remove(&path("welcome.txt"), now)?;
    select_bin(&mut e, a, b"welcome.txt")?;
    e.perform_at(a, Action::Begin(Operation::Restore), now)?;
    assert_eq!(bytes(a, &path("welcome.txt"))?, original);
    // A nonempty folder moves and restores as a whole, without copying data.
    let doc = bytes(a, &path("Documents/readme.txt"))?;
    select(&mut e, a, b"Documents")?;
    e.perform_at(a, Action::Begin(Operation::Delete), now)?;
    assert!(a.metadata(&path("Documents")).is_err());
    select_bin(&mut e, a, b"Documents")?;
    e.perform_at(a, Action::Begin(Operation::Restore), now)?;
    assert_eq!(bytes(a, &path("Documents/readme.txt"))?, doc);
    select(&mut e, a, b"Documents")?;
    e.perform_at(a, Action::Begin(Operation::Delete), now)?;
    select_bin(&mut e, a, b"Documents")?;
    e.perform_at(a, Action::Begin(Operation::Delete), now)?;
    assert!(e.dialog_open());
    assert_eq!(e.input(Key::Text(b'D')), Action::None); // no typed confirmation
    assert_eq!(e.input(Key::Escape), Action::Cancel);
    e.perform(a, Action::Cancel)?;
    assert!(
        a.metadata(&path(".recycle/00000001/item/readme.txt"))
            .is_ok()
    );
    // Stale confirmation cannot delete a newly changed selection.
    e.perform_at(a, Action::Begin(Operation::Delete), now)?;
    a.create(&path("changed.txt"), false, 0o600, now)?;
    e.perform_at(a, Action::Submit, now)?;
    assert!(!e.dialog_open());
    assert!(
        a.metadata(&path(".recycle/00000001/item/readme.txt"))
            .is_ok()
    );
    select_bin(&mut e, a, b"Documents")?;
    e.perform_at(a, Action::Begin(Operation::Delete), now)?;
    e.perform_at(a, Action::Submit, now)?;
    assert!(e.operation_completed());
    assert_eq!(e.row_count(), 0);
    assert!(a.metadata(&path(".recycle/00000001")).is_err());
    // Same basenames from different locations each restore to their own parent.
    for name in ["A", "B"] {
        a.create(&path(name), true, 0o700, now)?;
        let file = path(&format!("{name}/same.txt"));
        a.create(&file, false, 0o600, now)?;
        a.write_at(&file, 0, name.as_bytes(), now)?;
        select(&mut e, a, name.as_bytes())?;
        let open = e.input(Key::Enter);
        e.perform(a, open)?;
        e.perform_at(a, Action::Begin(Operation::Delete), now)?;
    }
    for _ in 0..2 {
        select_bin(&mut e, a, b"same.txt")?;
        e.perform_at(a, Action::Begin(Operation::Restore), now)?;
    }
    assert_eq!(bytes(a, &path("A/same.txt"))?, b"A");
    assert_eq!(bytes(a, &path("B/same.txt"))?, b"B");
    // Incomplete containers from loss before metadata/data publication are safe
    // to show and explicitly discard; no original payload is inferred.
    a.create(&path(".recycle/00000001"), true, 0o700, now)?;
    a.create(&path(".recycle/00000001/info"), false, 0o600, now)?;
    select_bin(&mut e, a, b"Unfinished recycle entry")?;
    e.perform_at(a, Action::Begin(Operation::Delete), now)?;
    e.perform_at(a, Action::Submit, now)?;
    assert!(e.operation_completed());
    assert_eq!(e.row_count(), 0);
    operation(&mut e, a, Operation::Restore, b"", now)?; // empty bin is harmless
    a.create(&path("Budget"), true, 0o700, now)?;
    a.create(&path("Budget/child"), false, 0o600, now)?;
    Explorer::check_purge_budget(a, &path("Budget"), now)?;
    // Metadata is treated as untrusted even when its file belongs to this user.
    a.create(&path(".recycle/00000001"), true, 0o700, now)?;
    a.create(&path(".recycle/00000001/info"), false, 0o600, now)?;
    a.create(&path(".recycle/00000001/item"), false, 0o600, now)?;
    let outside = b"home/10010/stolen";
    let mut forged = b"SVTRASH1".to_vec();
    forged.extend_from_slice(&(outside.len() as u16).to_le_bytes());
    forged.extend_from_slice(outside);
    a.write_at(&path(".recycle/00000001/info"), 0, &forged, now)?;
    assert!(e.perform(a, Action::Bin).is_err());
    assert!(a.metadata(&path(".recycle/00000001/item")).is_ok());
    assert_eq!(bytes(a, &path("welcome.txt"))?, original);
    a.remove(&path(".recycle/00000001/info"), now)?;
    a.remove(&path(".recycle/00000001/item"), now)?;
    a.remove(&path(".recycle/00000001"), now)?;
    Ok(())
}
pub fn fault<D: Device>(a: &mut Access<'_, '_, '_, D>, restore: bool, now: u32) -> Result<()> {
    let mut e = Explorer::new(1000)?;
    e.load(a)?;
    if restore {
        select_bin(&mut e, a, b"welcome.txt")?;
        e.perform_at(a, Action::Begin(Operation::Restore), now)
    } else {
        select(&mut e, a, b"welcome.txt")?;
        e.perform_at(a, Action::Begin(Operation::Delete), now)
    }
}
