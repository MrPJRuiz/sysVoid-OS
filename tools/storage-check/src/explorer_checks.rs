//! Real dialog actions against the shared filesystem and user access gate.
use crate::{
    Result,
    access::Access,
    account_form::Key,
    explorer::{Action, Explorer, Mode, Operation},
    ext4::write::Device,
};

fn select<D: Device>(e: &mut Explorer, a: &mut Access<'_, '_, '_, D>, name: &[u8]) -> Result<()> {
    e.perform(a, Action::Home)?;
    loop {
        if let Some(index) = (0..e.row_count()).find(|&i| e.entry_name(i) == Some(name)) {
            for _ in 0..index {
                e.input(Key::Down);
            }
            return Ok(());
        }
        let first = e.entry_name(0).map(|n| n.to_vec());
        e.perform(a, Action::Next)?;
        if first.as_deref() == e.entry_name(0) {
            panic!("fixture entry missing: {:?}", name);
        }
    }
}
fn type_text(e: &mut Explorer, name: &[u8]) {
    e.input(Key::Clear);
    for &b in name {
        assert_eq!(e.input(Key::Text(b)), Action::Redraw);
    }
}
fn operation<D: Device>(
    e: &mut Explorer,
    a: &mut Access<'_, '_, '_, D>,
    op: Operation,
    name: &[u8],
    now: u32,
) -> Result<()> {
    e.perform_at(a, Action::Begin(op), now)?;
    type_text(e, name);
    let submit = e.input(Key::Enter);
    assert_eq!(submit, Action::Submit);
    e.perform_at(a, submit, now)
}
fn bytes<D: Device>(a: &mut Access<'_, '_, '_, D>, path: &[u8]) -> Result<Vec<u8>> {
    let len = a.metadata(path)?.size as usize;
    let mut out = vec![0; len];
    assert_eq!(a.read(path, 0, &mut out)?, len);
    Ok(out)
}
pub fn run<D: Device>(
    a: &mut Access<'_, '_, '_, D>,
    uid: u32,
    now: u32,
    readonly: bool,
) -> Result<()> {
    let home = format!("home/{uid}");
    let path = |name: &str| format!("{home}/{name}").into_bytes();
    let mut e = Explorer::new(uid)?;
    e.load(a)?;
    if readonly {
        for (op, name) in [
            (Operation::CreateFile, b"New.txt" as &[u8]),
            (Operation::CreateFolder, b"NewFolder"),
            (Operation::Rename, b"Renamed.txt"),
            (Operation::Copy, b"Copy.txt"),
            (Operation::Delete, b"DELETE"),
        ] {
            select(&mut e, a, b"welcome.txt")?;
            operation(&mut e, a, op, name, now)?;
            assert!(!e.operation_completed());
            e.perform(a, Action::Cancel)?;
            assert!(a.metadata(&path("New.txt")).is_err());
            assert!(a.metadata(&path("Copy.txt")).is_err());
            assert_eq!(
                bytes(a, &path("welcome.txt"))?,
                format!("Private welcome for user {uid}.\n").as_bytes()
            );
        }
        return Ok(());
    }
    // Cancel and invalid names cannot create anything or escape home.
    e.perform_at(a, Action::Begin(Operation::CreateFile), now)?;
    type_text(&mut e, b"Cancelled.txt");
    assert_eq!(e.input(Key::Escape), Action::Cancel);
    e.perform(a, Action::Cancel)?;
    assert!(a.metadata(&path("Cancelled.txt")).is_err());
    for name in [
        b"../outside" as &[u8],
        b".",
        b"..",
        b"a/b",
        b"a\\b",
        b" x",
        b"x ",
        b"",
    ] {
        operation(&mut e, a, Operation::CreateFile, name, now)?;
        assert!(!e.operation_completed());
        e.perform(a, Action::Cancel)?;
    }
    operation(&mut e, a, Operation::CreateFile, b"New.txt", now)?;
    assert!(e.operation_completed());
    let m = a.metadata(&path("New.txt"))?;
    assert_eq!((m.uid, m.gid, m.mode & 0o777, m.size), (uid, uid, 0o600, 0));
    operation(&mut e, a, Operation::CreateFolder, b"NewFolder", now)?;
    assert!(e.operation_completed());
    let m = a.metadata(&path("NewFolder"))?;
    assert!(m.directory);
    assert_eq!(m.mode & 0o777, 0o700);
    select(&mut e, a, b"New.txt")?;
    operation(&mut e, a, Operation::Rename, b"Renamed.txt", now)?;
    assert!(e.operation_completed());
    assert!(a.metadata(&path("New.txt")).is_err());
    select(&mut e, a, b"Renamed.txt")?;
    operation(&mut e, a, Operation::Rename, b"welcome.txt", now)?;
    assert!(!e.operation_completed());
    assert!(a.metadata(&path("Renamed.txt")).is_ok());
    e.perform(a, Action::Cancel)?;
    for (source, dest) in [
        ("welcome.txt", "Copy.txt"),
        ("binary.bin", "BinaryCopy.bin"),
        ("max.bin", "MaxCopy.bin"),
    ] {
        select(&mut e, a, source.as_bytes())?;
        operation(&mut e, a, Operation::Copy, dest.as_bytes(), now)?;
        assert!(e.operation_completed());
        assert_eq!(bytes(a, &path(source))?, bytes(a, &path(dest))?);
        let m = a.metadata(&path(dest))?;
        assert_eq!((m.uid, m.gid, m.mode & 0o777), (uid, uid, 0o600));
    }
    // Staging collisions and the reserved destination are never overwritten.
    a.create(&path(".sysvoid-copy.part"), false, 0o600, now)?;
    a.write_at(&path(".sysvoid-copy.part"), 0, b"old partial", now)?;
    select(&mut e, a, b"welcome.txt")?;
    operation(&mut e, a, Operation::Copy, b"BlockedCopy.txt", now)?;
    assert!(!e.operation_completed());
    assert_eq!(bytes(a, &path(".sysvoid-copy.part"))?, b"old partial");
    assert!(a.metadata(&path("BlockedCopy.txt")).is_err());
    e.perform(a, Action::Cancel)?;
    a.remove(&path(".sysvoid-copy.part"), now)?;
    select(&mut e, a, b"welcome.txt")?;
    operation(&mut e, a, Operation::Copy, b".sysvoid-copy.part", now)?;
    assert!(!e.operation_completed());
    assert!(a.metadata(&path(".sysvoid-copy.part")).is_err());
    e.perform(a, Action::Cancel)?;
    // Empty folders can be renamed as well as files.
    select(&mut e, a, b"NewFolder")?;
    operation(&mut e, a, Operation::Rename, b"OtherFolder", now)?;
    assert!(e.operation_completed());
    select(&mut e, a, b"OtherFolder")?;
    operation(&mut e, a, Operation::Rename, b"NewFolder", now)?;
    assert!(e.operation_completed());
    // Copy cannot overwrite or disclose unreadable contents; large/directory
    // copies are rejected before any destination is created.
    for (source, dest) in [
        ("welcome.txt", "Copy.txt"),
        ("Denied.txt", "DeniedCopy.txt"),
        ("large.bin", "LargeCopy.bin"),
    ] {
        select(&mut e, a, source.as_bytes())?;
        operation(&mut e, a, Operation::Copy, dest.as_bytes(), now)?;
        assert!(!e.operation_completed());
        if dest != "Copy.txt" {
            assert!(a.metadata(&path(dest)).is_err());
        }
        e.perform(a, Action::Cancel)?;
    }
    select(&mut e, a, b"Documents")?;
    e.perform_at(a, Action::Begin(Operation::Copy), now)?;
    assert_eq!(e.input(Key::Enter), Action::Open(0)); // no dialog was opened
    e.perform_at(a, Action::Begin(Operation::Delete), now)?;
    type_text(&mut e, b"DELETE");
    e.perform_at(a, Action::Submit, now)?;
    assert!(!e.operation_completed());
    assert!(a.metadata(&path("Documents/readme.txt")).is_ok());
    e.perform(a, Action::Cancel)?;
    select(&mut e, a, b"Renamed.txt")?;
    operation(&mut e, a, Operation::Delete, b"delete", now)?;
    assert!(!e.operation_completed());
    assert!(a.metadata(&path("Renamed.txt")).is_ok());
    // A namespace change while confirming invalidates the whole dialog.
    type_text(&mut e, b"DELETE");
    a.create(&path("external.txt"), false, 0o600, now)?;
    e.perform_at(a, Action::Submit, now)?;
    assert!(!e.operation_completed());
    assert!(a.metadata(&path("Renamed.txt")).is_ok());
    for name in [
        "Renamed.txt",
        "NewFolder",
        "Copy.txt",
        "BinaryCopy.bin",
        "MaxCopy.bin",
        "external.txt",
    ] {
        select(&mut e, a, name.as_bytes())?;
        operation(&mut e, a, Operation::Delete, b"DELETE", now)?;
        assert!(e.operation_completed());
        assert!(a.metadata(&path(name)).is_err());
    }
    select(&mut e, a, b"Locked")?;
    let open = e.input(Key::Enter);
    e.perform(a, open)?;
    assert_eq!(e.mode, Mode::Directory);
    operation(&mut e, a, Operation::CreateFile, b"DeniedNew.txt", now)?;
    assert!(e.denied());
    assert!(a.metadata(&path("Locked/DeniedNew.txt")).is_err());
    e.perform(a, Action::Cancel)?;
    assert_eq!(
        bytes(a, &path("welcome.txt"))?,
        format!("Private welcome for user {uid}.\n").as_bytes()
    );
    Ok(())
}

pub fn copy_for_fault<D: Device>(a: &mut Access<'_, '_, '_, D>, now: u32) -> Result<()> {
    let mut e = Explorer::new(1000)?;
    e.load(a)?;
    select(&mut e, a, b"max.bin")?;
    operation(&mut e, a, Operation::Copy, b"Interrupted.bin", now)
}
