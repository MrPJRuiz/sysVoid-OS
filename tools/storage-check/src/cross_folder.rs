use crate::{
    Result,
    access::Access,
    account_form::Key,
    explorer::{Action, Explorer, Operation},
    explorer_checks::{bytes, select, type_text},
    ext4::write::Device,
};
pub fn folder<D: Device>(
    e: &mut Explorer,
    a: &mut Access<'_, '_, '_, D>,
    name: &[u8],
) -> Result<()> {
    loop {
        if let Some(i) = (0..12).find(|&i| e.destination_name(i) == Some(name)) {
            return e.perform(a, Action::Destination(i));
        }
        let old = e.destination_name(0).map(|n| n.to_vec());
        e.perform(a, Action::DestinationNext)?;
        if old.as_deref() == e.destination_name(0) {
            panic!("destination folder missing: {:?}", name);
        }
    }
}
pub fn run<D: Device>(
    a: &mut Access<'_, '_, '_, D>,
    uid: u32,
    now: u32,
    readonly: bool,
) -> Result<()> {
    let home = format!("home/{uid}");
    let path = |n: &str| format!("{home}/{n}").into_bytes();
    let original = bytes(a, &path("welcome.txt"))?;
    let mut e = Explorer::new(uid)?;
    e.load(a)?;
    for op in [Operation::Copy, Operation::Move] {
        select(&mut e, a, b"welcome.txt")?;
        e.perform_at(a, Action::Begin(op), now)?;
        folder(&mut e, a, b"Documents")?;
        // Picker Home/Up never escape the signed-in account.
        e.perform(a, Action::DestinationHome)?;
        e.perform(a, Action::DestinationUp)?;
        assert!(e.destination_name(0).is_some());
        folder(&mut e, a, b"Locked")?;
        e.perform_at(a, Action::Submit, now)?;
        assert!(!e.operation_completed());
        assert!(a.metadata(&path("Locked/welcome.txt")).is_err());
        e.perform(a, Action::Cancel)?;
        select(&mut e, a, b"welcome.txt")?;
        e.perform_at(a, Action::Begin(op), now)?;
        folder(&mut e, a, b"NoAccess")?;
        assert!(e.denied());
        assert!(e.destination_name(0).is_some()); // denied folder restores home list
        e.perform(a, Action::Cancel)?;
        if readonly {
            select(&mut e, a, b"welcome.txt")?;
            e.perform_at(a, Action::Begin(op), now)?;
            folder(&mut e, a, b"Documents")?;
            e.perform_at(a, Action::Submit, now)?;
            assert!(!e.operation_completed());
            e.perform(a, Action::Cancel)?;
        }
    }
    if readonly {
        assert_eq!(bytes(a, &path("welcome.txt"))?, original);
        return Ok(());
    }
    select(&mut e, a, b"welcome.txt")?;
    e.perform_at(a, Action::Begin(Operation::Copy), now)?;
    folder(&mut e, a, b"Documents")?;
    // Blank name preserves the original name in the chosen destination.
    e.perform_at(a, Action::Submit, now)?;
    assert!(e.operation_completed());
    assert_eq!(bytes(a, &path("Documents/welcome.txt"))?, original);
    assert_eq!(bytes(a, &path("welcome.txt"))?, original);
    assert!(a.metadata(&path("Documents/.sysvoid-copy.part")).is_err());
    // Collision cannot replace a document with different contents.
    let document = bytes(a, &path("Documents/readme.txt"))?;
    select(&mut e, a, b"welcome.txt")?;
    e.perform_at(a, Action::Begin(Operation::Copy), now)?;
    folder(&mut e, a, b"Documents")?;
    type_text(&mut e, b"readme.txt");
    e.perform_at(a, Action::Submit, now)?;
    assert!(!e.operation_completed());
    assert_eq!(bytes(a, &path("Documents/readme.txt"))?, document);
    e.perform(a, Action::Cancel)?;
    // Copy cancellation cleans up staging in the destination, never the source.
    select(&mut e, a, b"large.bin")?;
    e.perform_at(a, Action::Begin(Operation::Copy), now)?;
    folder(&mut e, a, b"Downloads")?;
    e.perform_with_progress(a, Action::Submit, now, |p| {
        Ok(p.completed == 0 || p.cancelling)
    })?;
    assert!(e.operation_cancelled());
    assert!(a.metadata(&path("Downloads/large.bin")).is_err());
    assert!(a.metadata(&path("Downloads/.sysvoid-copy.part")).is_err());
    // Pagination selects a folder past the first twelve destinations.
    select(&mut e, a, b"large.bin")?;
    e.perform_at(a, Action::Begin(Operation::Copy), now)?;
    folder(&mut e, a, b"Folder23")?;
    e.perform_at(a, Action::Submit, now)?;
    assert!(e.operation_completed());
    assert_eq!(
        bytes(a, &path("Folder23/large.bin"))?,
        bytes(a, &path("large.bin"))?
    );
    // Move the copy back to another folder with a new name, without streaming.
    select(&mut e, a, b"Folder23")?;
    let open = e.input(Key::Enter);
    e.perform(a, open)?;
    e.perform_at(a, Action::Begin(Operation::Move), now)?;
    e.perform(a, Action::DestinationHome)?;
    folder(&mut e, a, b"Downloads")?;
    type_text(&mut e, b"Moved.bin");
    e.perform_with_progress(a, Action::Submit, now, |_| {
        panic!("move must not copy file data")
    })?;
    assert!(e.operation_completed());
    assert!(a.metadata(&path("Folder23/large.bin")).is_err());
    assert_eq!(
        bytes(a, &path("Downloads/Moved.bin"))?,
        bytes(a, &path("large.bin"))?
    );
    let m = a.metadata(&path("Downloads/Moved.bin"))?;
    assert_eq!((m.uid, m.gid, m.mode & 0o777), (uid, uid, 0o600));
    // Moving onto an existing name, onto itself, or after stale selection is safe.
    select(&mut e, a, b"welcome.txt")?;
    e.perform_at(a, Action::Begin(Operation::Move), now)?;
    e.perform_at(a, Action::Submit, now)?;
    assert!(!e.operation_completed());
    e.perform(a, Action::Cancel)?;
    select(&mut e, a, b"welcome.txt")?;
    e.perform_at(a, Action::Begin(Operation::Move), now)?;
    folder(&mut e, a, b"Documents")?;
    e.perform_at(a, Action::Submit, now)?;
    assert!(!e.operation_completed());
    e.perform(a, Action::Cancel)?;
    select(&mut e, a, b"welcome.txt")?;
    e.perform_at(a, Action::Begin(Operation::Move), now)?;
    folder(&mut e, a, b"Downloads")?;
    a.create(&path("changed.txt"), false, 0o600, now)?;
    e.perform_at(a, Action::Submit, now)?;
    assert!(!e.operation_completed());
    assert!(!e.dialog_open());
    assert!(a.metadata(&path("Downloads/welcome.txt")).is_err());
    assert_eq!(bytes(a, &path("welcome.txt"))?, original);
    // User-readable but non-writable source folders do not permit a move.
    select(&mut e, a, b"Locked")?;
    let open = e.input(Key::Enter);
    e.perform(a, open)?;
    e.perform_at(a, Action::Begin(Operation::Move), now)?;
    e.perform(a, Action::DestinationHome)?;
    type_text(&mut e, b"Forbidden.txt");
    e.perform_at(a, Action::Submit, now)?;
    assert!(e.denied());
    assert!(a.metadata(&path("Locked/keep.txt")).is_ok());
    assert!(a.metadata(&path("Forbidden.txt")).is_err());
    Ok(())
}
pub fn fault<D: Device>(a: &mut Access<'_, '_, '_, D>, op: Operation, now: u32) -> Result<()> {
    let mut e = Explorer::new(1000)?;
    e.load(a)?;
    select(
        &mut e,
        a,
        if op == Operation::Copy {
            b"large.bin"
        } else {
            b"welcome.txt"
        },
    )?;
    e.perform_at(a, Action::Begin(op), now)?;
    folder(&mut e, a, b"Documents")?;
    e.perform_at(a, Action::Submit, now)
}
