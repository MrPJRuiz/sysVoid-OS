//! Bounded, account-home-only folder picker; no editable filesystem paths.
use super::*;
const FOLDERS: usize = 12;
#[derive(Clone, Copy)]
struct Folder {
    name: [u8; 255],
    len: usize,
}
impl Folder {
    const EMPTY: Self = Self {
        name: [0; 255],
        len: 0,
    };
}
pub(super) struct Picker {
    path: [u8; 1024],
    len: usize,
    root: usize,
    rows: [Folder; FOLDERS],
    pub(super) count: usize,
    pub(super) selected: usize,
    pub(super) focus: bool,
    pages: [u64; PAGES],
    page: usize,
    next: u64,
    eof: bool,
}
impl Drop for Picker {
    fn drop(&mut self) {
        self.path.zeroize();
        self.pages.zeroize();
        for row in &mut self.rows {
            row.name.zeroize();
        }
    }
}
impl Picker {
    pub(super) fn new(path: &[u8], root: usize) -> Self {
        let mut value = Self {
            path: [0; 1024],
            len: path.len(),
            root,
            rows: [Folder::EMPTY; FOLDERS],
            count: 0,
            selected: 0,
            focus: false,
            pages: [0; PAGES],
            page: 0,
            next: 0,
            eof: true,
        };
        value.path[..path.len()].copy_from_slice(path);
        value
    }
    pub(super) fn path(&self) -> &[u8] {
        &self.path[..self.len]
    }
    fn reset(&mut self) {
        self.pages.fill(0);
        self.page = 0;
        self.selected = 0;
    }
    fn load<D: Device>(&mut self, a: &mut Access<'_, '_, '_, D>) -> Result<()> {
        self.rows.fill(Folder::EMPTY);
        self.count = 0;
        self.selected = 0;
        self.eof = true;
        let mut rows = [Folder::EMPTY; FOLDERS];
        let mut count = 0;
        let mut eof = true;
        let next = a.read_dir(&self.path[..self.len], self.pages[self.page], |entry| {
            if entry.file_type != 2 || !operations::valid_name(entry.name) {
                return true;
            }
            if count == FOLDERS {
                eof = false;
                return false;
            }
            rows[count].name[..entry.name.len()].copy_from_slice(entry.name);
            rows[count].len = entry.name.len();
            count += 1;
            true
        })?;
        self.rows = rows;
        self.count = count;
        self.next = next;
        self.eof = eof;
        Ok(())
    }
    fn navigate<D: Device>(&mut self, a: &mut Access<'_, '_, '_, D>, action: Action) -> Result<()> {
        match action {
            Action::Destination(index) if index < self.count => {
                let entry = self.rows[index];
                let old = self.len;
                if self.len + 1 + entry.len > self.path.len()
                    || self.path().iter().filter(|&&b| b == b'/').count() >= 15
                {
                    return Err(b"destination path limit reached");
                }
                self.path[self.len] = b'/';
                self.len += 1;
                self.path[self.len..self.len + entry.len].copy_from_slice(&entry.name[..entry.len]);
                self.len += entry.len;
                self.reset();
                if let Err(e) = self.load(a) {
                    self.path[old..self.len].zeroize();
                    self.len = old;
                    if e == b"filesystem permission denied" || e == b"ext4 path entry is missing" {
                        self.load(a)?;
                    }
                    return Err(e);
                }
            }
            Action::DestinationHome => {
                self.path[self.root..self.len].zeroize();
                self.len = self.root;
                self.reset();
                self.load(a)?;
            }
            Action::DestinationUp => {
                let old = self.len;
                self.len = self
                    .path()
                    .iter()
                    .rposition(|&b| b == b'/')
                    .unwrap_or(self.root)
                    .max(self.root);
                self.path[self.len..old].zeroize();
                self.reset();
                self.load(a)?;
            }
            Action::DestinationNext if !self.eof => {
                if self.page + 1 >= PAGES {
                    return Err(b"destination path limit reached");
                }
                self.page += 1;
                self.pages[self.page] = self.next;
                self.load(a)?;
            }
            Action::DestinationPrevious if self.page > 0 => {
                self.page -= 1;
                self.load(a)?;
            }
            Action::Redraw => self.load(a)?,
            _ => {}
        }
        Ok(())
    }
    pub(super) fn select(&mut self, down: bool) {
        self.focus = true;
        if self.count != 0 {
            self.selected = if down {
                (self.selected + 1) % self.count
            } else {
                (self.selected + self.count - 1) % self.count
            };
        }
    }
    pub(super) fn hit(&self, x: usize, y: usize) -> Option<Key> {
        if (390..422).contains(&y) {
            for (left, index) in [(1000, 2000), (1190, 2001), (1380, 2002), (1570, 2003)] {
                if (left..left + 170).contains(&x) {
                    return Some(Key::Focus(index));
                }
            }
        }
        if (1000..1780).contains(&x) && (430..670).contains(&y) {
            let index = (y - 430) / 20;
            if index < self.count {
                return Some(Key::Focus(1000 + index));
            }
        }
        None
    }
    pub(super) fn render(&self, c: &mut impl Canvas) {
        text(c, 1000, 330, b"Destination: Home", 2, crate::ui::TEAL);
        let relative = &self.path[self.root..self.len];
        text(
            c,
            1000,
            355,
            &relative[..relative.len().min(60)],
            2,
            crate::ui::MUTED,
        );
        if relative.len() > 60 {
            text(c, 1720, 355, b"...", 2, crate::ui::MUTED);
        }
        for (left, label) in [
            (1000, b"HOME" as &[u8]),
            (1190, b"UP"),
            (1380, b"PREVIOUS"),
            (1570, b"NEXT"),
        ] {
            c.rect(left, 390, 170, 32, crate::ui::SELECT);
            text(c, left + 10, 400, label, 2, crate::ui::INK);
        }
        for (index, row) in self.rows[..self.count].iter().enumerate() {
            let y = 430 + index * 20;
            if self.focus && index == self.selected {
                c.rect(1000, y, 780, 20, crate::ui::SELECT);
            }
            text(
                c,
                1010,
                y + 3,
                &row.name[..row.len.min(60)],
                2,
                crate::ui::INK,
            );
            if row.len > 60 {
                text(c, 1730, y + 3, b"...", 2, crate::ui::MUTED);
            }
        }
        if self.count == 0 {
            text(
                c,
                1010,
                440,
                b"No subfolders. Continue uses this folder.",
                2,
                crate::ui::MUTED,
            );
        }
    }
}
impl Explorer {
    pub(super) fn destination_action<D: Device>(
        &mut self,
        a: &mut Access<'_, '_, '_, D>,
        action: Action,
    ) -> Result<()> {
        let Some(picker) = self.dialog.as_mut().and_then(|d| d.destination.as_mut()) else {
            return Ok(());
        };
        if let Err(e) = picker.navigate(a, action) {
            if e == b"destination path limit reached" {
                self.message = Message::Limit;
                return Ok(());
            }
            return self.ordinary_error(e);
        }
        self.message = Message::None;
        Ok(())
    }
    #[cfg(not(target_os = "uefi"))]
    pub fn destination_name(&self, index: usize) -> Option<&[u8]> {
        let p = self.dialog.as_ref()?.destination.as_ref()?;
        p.rows
            .get(index)
            .filter(|_| index < p.count)
            .map(|r| &r.name[..r.len])
    }
}
