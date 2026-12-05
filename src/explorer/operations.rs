//! Bounded same-directory mutations. Existing names are never replaced.
use super::*;

const COPY_CHUNK: usize = 4096;
const COPY_STAGE: &[u8] = b".sysvoid-copy.part";
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Operation {
    CreateFile,
    CreateFolder,
    Rename,
    Copy,
    Delete,
    Restore,
}
pub(super) struct Dialog {
    operation: Operation,
    source: Entry,
    name: [u8; 255],
    len: usize,
}
impl Drop for Dialog {
    fn drop(&mut self) {
        self.source.name.zeroize();
        self.name.zeroize();
    }
}
pub(super) fn valid_name(name: &[u8]) -> bool {
    !name.is_empty()
        && name.len() <= 255
        && name != b"."
        && name != b".."
        && name != b".recycle"
        && name.first() != Some(&b' ')
        && name.last() != Some(&b' ')
        && name
            .iter()
            .all(|b| matches!(b, 32..=126) && !matches!(b, b'/' | b'\\'))
}
fn child(parent: &[u8], name: &[u8], out: &mut [u8; 1024]) -> Option<usize> {
    if !valid_name(name)
        || parent.len() + 1 + name.len() > out.len()
        || parent.iter().filter(|&&b| b == b'/').count() >= 15
    {
        return None;
    }
    let end = parent.len() + 1 + name.len();
    out[..parent.len()].copy_from_slice(parent);
    out[parent.len()] = b'/';
    out[parent.len() + 1..end].copy_from_slice(name);
    Some(end)
}
impl Explorer {
    pub(super) fn begin(&mut self, operation: Operation) -> Result<()> {
        if self.mode != Mode::Directory || self.dialog.is_some() {
            self.message = Message::UnsupportedOperation;
            return Ok(());
        }
        if self.bin && !matches!(operation, Operation::Delete | Operation::Restore)
            || !self.bin && operation == Operation::Restore
        {
            self.message = Message::UnsupportedOperation;
            return Ok(());
        }
        let source = if matches!(operation, Operation::CreateFile | Operation::CreateFolder) {
            Entry::EMPTY
        } else {
            if self.selected >= self.count {
                self.message = Message::UnsupportedOperation;
                return Ok(());
            }
            let source = self.rows[self.selected];
            if !(matches!(source.kind, 1 | 2) || self.bin && source.kind == 0)
                || !valid_name(&source.name[..source.len])
                || operation == Operation::Copy
                    && (source.kind != 1 || &source.name[..source.len] == COPY_STAGE)
            {
                self.message = Message::UnsupportedOperation;
                return Ok(());
            }
            source
        };
        self.clear_preview();
        self.message = Message::None;
        self.dialog = Some(Dialog {
            operation,
            source,
            name: [0; 255],
            len: 0,
        });
        Ok(())
    }
    pub(super) fn dialog_input(&mut self, key: Key) -> Action {
        let dialog = self.dialog.as_mut().unwrap();
        match key {
            Key::Escape => Action::Cancel,
            Key::Enter => Action::Submit,
            Key::Text(_) | Key::Backspace | Key::Clear if dialog.operation == Operation::Delete => {
                Action::None
            }
            Key::Text(b) if (32..=126).contains(&b) => {
                if dialog.len < dialog.name.len() {
                    dialog.name[dialog.len] = b;
                    dialog.len += 1;
                    self.message = Message::None;
                } else {
                    self.message = Message::Limit;
                }
                Action::Redraw
            }
            Key::Backspace => {
                if dialog.len > 0 {
                    dialog.len -= 1;
                    dialog.name[dialog.len] = 0;
                }
                self.message = Message::None;
                Action::Redraw
            }
            Key::Clear => {
                dialog.name.zeroize();
                dialog.len = 0;
                self.message = Message::None;
                Action::Redraw
            }
            _ => Action::None,
        }
    }
    fn mutation_error(&mut self, error: &'static [u8]) -> Result<()> {
        self.clear_preview();
        self.message = match error {
            b"filesystem mount is read-only" => Message::ReadOnly,
            b"file already exists" => Message::Exists,
            b"directory is not empty" => Message::NotEmpty,
            // All other errors, including allocation and I/O failures, propagate:
            // a multi-transaction copy may have created an incomplete staging file.
            _ => return self.ordinary_error(error),
        };
        Ok(())
    }
    pub(super) fn submit<D: Device>(
        &mut self,
        access: &mut Access<'_, '_, '_, D>,
        now: u32,
        progress: &mut impl FnMut(CopyProgress) -> Result<bool>,
    ) -> Result<()> {
        let Some(dialog) = self.dialog.as_ref() else {
            return Ok(());
        };
        let operation = dialog.operation;
        let mut source = zeroize::Zeroizing::new([0; 1024]);
        let mut target = zeroize::Zeroizing::new([0; 1024]);
        let source_len = if dialog.source.len > 0 {
            match child(
                &self.path[..self.len],
                &dialog.source.name[..dialog.source.len],
                &mut source,
            ) {
                Some(n) => n,
                None => {
                    self.message = Message::Limit;
                    return Ok(());
                }
            }
        } else {
            0
        };
        if matches!(operation, Operation::Delete | Operation::Restore) {
            let entry = dialog.source;
            self.message = Message::None;
            let result = if self.bin {
                self.bin_operation(access, entry, operation == Operation::Restore, now)
            } else {
                self.recycle(access, entry, now)
            };
            if let Err(e) = result {
                return self.mutation_error(e);
            }
            if self.message != Message::None {
                return Ok(());
            }
            self.dialog = None;
            self.reset_pages();
            self.load(access)?;
            self.message = Message::Done;
            return Ok(());
        }
        let target_len = if operation == Operation::Delete {
            0
        } else {
            if !valid_name(&dialog.name[..dialog.len])
                || operation == Operation::Copy && &dialog.name[..dialog.len] == COPY_STAGE
            {
                self.message = Message::InvalidName;
                return Ok(());
            }
            match child(
                &self.path[..self.len],
                &dialog.name[..dialog.len],
                &mut target,
            ) {
                Some(n) => n,
                None => {
                    self.message = Message::Limit;
                    return Ok(());
                }
            }
        };
        // No task runs during this exclusive authority borrow. Validate destination
        // absence before any write; rename's underlying replacement capability is
        // deliberately unavailable from this UI.
        if target_len != 0 {
            match access.metadata(&target[..target_len]) {
                Ok(_) => {
                    self.message = Message::Exists;
                    return Ok(());
                }
                Err(b"ext4 path entry is missing") => {}
                Err(e) => return self.mutation_error(e),
            }
        }
        self.message = Message::None;
        let result = match operation {
            Operation::CreateFile | Operation::CreateFolder => access.create(
                &target[..target_len],
                operation == Operation::CreateFolder,
                if operation == Operation::CreateFolder {
                    0o700
                } else {
                    0o600
                },
                now,
            ),
            Operation::Rename => access.rename(&source[..source_len], &target[..target_len], now),
            Operation::Delete | Operation::Restore => unreachable!(),
            Operation::Copy => {
                let mut stage = zeroize::Zeroizing::new([0; 1024]);
                let Some(stage_len) = child(&self.path[..self.len], COPY_STAGE, &mut stage) else {
                    self.message = Message::Limit;
                    return Ok(());
                };
                match access.metadata(&stage[..stage_len]) {
                    Ok(_) => {
                        self.message = Message::CopyPending;
                        return Ok(());
                    }
                    Err(b"ext4 path entry is missing") => {}
                    Err(e) => return self.mutation_error(e),
                }
                let metadata = match access.metadata(&source[..source_len]) {
                    Ok(m) => m,
                    Err(e) => return self.mutation_error(e),
                };
                if metadata.directory {
                    self.message = Message::UnsupportedOperation;
                    return Ok(());
                }
                if !progress(CopyProgress::new(0, metadata.size))? {
                    return self.cancel_copy(access, None, now);
                }
                // Memory use is fixed regardless of file size. Read the first
                // chunk before creating staging so ordinary read denials leave no
                // artifact. Once staging exists every read/write failure is fatal.
                let mut data = zeroize::Zeroizing::new([0; COPY_CHUNK]);
                let mut offset = 0u64;
                let mut count = metadata.size.min(COPY_CHUNK as u64) as usize;
                let read = match access.read(&source[..source_len], offset, &mut data[..count]) {
                    Ok(n) => n,
                    Err(e) => return self.mutation_error(e),
                };
                if read != count {
                    return Err(b"explorer copy source read was incomplete");
                }
                if let Err(e) = access.create(&stage[..stage_len], false, 0o600, now) {
                    return self.mutation_error(e);
                }
                while offset < metadata.size {
                    let written =
                        access.write_at(&stage[..stage_len], offset, &data[..count], now)?;
                    if written != count {
                        return Err(b"explorer copy destination write was incomplete");
                    }
                    offset += count as u64;
                    if !progress(CopyProgress::new(offset, metadata.size))? {
                        progress(CopyProgress {
                            completed: offset,
                            total: metadata.size,
                            cancelling: true,
                        })?;
                        return self.cancel_copy(access, Some(&stage[..stage_len]), now);
                    }
                    count = (metadata.size - offset).min(COPY_CHUNK as u64) as usize;
                    if count != 0 {
                        data.zeroize();
                        if access.read(&source[..source_len], offset, &mut data[..count])? != count
                        {
                            return Err(b"explorer copy source read was incomplete");
                        }
                    }
                }
                // Publish the final name only after all bytes are durable. A power
                // loss may leave a private, explicitly named partial staging file.
                access.rename(&stage[..stage_len], &target[..target_len], now)?;
                Ok(())
            }
        };
        if let Err(e) = result {
            return self.mutation_error(e);
        }
        self.dialog = None;
        self.reset_pages();
        self.load(access)?;
        self.message = Message::Done;
        Ok(())
    }
    fn cancel_copy<D: Device>(
        &mut self,
        access: &mut Access<'_, '_, '_, D>,
        stage: Option<&[u8]>,
        now: u32,
    ) -> Result<()> {
        // Explicit cancellation occurs only after successful I/O, while this
        // authority still holds the exclusive mount. This is not error rollback.
        // Cleanup failure propagates and poisons the authority for recovery.
        if let Some(path) = stage {
            access.remove(path, now)?;
        }
        self.dialog = None;
        self.reset_pages();
        self.load(access)?;
        self.message = Message::CopyCancelled;
        Ok(())
    }
    pub fn operation_cancelled(&self) -> bool {
        self.message == Message::CopyCancelled
    }
    pub fn dialog_open(&self) -> bool {
        self.dialog.is_some()
    }
    pub fn operation_completed(&self) -> bool {
        self.message == Message::Done
    }
}
impl Dialog {
    pub(super) fn render(&self, c: &mut impl Canvas) {
        let title: &[u8] = match self.operation {
            Operation::CreateFile => b"CREATE EMPTY FILE",
            Operation::CreateFolder => b"CREATE FOLDER",
            Operation::Rename => b"RENAME SELECTED ITEM",
            Operation::Copy => b"COPY FILE IN THIS FOLDER",
            Operation::Delete => b"DELETE FOREVER? THIS CANNOT BE UNDONE.",
            Operation::Restore => b"RESTORE SELECTED ITEM",
        };
        text(c, 110, 330, title, 2, [197, 241, 82]);
        if self.source.origin_len != 0 {
            text(
                c,
                110,
                380,
                b"ORIGINAL LOCATION WITHIN HOME:",
                2,
                [155, 148, 170],
            );
            for (row, part) in self.source.origin[..self.source.origin_len]
                .chunks(250)
                .enumerate()
            {
                text(c, 110, 415 + row * 12, part, 1, [237, 235, 243]);
            }
        } else if self.source.len != 0 {
            text(c, 110, 380, b"SELECTED NAME:", 2, [155, 148, 170]);
            for (row, part) in self.source.display().chunks(100).enumerate() {
                text(c, 110, 415 + row * 24, part, 2, [237, 235, 243]);
            }
        }
        let prompt: &[u8] = if self.operation == Operation::Delete {
            b"PERMANENTLY REMOVE THIS ITEM? CHOOSE DELETE FOREVER OR CANCEL."
        } else {
            b"NEW NAME (ONE COMPONENT). ENTER SAVES; ESC CANCELS."
        };
        text(c, 110, 525, prompt, 2, [155, 148, 170]);
        if self.operation != Operation::Delete {
            c.rect(100, 560, 1680, 100, [31, 24, 42]);
        }
        for (row, part) in self.name[..self.len].chunks(100).enumerate() {
            text(c, 110, 575 + row * 24, part, 2, [237, 235, 243]);
        }
        let confirm: &[u8] = if self.operation == Operation::Delete {
            b"DELETE FOREVER"
        } else {
            b"CONFIRM"
        };
        for (left, label) in [(100, confirm), (390, b"CANCEL")] {
            c.rect(left, 700, 260, 44, [80, 42, 105]);
            text(c, left + 12, 715, label, 2, [237, 235, 243]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_cannot_escape_or_obscure_targets() {
        for name in [
            b"" as &[u8],
            b".",
            b"..",
            b"../x",
            b"x/y",
            b"x\\y",
            b" x",
            b"x ",
            b"x\0",
            b"x\n",
            b"\xff",
        ] {
            assert!(!valid_name(name));
        }
        assert!(valid_name(b"Document 1.txt"));
        assert!(valid_name(&[b'x'; 255]));
        assert!(!valid_name(&[b'x'; 256]));
    }
    #[test]
    fn dialog_bounds_cancel_and_pointer_selection() {
        let mut e = Explorer::new(1000).unwrap();
        e.count = 2;
        e.rows[1] = Entry {
            name: [b'x'; 255],
            len: 255,
            kind: 1,
            ..Entry::EMPTY
        };
        assert_eq!(e.input(Key::Focus(1)), Action::Redraw);
        assert_eq!(e.input(Key::Enter), Action::Open(1));
        e.begin(Operation::Rename).unwrap();
        for _ in 0..256 {
            e.input(Key::Text(b'a'));
        }
        assert_eq!(e.dialog.as_ref().unwrap().len, 255);
        e.input(Key::Backspace);
        assert_eq!(e.dialog.as_ref().unwrap().name[254], 0);
        e.input(Key::Clear);
        assert!(e.dialog.as_ref().unwrap().name.iter().all(|&b| b == 0));
        assert_eq!(e.hit(150, 235, 1920, 1080), None);
        assert_eq!(e.hit(150, 720, 1920, 1080), Some(Key::Enter));
        assert_eq!(e.hit(450, 720, 1920, 1080), Some(Key::Escape));
        assert_eq!(e.input(Key::Escape), Action::Cancel);
    }
}
