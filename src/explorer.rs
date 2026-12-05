//! Credential-bound home browser. Names never become editable absolute paths.
use crate::{
    access::Access, account_form::Key, account_screen::Canvas, ext4::write::Device, ui::text,
};
use zeroize::Zeroize;
type Result<T> = core::result::Result<T, &'static [u8]>;
#[path = "explorer/copy_progress.rs"]
mod copy_progress;
#[path = "explorer/destination.rs"]
mod destination;
#[path = "explorer/operations.rs"]
mod operations;
#[path = "explorer/recycle.rs"]
mod recycle;
#[path = "explorer/tree_transfer.rs"]
mod tree_transfer;
pub use copy_progress::{CopyProgress, render_progress};
use operations::Dialog;
pub use operations::Operation;
const ROWS: usize = 16;
const PAGES: usize = 1024;
pub const FOLDERS: [&[u8]; 6] = [
    b"Documents",
    b"Downloads",
    b"Pictures",
    b"Videos",
    b"Music",
    b"Projects",
];
#[derive(Clone, Copy)]
struct Entry {
    name: [u8; 255],
    len: usize,
    kind: u8,
    label: [u8; 255],
    label_len: usize,
    origin: [u8; 1024],
    origin_len: usize,
}
impl Entry {
    fn display(&self) -> &[u8] {
        if self.label_len == 0 {
            &self.name[..self.len]
        } else {
            &self.label[..self.label_len]
        }
    }
    const EMPTY: Self = Self {
        name: [0; 255],
        len: 0,
        kind: 0,
        label: [0; 255],
        label_len: 0,
        origin: [0; 1024],
        origin_len: 0,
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
    Shortcut(usize),
    Previous,
    Next,
    Refresh,
    Begin(Operation),
    Submit,
    Cancel,
    Bin,
    Destination(usize),
    DestinationHome,
    DestinationUp,
    DestinationPrevious,
    DestinationNext,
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
    Done,
    CopyPending,
    BinFull,
    PurgeLimit,
    CopyCancelled,
    InvalidDestination,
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
    bin: bool,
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
            bin: false,
        })
    }
    /// Called only by the interactive shell. Never replaces an existing name.
    pub fn prepare_folders<D: Device>(
        &mut self,
        access: &mut Access<'_, '_, '_, D>,
        now: u32,
    ) -> Result<()> {
        self.check_owner(access)?;
        for name in FOLDERS {
            let mut path = [0; 1024];
            let end = operations::child(&self.path[..self.root], name, &mut path)
                .ok_or(&b"default folder path limit"[..])?;
            match access.metadata(&path[..end]) {
                Ok(_) => {}
                Err(e) if e == b"ext4 path entry is missing" => {
                    if let Err(e) = access.create(&path[..end], true, 0o700, now) {
                        if e == b"filesystem mount is read-only"
                            || e == b"ext4 filesystem is read-only"
                        {
                            return Ok(());
                        }
                        return Err(e);
                    }
                }
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
    fn home_grid(&self) -> bool {
        !self.bin && self.len == self.root && self.mode == Mode::Directory && self.count <= 6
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
        if self.bin {
            return self.load_bin(access);
        }
        let mut rows = [Entry::EMPTY; ROWS];
        let mut count = 0;
        let mut eof = true;
        let mut invalid = false;
        let next = access.read_dir(&self.path[..self.len], self.pages[self.page], |entry| {
            if entry.name == b"."
                || entry.name == b".."
                || self.len == self.root && entry.name == b".recycle"
            {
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
        self.perform_with_progress(access, action, now, |_| Ok(true))
    }
    pub fn perform_with_progress<D: Device>(
        &mut self,
        access: &mut Access<'_, '_, '_, D>,
        action: Action,
        now: u32,
        mut progress: impl FnMut(CopyProgress) -> Result<bool>,
    ) -> Result<()> {
        self.check_owner(access)?;
        if action == Action::Cancel {
            self.dialog = None;
            self.message = Message::None;
            return Ok(());
        }
        if self.epoch != 0
            && self.epoch != access.namespace_epoch()
            && !matches!(
                action,
                Action::Home | Action::Shortcut(_) | Action::Bin | Action::Refresh
            )
        {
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
            Action::Begin(operation) => {
                self.begin(operation)?;
                if matches!(operation, Operation::Copy | Operation::Move) && self.dialog.is_some() {
                    self.destination_action(access, Action::Redraw)?;
                }
                if self.dialog.is_some()
                    && (operation == Operation::Delete && !self.bin
                        || operation == Operation::Restore)
                {
                    let result = self.submit(access, now, &mut progress);
                    if result.is_ok() {
                        self.dialog = None;
                    }
                    return result;
                }
                return Ok(());
            }
            Action::Submit => return self.submit(access, now, &mut progress),
            Action::Destination(_)
            | Action::DestinationHome
            | Action::DestinationUp
            | Action::DestinationPrevious
            | Action::DestinationNext => return self.destination_action(access, action),
            _ if self.dialog.is_some() => return Ok(()),
            _ => {}
        }
        match action {
            Action::Bin => {
                self.bin = true;
                self.path[self.root..self.len].zeroize();
                self.len = self.root;
                self.reset_pages();
                self.load(access)?;
            }
            Action::Open(_) if self.bin => {}
            Action::Up if self.bin => {
                self.bin = false;
                self.reset_pages();
                self.load(access)?;
            }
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
            Action::Shortcut(index) if index < FOLDERS.len() => {
                self.bin = false;
                self.path[self.root..self.len].zeroize();
                self.len = self.root;
                self.append(FOLDERS[index]);
                self.reset_pages();
                self.load(access)?;
            }
            Action::Home => {
                self.bin = false;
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
            Key::Focus(index) if (100..106).contains(&index) => Action::Shortcut(index - 100),
            Key::Text(b'b') => Action::Bin,
            Key::Text(b'r') if self.bin => Action::Begin(Operation::Restore),
            Key::Text(b'f') => Action::Begin(Operation::CreateFile),
            Key::Text(b'n') => Action::Begin(Operation::CreateFolder),
            Key::Text(b'm') => Action::Begin(Operation::Rename),
            Key::Text(b'c') => Action::Begin(Operation::Copy),
            Key::Text(b'x') => Action::Begin(Operation::Move),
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
        if y >= h - 72 {
            return match crate::desktop::Desktop::new().hit(x, y, w, h) {
                Some(Key::Focus(i)) => Some(Key::Focus(4000 + i)),
                key => key,
            };
        }
        if let Some(dialog) = self.dialog.as_ref() {
            return dialog.hit(x, y);
        }
        if (1700..1780).contains(&x) && (110..165).contains(&y) {
            return Some(Key::Escape);
        }
        if (165..380).contains(&x) {
            if (272..317).contains(&y) {
                return Some(Key::Home);
            }
            for i in 0..6 {
                if (330 + i * 54..375 + i * 54).contains(&y) {
                    return Some(Key::Focus(100 + i));
                }
            }
            if (710..760).contains(&y) {
                return Some(Key::Text(b'b'));
            }
        }
        if (173..213).contains(&y) {
            for (left, width, key) in [
                (430, 95, Key::Home),
                (540, 95, Key::Backspace),
                (650, 115, Key::PageUp),
                (780, 95, Key::PageDown),
                (910, 115, Key::Enter),
                (1050, 115, Key::Text(b'x')),
            ] {
                if (left..left + width).contains(&x) {
                    return Some(key);
                }
            }
        }
        if (228..268).contains(&y) {
            let controls: &[(usize, usize, u8)] = if self.bin {
                &[(430, 150, b'r'), (1080, 185, b'd')]
            } else {
                &[
                    (430, 145, b'f'),
                    (590, 155, b'n'),
                    (760, 145, b'm'),
                    (920, 145, b'c'),
                    (1080, 185, b'd'),
                    (1280, 145, b'r'),
                ]
            };
            for &(left, width, key) in controls {
                if (left..left + width).contains(&x) {
                    return Some(Key::Text(key));
                }
            }
        }
        if self.mode == Mode::Directory {
            for i in 0..self.count {
                let (left, top, width, height) = if self.home_grid() {
                    (460 + (i % 3) * 400, 385 + (i / 3) * 235, 300, 205)
                } else {
                    (430, 360 + i * 30, 1320, 29)
                };
                if (left..left + width).contains(&x) && (top..top + height).contains(&y) {
                    return Some(Key::Focus(i));
                }
            }
        }
        None
    }
    pub fn render(&self, c: &mut impl Canvas) {
        use crate::ui;
        let (w, h) = c.size();
        if w < 1920 || h < 1080 {
            return;
        }
        // Preserve the existing backdrop while typing in operation sheets.
        if self.dialog.is_none() {
            ui::wallpaper(c);
        }
        ui::taskbar(c, true);
        ui::rounded(c, 144, 118, 1640, 830, 18, [64, 81, 81]);
        ui::rounded(c, 140, 110, 1640, 830, 18, ui::PAPER);
        ui::label(c, 169, 125, b"Files", 24, ui::INK, 300);
        ui::button(c, 1700, 119, 56, b"X", false);
        c.rect(140, 163, 1640, 1, ui::LINE);
        // Sidebar and content share the same bounds as their hit targets.
        c.rect(141, 164, 259, 754, ui::SIDE);
        ui::label(c, 172, 209, b"Personal", 16, ui::MUTED, 200);
        let home = !self.bin && self.len == self.root;
        if home {
            ui::rounded(c, 160, 272, 220, 45, 9, ui::SELECT);
        }
        ui::folder(c, 178, 282, 28);
        ui::label(c, 224, 281, b"Home", 20, ui::INK, 150);
        for (i, name) in FOLDERS.iter().enumerate() {
            let top = 330 + i * 54;
            if !self.bin && self.path.get(self.root + 1..self.len) == Some(*name) {
                ui::rounded(c, 160, top, 220, 45, 9, ui::SELECT);
            }
            ui::folder(c, 179, top + 10, 26);
            ui::label(c, 224, top + 8, name, 18, ui::INK, 153);
        }
        c.rect(170, 689, 200, 1, ui::LINE);
        if self.bin {
            ui::rounded(c, 160, 710, 220, 50, 9, ui::SELECT);
        }
        ui::trash(c, 179, 720, ui::MUTED);
        ui::label(c, 224, 721, b"Recycle Bin", 18, ui::INK, 160);
        ui::label(c, 174, 824, b"Private local files", 14, ui::MUTED, 210);
        for (left, width, label) in [
            (430, 95, b"Home" as &[u8]),
            (540, 95, b"Up"),
            (650, 115, b"Previous"),
            (780, 95, b"Next"),
            (910, 115, b"Open"),
            (1050, 115, b"Move to"),
        ] {
            ui::button(c, left, 173, width, label, false);
        }
        let controls: &[(usize, usize, &[u8])] = if self.bin {
            &[(430, 150, b"Restore"), (1080, 185, b"Delete forever")]
        } else {
            &[
                (430, 145, b"New file"),
                (590, 155, b"New folder"),
                (760, 145, b"Rename"),
                (920, 145, b"Copy to"),
                (1080, 185, b"Move to bin"),
                (1280, 145, b"Refresh"),
            ]
        };
        for &(left, width, label) in controls {
            ui::button(
                c,
                left,
                228,
                width,
                label,
                left == 590 || self.bin && left == 430,
            );
        }
        let title: &[u8] = if self.bin {
            b"Recycle Bin"
        } else if home {
            b"Home"
        } else {
            &self.path[self.root + 1..self.len]
        };
        ui::label(c, 440, 291, title, 28, ui::INK, 1250);
        ui::label(
            c,
            441,
            330,
            if home {
                b"Your personal folders"
            } else if self.bin {
                b"Items stay here until you restore or delete them"
            } else {
                b"Your files and folders"
            },
            16,
            ui::MUTED,
            1200,
        );
        if let Some(dialog) = self.dialog.as_ref() {
            ui::rounded(c, 80, 305, 1720, 505, 12, ui::PAPER);
            dialog.render(c);
        } else if self.mode == Mode::Directory {
            for (i, entry) in self.rows[..self.count].iter().enumerate() {
                if self.home_grid() {
                    let (x, y) = (460 + (i % 3) * 400, 385 + (i / 3) * 235);
                    if i == self.selected {
                        ui::rounded(c, x, y, 300, 205, 12, ui::SELECT);
                    }
                    if entry.kind == 2 {
                        ui::folder(c, x + 94, y + 25, 112);
                    } else {
                        ui::document(c, x + 94, y + 25, 112);
                    }
                    let label = entry.display();
                    let tw = ui::width(label, 20).min(270);
                    ui::label(c, x + (300 - tw) / 2, y + 146, label, 20, ui::INK, 270);
                } else {
                    let y = 360 + i * 30;
                    if i == self.selected {
                        ui::rounded(c, 430, y, 1320, 29, 5, ui::SELECT);
                    }
                    if entry.kind == 2 {
                        ui::folder(c, 442, y + 5, 25);
                    } else {
                        ui::document(c, 442, y + 3, 25);
                    }
                    ui::label(
                        c,
                        485,
                        y + 3,
                        entry.display(),
                        18,
                        ui::INK,
                        if self.bin { 670 } else { 1080 },
                    );
                    if self.bin {
                        ui::label(
                            c,
                            1180,
                            y + 5,
                            &entry.origin[..entry.origin_len],
                            14,
                            ui::MUTED,
                            410,
                        );
                    }
                    ui::label(
                        c,
                        1640,
                        y + 5,
                        if entry.kind == 2 { b"Folder" } else { b"File" },
                        14,
                        ui::MUTED,
                        100,
                    );
                }
            }
            if self.count == 0 {
                ui::label(
                    c,
                    470,
                    435,
                    if matches!(self.message, Message::Denied | Message::Missing) {
                        b"This folder is unavailable."
                    } else if self.bin {
                        b"Your Recycle Bin is empty."
                    } else {
                        b"This folder is empty."
                    },
                    24,
                    ui::MUTED,
                    1100,
                );
            }
        } else if self.mode == Mode::Preview {
            let (mut col, mut row) = (0, 0);
            for &b in self.preview_bytes() {
                if row >= 22 {
                    break;
                }
                match b {
                    b'\r' => {}
                    b'\n' => {
                        row += 1;
                        col = 0;
                    }
                    b'\t' => {
                        col = (col + 4).min(105);
                    }
                    _ => {
                        if col >= 105 {
                            row += 1;
                            col = 0;
                        }
                        if row < 22 {
                            ui::label(c, 440 + col * 12, 365 + row * 22, &[b], 16, ui::INK, 20);
                            col += 1;
                        }
                    }
                }
            }
        } else {
            ui::label(
                c,
                470,
                435,
                b"A preview is not available for this file type.",
                20,
                ui::MUTED,
                1200,
            );
        }
        c.rect(141, 878, 1638, 1, ui::LINE);
        ui::label(
            c,
            165,
            893,
            match self.message {
                Message::Denied => b"ACCESS DENIED FOR THIS ACCOUNT.",
                Message::Missing => b"THIS ITEM IS NO LONGER AVAILABLE.",
                Message::Changed => b"FOLDER CHANGED. THE LIST WAS REFRESHED.",
                Message::Limit => b"THIS PATH OR PAGE EXCEEDS THE CURRENT FORMAT LIMIT.",
                Message::BinFull => b"RECYCLE BIN IS FULL. RESTORE ITEMS OR DELETE SOME FOREVER.",
                Message::PurgeLimit => {
                    b"DELETE PAUSED AT A LIMIT. REMAINING ITEMS ARE STILL IN THE BIN."
                }
                Message::InvalidName => {
                    b"USE ONE PRINTABLE NAME, NO SLASHES, . OR .., OR EDGE SPACES."
                }
                Message::Exists => b"THAT NAME ALREADY EXISTS. NO FILE WAS OVERWRITTEN.",
                Message::ReadOnly => b"THIS FILESYSTEM IS READ-ONLY.",
                Message::NotEmpty => b"ONLY EMPTY FOLDERS CAN BE DELETED.",
                Message::UnsupportedOperation => {
                    b"THIS ITEM OR ONE OF ITS CONTENTS DOES NOT SUPPORT THAT ACTION."
                }
                Message::InvalidDestination => {
                    b"CHOOSE A DIFFERENT DESTINATION OR A DIFFERENT NAME."
                }
                Message::Done => b"OPERATION COMPLETED.",
                Message::CopyCancelled => {
                    b"TRANSFER CANCELLED. ORIGINALS ARE UNCHANGED; NO PARTIAL TRANSFER REMAINS."
                }
                Message::CopyPending => {
                    b"REMOVE OR RENAME THE EXISTING .sysvoid-copy.part BEFORE COPYING."
                }
                Message::None => {
                    if self
                        .dialog
                        .as_ref()
                        .is_some_and(|d| d.destination.is_some())
                    {
                        b"Choose a destination, then Copy here or Move here."
                    } else if self.dialog.is_some() {
                        b"Choose Continue to save, or Cancel to return."
                    } else if self.mode == Mode::Preview {
                        if self.size > self.data_len as u64 {
                            b"Read-only preview. FIRST 4096 BYTES; MORE CONTENT EXISTS."
                        } else {
                            b"Read-only preview. Up to 4096 bytes / 24 lines."
                        }
                    } else if self.bin {
                        b"Restore an item or permanently delete it."
                    } else {
                        b"Select an item, then choose Open."
                    }
                }
            },
            14,
            ui::MUTED,
            1580,
        );
    }
    pub fn preview_bytes(&self) -> &[u8] {
        &self.data[..self.data_len]
    }
    pub fn in_bin(&self) -> bool {
        self.bin
    }
    #[cfg(not(target_os = "uefi"))]
    pub fn entry_label(&self, index: usize) -> Option<&[u8]> {
        self.rows
            .get(index)
            .filter(|_| index < self.count)
            .map(Entry::display)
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
            row.label.zeroize();
            row.origin.zeroize();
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
