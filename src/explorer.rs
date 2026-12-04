//! Credential-bound home browser. Names never become editable absolute paths.
use crate::{
    access::Access,
    account_form::Key,
    account_screen::{Canvas, text},
    ext4::write::Device,
};
use zeroize::Zeroize;
type Result<T> = core::result::Result<T, &'static [u8]>;
#[path = "explorer/operations.rs"]
mod operations;
use operations::Dialog;
pub use operations::Operation;
const ROWS: usize = 16;
const PAGES: usize = 1024;
#[derive(Clone, Copy)]
struct Entry {
    name: [u8; 255],
    len: usize,
    kind: u8,
}
impl Entry {
    const EMPTY: Self = Self {
        name: [0; 255],
        len: 0,
        kind: 0,
    };
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Directory,
    Preview,
    Unsupported,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    None,
    Redraw,
    Close,
    Open(usize),
    Up,
    Home,
    Previous,
    Next,
    Refresh,
    Begin(Operation),
    Submit,
    Cancel,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Message {
    None,
    Denied,
    Missing,
    Changed,
    Limit,
    InvalidName,
    Exists,
    ReadOnly,
    NotEmpty,
    UnsupportedOperation,
    Confirm,
    Done,
    CopyPending,
}
pub struct Explorer {
    owner: u32,
    path: [u8; 1024],
    len: usize,
    root: usize,
    rows: [Entry; ROWS],
    count: usize,
    selected: usize,
    pages: [u64; PAGES],
    page: usize,
    next: u64,
    eof: bool,
    epoch: u64,
    data: [u8; 4096],
    data_len: usize,
    size: u64,
    pub mode: Mode,
    message: Message,
    dialog: Option<Dialog>,
}
impl Explorer {
    pub fn new(uid: u32) -> Result<Self> {
        if uid < 1000 {
            return Err(b"explorer requires a local account identity");
        }
        let mut path = [0; 1024];
        let mut home = [0; 16];
        let root = crate::storage_setup::home_path(uid, &mut home)?;
        path[..root].copy_from_slice(&home[..root]);
        Ok(Self {
            owner: uid,
            path,
            len: root,
            root,
            rows: [Entry::EMPTY; ROWS],
            count: 0,
            selected: 0,
            pages: [0; PAGES],
            page: 0,
            next: 0,
            eof: true,
            epoch: 0,
            data: [0; 4096],
            data_len: 0,
            size: 0,
            mode: Mode::Directory,
            message: Message::None,
            dialog: None,
        })
    }
    fn check_owner<D: Device>(&mut self, access: &Access<'_, '_, '_, D>) -> Result<()> {
        if access.identity().0 != self.owner {
            self.dialog = None;
            self.clear_preview();
            self.rows.fill(Entry::EMPTY);
            self.count = 0;
            self.path[self.root..self.len].zeroize();
            self.len = self.root;
            return Err(b"explorer account identity mismatch");
        }
        Ok(())
    }
    fn clear_preview(&mut self) {
        self.data.zeroize();
        self.data_len = 0;
        self.size = 0;
    }
    fn reset_pages(&mut self) {
        self.pages.fill(0);
        self.page = 0;
        self.selected = 0;
    }
    fn ordinary_error(&mut self, error: &'static [u8]) -> Result<()> {
        self.clear_preview();
        if error == b"filesystem permission denied" {
            self.message = Message::Denied;
            Ok(())
        } else if error == b"ext4 path entry is missing" {
            self.message = Message::Missing;
            Ok(())
        } else {
            Err(error)
        }
    }
    pub fn load<D: Device>(&mut self, access: &mut Access<'_, '_, '_, D>) -> Result<()> {
        self.check_owner(access)?;
        self.clear_preview();
        self.mode = Mode::Directory;
        let mut rows = [Entry::EMPTY; ROWS];
        let mut count = 0;
        let mut eof = true;
        let mut invalid = false;
        let next = access.read_dir(&self.path[..self.len], self.pages[self.page], |entry| {
            if entry.name == b"." || entry.name == b".." {
                return true;
            }
            if count == ROWS {
                eof = false;
                return false;
            }
            if entry.name.len() > 255 {
                invalid = true;
                return false;
            }
            rows[count].name[..entry.name.len()].copy_from_slice(entry.name);
            rows[count].len = entry.name.len();
            rows[count].kind = entry.file_type;
            count += 1;
            true
        });
        self.rows.fill(Entry::EMPTY);
        self.count = 0;
        self.selected = 0;
        self.eof = true;
        let next = match next {
            Ok(n) => n,
            Err(e) => return self.ordinary_error(e),
        };
        if invalid {
            return Err(b"oversized explorer directory entry");
        }
        self.rows = rows;
        self.count = count;
        self.next = next;
        self.eof = eof;
        self.epoch = access.namespace_epoch();
        self.message = Message::None;
        Ok(())
    }
    fn append(&mut self, name: &[u8]) -> bool {
        if name.is_empty()
            || name == b"."
            || name == b".."
            || name.contains(&0)
            || name.contains(&b'/')
            || self.len + 1 + name.len() > self.path.len()
            || self.path[..self.len].iter().filter(|&&b| b == b'/').count() >= 15
        {
            return false;
        }
        self.path[self.len] = b'/';
        self.len += 1;
        self.path[self.len..self.len + name.len()].copy_from_slice(name);
        self.len += name.len();
        true
    }
    fn parent(&mut self) {
        if self.len > self.root {
            let len = self.path[..self.len]
                .iter()
                .rposition(|&b| b == b'/')
                .unwrap()
                .max(self.root);
            self.path[len..self.len].zeroize();
            self.len = len;
        }
    }
    pub fn perform<D: Device>(
        &mut self,
        access: &mut Access<'_, '_, '_, D>,
        action: Action,
    ) -> Result<()> {
        self.perform_at(access, action, 0)
    }
    pub fn perform_at<D: Device>(
        &mut self,
        access: &mut Access<'_, '_, '_, D>,
        action: Action,
        now: u32,
    ) -> Result<()> {
        self.check_owner(access)?;
        if action == Action::Cancel {
            self.dialog = None;
            self.message = Message::None;
            return Ok(());
        }
        if self.epoch != 0 && self.epoch != access.namespace_epoch() {
            if self.mode != Mode::Directory {
                self.parent();
            }
            self.dialog = None;
            self.reset_pages();
            self.load(access)?;
            self.message = Message::Changed;
            return Ok(());
        }
        match action {
            Action::Begin(operation) => return self.begin(operation),
            Action::Submit => return self.submit(access, now),
            _ if self.dialog.is_some() => return Ok(()),
            _ => {}
        }
        match action {
            Action::Open(index) if index < self.count && self.mode == Mode::Directory => {
                let entry = self.rows[index];
                let old = self.len;
                if !self.append(&entry.name[..entry.len]) {
                    self.message = Message::Limit;
                    return Ok(());
                }
                if entry.kind == 2 {
                    self.reset_pages();
                    if let Err(e) = self.load(access) {
                        self.path[old..self.len].zeroize();
                        self.len = old;
                        return Err(e);
                    }
                    if self.message != Message::None {
                        self.path[old..self.len].zeroize();
                        self.len = old;
                    }
                    return Ok(());
                }
                self.clear_preview();
                self.mode = Mode::Unsupported;
                if entry.kind != 1 {
                    self.message = Message::None;
                    return Ok(());
                }
                let metadata = match access.metadata(&self.path[..self.len]) {
                    Ok(m) => m,
                    Err(e) => {
                        self.parent();
                        self.mode = Mode::Directory;
                        return self.ordinary_error(e);
                    }
                };
                if metadata.directory {
                    self.parent();
                    self.reset_pages();
                    self.load(access)?;
                    self.message = Message::Changed;
                    return Ok(());
                }
                let mut bytes = zeroize::Zeroizing::new([0; 4096]);
                let count = match access.read(&self.path[..self.len], 0, &mut bytes[..]) {
                    Ok(n) => n,
                    Err(e) => {
                        self.parent();
                        self.mode = Mode::Directory;
                        return self.ordinary_error(e);
                    }
                };
                if bytes[..count]
                    .iter()
                    .all(|b| matches!(b, 9 | 10 | 13 | 32..=126))
                {
                    self.data[..count].copy_from_slice(&bytes[..count]);
                    self.data_len = count;
                    self.size = metadata.size;
                    self.mode = Mode::Preview;
                }
                self.message = Message::None;
            }
            Action::Up => {
                self.parent();
                self.reset_pages();
                self.load(access)?;
            }
            Action::Home => {
                self.path[self.root..self.len].zeroize();
                self.len = self.root;
                self.reset_pages();
                self.load(access)?;
            }
            Action::Refresh => {
                if self.mode != Mode::Directory {
                    self.parent();
                }
                self.reset_pages();
                self.load(access)?;
            }
            Action::Next if self.mode == Mode::Directory && !self.eof => {
                if self.page + 1 == PAGES {
                    self.message = Message::Limit;
                } else {
                    self.page += 1;
                    self.pages[self.page] = self.next;
                    self.load(access)?;
                }
            }
            Action::Previous if self.mode == Mode::Directory && self.page > 0 => {
                self.page -= 1;
                self.load(access)?;
            }
            _ => {}
        }
        Ok(())
    }
    pub fn input(&mut self, key: Key) -> Action {
        if self.dialog.is_some() {
            return self.dialog_input(key);
        }
        match key {
            Key::Text(b'f') => Action::Begin(Operation::CreateFile),
            Key::Text(b'n') => Action::Begin(Operation::CreateFolder),
            Key::Text(b'm') => Action::Begin(Operation::Rename),
            Key::Text(b'c') => Action::Begin(Operation::Copy),
            Key::Text(b'd') => Action::Begin(Operation::Delete),
            Key::Escape => Action::Close,
            Key::Home => Action::Home,
            Key::Backspace => Action::Up,
            Key::PageDown => Action::Next,
            Key::PageUp => Action::Previous,
            Key::Text(b'r') => Action::Refresh,
            Key::Enter if self.count > 0 && self.mode == Mode::Directory => {
                Action::Open(self.selected)
            }
            Key::Focus(index) if index < self.count && self.mode == Mode::Directory => {
                self.selected = index;
                Action::Redraw
            }
            Key::Down | Key::Tab(false) if self.count > 0 => {
                self.selected = (self.selected + 1) % self.count;
                Action::Redraw
            }
            Key::Up | Key::Tab(true) if self.count > 0 => {
                self.selected = (self.selected + self.count - 1) % self.count;
                Action::Redraw
            }
            _ => Action::None,
        }
    }
    pub fn hit(&self, x: usize, y: usize, w: usize, h: usize) -> Option<Key> {
        if w < 1920 || h < 1080 {
            return None;
        }
        if self.dialog.is_some() {
            return if (700..744).contains(&y) {
                if (100..360).contains(&x) {
                    Some(Key::Enter)
                } else if (390..650).contains(&x) {
                    Some(Key::Escape)
                } else {
                    None
                }
            } else {
                None
            };
        }
        if (270..302).contains(&y) {
            for (left, key) in [
                (100, b'f'),
                (390, b'n'),
                (680, b'm'),
                (970, b'c'),
                (1260, b'd'),
            ] {
                if (left..left + 260).contains(&x) {
                    return Some(Key::Text(key));
                }
            }
        }
        if (215..259).contains(&y) {
            for (left, key) in [
                (100, Key::Home),
                (260, Key::Backspace),
                (420, Key::PageUp),
                (580, Key::PageDown),
                (740, Key::Enter),
                (1620, Key::Escape),
            ] {
                if (left..left + 140).contains(&x) {
                    return Some(key);
                }
            }
        }
        if self.mode == Mode::Directory && (100..1780).contains(&x) && (310..790).contains(&y) {
            let index = (y - 310) / 30;
            if index < self.count {
                return Some(Key::Focus(index));
            }
        }
        None
    }
    pub fn render(&self, c: &mut impl Canvas) {
        let (w, h) = c.size();
        if w < 1920 || h < 1080 {
            return;
        }
        c.rect(60, 90, 1800, 850, [44, 29, 58]);
        c.rect(62, 92, 1796, 846, [16, 14, 23]);
        text(c, 100, 125, b"FILE EXPLORER", 3, [237, 235, 243]);
        text(c, 100, 176, b"HOME", 2, [197, 241, 82]);
        text(
            c,
            160,
            176,
            &self.path[self.root..self.len.min(self.root + 120)],
            2,
            [155, 148, 170],
        );
        for (left, label) in [
            (100, b"HOME" as &[u8]),
            (260, b"UP"),
            (420, b"PREVIOUS"),
            (580, b"NEXT"),
            (740, b"OPEN"),
            (1620, b"CLOSE"),
        ] {
            c.rect(left, 215, 140, 44, [80, 42, 105]);
            text(c, left + 12, 230, label, 2, [237, 235, 243]);
        }
        for (left, label) in [
            (100, b"NEW FILE [F]" as &[u8]),
            (390, b"NEW FOLDER [N]"),
            (680, b"RENAME [M]"),
            (970, b"COPY [C]"),
            (1260, b"DELETE [D]"),
        ] {
            c.rect(left, 270, 260, 32, [50, 30, 65]);
            text(c, left + 12, 279, label, 2, [237, 235, 243]);
        }
        if let Some(dialog) = self.dialog.as_ref() {
            dialog.render(c);
        } else if self.mode == Mode::Directory {
            for (i, entry) in self.rows[..self.count].iter().enumerate() {
                let y = 310 + i * 30;
                if i == self.selected {
                    c.rect(100, y - 4, 1680, 28, [70, 38, 90]);
                }
                text(
                    c,
                    112,
                    y,
                    &entry.name[..entry.len.min(100)],
                    2,
                    [237, 235, 243],
                );
                text(
                    c,
                    1450,
                    y,
                    if entry.kind == 2 {
                        b"FOLDER"
                    } else if entry.kind == 1 {
                        b"FILE"
                    } else {
                        b"OTHER"
                    },
                    2,
                    [155, 148, 170],
                );
            }
            if self.count == 0 {
                text(
                    c,
                    110,
                    320,
                    if matches!(self.message, Message::Denied | Message::Missing) {
                        b"FOLDER CONTENTS ARE UNAVAILABLE."
                    } else {
                        b"THIS FOLDER IS EMPTY."
                    },
                    2,
                    [155, 148, 170],
                );
            }
        } else if self.mode == Mode::Preview {
            let (mut col, mut row) = (0, 0);
            for &b in self.preview_bytes() {
                if row >= 24 {
                    break;
                }
                match b {
                    b'\r' => {}
                    b'\n' => {
                        row += 1;
                        col = 0;
                    }
                    b'\t' => {
                        col = (col + 4).min(120);
                    }
                    _ => {
                        if col >= 120 {
                            row += 1;
                            col = 0;
                        }
                        if row < 24 {
                            text(c, 110 + col * 12, 300 + row * 22, &[b], 2, [237, 235, 243]);
                            col += 1;
                        }
                    }
                }
            }
        } else {
            text(
                c,
                110,
                320,
                b"BINARY OR UNSUPPORTED TEXT. PREVIEW NOT SHOWN.",
                2,
                [155, 148, 170],
            );
        }
        text(
            c,
            100,
            875,
            match self.message {
                Message::Denied => b"ACCESS DENIED FOR THIS ACCOUNT.",
                Message::Missing => b"THIS ITEM IS NO LONGER AVAILABLE.",
                Message::Changed => b"FOLDER CHANGED. THE LIST WAS REFRESHED.",
                Message::Limit => b"THIS PATH OR PAGE EXCEEDS THE CURRENT FORMAT LIMIT.",
                Message::InvalidName => {
                    b"USE ONE PRINTABLE NAME, NO SLASHES, . OR .., OR EDGE SPACES."
                }
                Message::Exists => b"THAT NAME ALREADY EXISTS. NO FILE WAS OVERWRITTEN.",
                Message::ReadOnly => b"THIS FILESYSTEM IS READ-ONLY.",
                Message::NotEmpty => b"ONLY EMPTY FOLDERS CAN BE DELETED.",
                Message::UnsupportedOperation => {
                    b"SELECT A REGULAR FILE OR FOLDER. COPY LIMIT: 64 KIB; NO FOLDERS."
                }
                Message::Confirm => b"TYPE DELETE TO CONFIRM PERMANENT REMOVAL.",
                Message::Done => b"OPERATION COMPLETED.",
                Message::CopyPending => {
                    b"REMOVE OR RENAME THE EXISTING .sysvoid-copy.part BEFORE COPYING."
                }
                Message::None => {
                    if self.mode == Mode::Preview {
                        if self.size > self.data_len as u64 {
                            b"READ-ONLY PREVIEW. FIRST 4096 BYTES; MORE CONTENT EXISTS."
                        } else {
                            b"READ-ONLY PREVIEW. UP TO 4096 BYTES / 24 LINES."
                        }
                    } else {
                        b"CLICK OR ARROWS SELECT. OPEN OR ENTER OPENS. ESC CLOSES."
                    }
                }
            },
            2,
            [197, 241, 82],
        );
    }
    pub fn preview_bytes(&self) -> &[u8] {
        &self.data[..self.data_len]
    }
    pub fn denied(&self) -> bool {
        self.message == Message::Denied
    }
    #[cfg(not(target_os = "uefi"))]
    pub fn entry_name(&self, index: usize) -> Option<&[u8]> {
        self.rows
            .get(index)
            .filter(|_| index < self.count)
            .map(|e| &e.name[..e.len])
    }
    #[cfg(not(target_os = "uefi"))]
    pub fn row_count(&self) -> usize {
        self.count
    }
}
impl Drop for Explorer {
    fn drop(&mut self) {
        self.clear_preview();
        self.path.zeroize();
        for row in &mut self.rows {
            row.name.zeroize();
        }
        self.pages.zeroize();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roots_and_path_escape_are_bounded() {
        assert!(Explorer::new(0).is_err());
        let mut e = Explorer::new(1001).unwrap();
        let root = e.len;
        assert!(!e.append(b".."));
        assert!(!e.append(b"/etc"));
        assert!(!e.append(b"a/b"));
        assert!(!e.append(b"a\0b"));
        e.parent();
        assert_eq!(e.len, root);
        assert!(e.append(b"Documents"));
        e.parent();
        assert_eq!(e.len, root);
        assert_eq!(&e.path[..root], b"home/1001");
    }
    #[test]
    fn closed_or_preview_navigation_does_not_open_stale_rows() {
        let mut e = Explorer::new(1000).unwrap();
        assert_eq!(e.input(Key::Enter), Action::None);
        assert_eq!(e.input(Key::Escape), Action::Close);
        e.mode = Mode::Preview;
        assert_eq!(e.input(Key::Focus(0)), Action::None);
    }
}

#[cfg(test)]
mod privacy_tests {
    use super::*;
    #[test]
    fn errors_remove_old_preview_even_on_fatal_io() {
        let mut e = Explorer::new(1000).unwrap();
        e.data[..7].copy_from_slice(b"private");
        e.data_len = 7;
        assert!(e.ordinary_error(b"device I/O failed").is_err());
        assert!(e.data.iter().all(|&b| b == 0));
        assert_eq!(e.data_len, 0);
    }
}
