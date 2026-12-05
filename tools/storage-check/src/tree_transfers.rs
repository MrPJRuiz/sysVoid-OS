use crate::{
    Result,
    access::Access,
    cross_folder::folder,
    explorer::{Action, Explorer, Operation},
    explorer_checks::{bytes, select, type_text},
    ext4::write::Device,
};
fn prepare<D: Device>(
    e: &mut Explorer,
    a: &mut Access<'_, '_, '_, D>,
    source: &[u8],
    op: Operation,
    now: u32,
) -> Result<()> {
    select(e, a, source)?;
    e.perform_at(a, Action::Begin(op), now)?;
    folder(e, a, b"Documents")
}
fn unchanged<D: Device>(a: &mut Access<'_, '_, '_, D>, home: &str) -> Result<()> {
    for (suffix, size) in [
        ("note.txt", 31),
        ("Nested/data.bin", 8209),
        ("Nested/empty", 0),
    ] {
        assert_eq!(
            a.metadata(format!("{home}/Tree/{suffix}").as_bytes())?.size,
            size
        );
    }
    assert!(
        a.metadata(format!("{home}/Tree/EmptyDir").as_bytes())?
            .directory
    );
    Ok(())
}
pub fn run<D: Device>(
    a: &mut Access<'_, '_, '_, D>,
    uid: u32,
    now: u32,
    readonly: bool,
) -> Result<()> {
    let home = format!("home/{uid}");
    let path = |n: &str| format!("{home}/{n}").into_bytes();
    let mut e = Explorer::new(uid)?;
    e.load(a)?;
    for op in [Operation::Copy, Operation::Move] {
        prepare(&mut e, a, b"Tree", op, now)?;
        if readonly {
            e.perform_at(a, Action::Submit, now)?;
            assert!(!e.operation_completed());
            e.perform(a, Action::Cancel)?;
        } else {
            e.perform(a, Action::Cancel)?;
        }
        unchanged(a, &home)?;
        assert!(a.metadata(&path("Documents/Tree")).is_err());
        // Deepening this valid source tree would exceed the path-component limit.
        prepare(&mut e, a, b"Deep", op, now)?;
        e.perform_at(a, Action::Submit, now)?;
        assert!(!e.operation_completed());
        assert!(a.metadata(&path("Deep")).is_ok());
        assert!(a.metadata(&path("Documents/Deep")).is_err());
        assert!(a.metadata(&path("Documents/.sysvoid-copy.part")).is_err());
        e.perform(a, Action::Cancel)?;
        // A source cannot be copied or moved into its own subtree.
        select(&mut e, a, b"Tree")?;
        e.perform_at(a, Action::Begin(op), now)?;
        folder(&mut e, a, b"Tree")?;
        folder(&mut e, a, b"Nested")?;
        e.perform_at(a, Action::Submit, now)?;
        assert!(!e.operation_completed());
        assert!(a.metadata(&path("Tree/Nested/Tree")).is_err());
        e.perform(a, Action::Cancel)?;
    }
    if readonly {
        return Ok(());
    }
    // Preflight must discover a denied child before creating any destination.
    prepare(&mut e, a, b"Unreadable", Operation::Copy, now)?;
    e.perform_at(a, Action::Submit, now)?;
    assert!(e.denied());
    assert!(a.metadata(&path("Documents/Unreadable")).is_err());
    assert!(a.metadata(&path("Documents/.sysvoid-copy.part")).is_err());
    e.perform(a, Action::Cancel)?;
    // Cancel while scanning, after mkdir, after bytes, and before publication.
    for cancel in 0..4 {
        prepare(&mut e, a, b"Tree", Operation::Copy, now)?;
        let mut seen_copy = false;
        e.perform_with_progress(a, Action::Submit, now, |p| {
            if p.cancelling {
                return Ok(true);
            }
            if !p.scanning {
                seen_copy = true;
            }
            Ok(match cancel {
                0 => !p.scanning || p.items == 0,
                1 => p.scanning || p.items == 0,
                2 => p.scanning || p.completed == 0,
                _ => p.scanning || p.items < p.total_items,
            })
        })?;
        assert!(e.operation_cancelled());
        assert!(!e.dialog_open());
        assert_eq!(seen_copy, cancel != 0);
        assert!(a.metadata(&path("Documents/Tree")).is_err());
        assert!(a.metadata(&path("Documents/.sysvoid-copy.part")).is_err());
        unchanged(a, &home)?;
    }
    prepare(&mut e, a, b"Tree", Operation::Copy, now)?;
    let mut previous_bytes = 0;
    let mut previous_items = 0;
    let mut scanning = false;
    e.perform_with_progress(a, Action::Submit, now, |p| {
        if p.scanning {
            scanning = true;
            return Ok(true);
        }
        assert!(!p.cancelling);
        assert!(p.completed >= previous_bytes && p.items >= previous_items);
        previous_bytes = p.completed;
        previous_items = p.items;
        assert!(p.completed <= p.total && p.items <= p.total_items);
        Ok(true)
    })?;
    assert!(e.operation_completed() && scanning);
    assert_eq!(previous_bytes, 8240);
    assert_eq!(previous_items, 6);
    for suffix in ["note.txt", "Nested/data.bin", "Nested/empty"] {
        assert_eq!(
            bytes(a, &path(&format!("Tree/{suffix}")))?,
            bytes(a, &path(&format!("Documents/Tree/{suffix}")))?
        );
        let m = a.metadata(&path(&format!("Documents/Tree/{suffix}")))?;
        assert_eq!((m.uid, m.mode & 0o777), (uid, 0o600));
    }
    assert!(a.metadata(&path("Documents/Tree/EmptyDir"))?.directory);
    assert_eq!(a.metadata(&path("Documents/Tree"))?.mode & 0o777, 0o700);
    // Collision preserves both independent trees.
    prepare(&mut e, a, b"Tree", Operation::Move, now)?;
    e.perform_at(a, Action::Submit, now)?;
    assert!(!e.operation_completed());
    e.perform(a, Action::Cancel)?;
    // Relocate the original directory to Downloads under a new basename.
    select(&mut e, a, b"Tree")?;
    e.perform_at(a, Action::Begin(Operation::Move), now)?;
    folder(&mut e, a, b"Downloads")?;
    type_text(&mut e, b"MovedTree");
    e.perform_with_progress(a, Action::Submit, now, |p| {
        assert!(p.scanning);
        Ok(true)
    })?;
    assert!(e.operation_completed());
    assert!(a.metadata(&path("Tree")).is_err());
    for suffix in ["note.txt", "Nested/data.bin", "Nested/empty"] {
        assert_eq!(
            bytes(a, &path(&format!("Downloads/MovedTree/{suffix}")))?,
            bytes(a, &path(&format!("Documents/Tree/{suffix}")))?
        );
    }
    Ok(())
}
pub fn fault<D: Device>(a: &mut Access<'_, '_, '_, D>, operation: &str, now: u32) -> Result<()> {
    let mut e = Explorer::new(1000)?;
    e.load(a)?;
    let op = if operation == "tree-move-fault" {
        Operation::Move
    } else {
        Operation::Copy
    };
    prepare(&mut e, a, b"Tree", op, now)?;
    e.perform_with_progress(a, Action::Submit, now, |p| {
        Ok(operation != "tree-cancel-fault" || p.scanning || p.cancelling || p.completed == 0)
    })
}
