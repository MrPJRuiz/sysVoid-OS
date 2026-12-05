//! Public enabled-account labels; selection never authenticates a user.
use crate::{
    account_form::Key,
    account_screen::Canvas,
    accounts::{LoginName, MAX_USERS, Service},
    ext4::write::Device,
    ui::text,
};
#[derive(Clone, Copy)]
pub enum Action {
    None,
    Page,
    Choose(LoginName),
}
pub struct Picker {
    names: [LoginName; MAX_USERS],
    count: usize,
    page: usize,
    selected: Option<usize>,
}
impl Picker {
    pub fn new() -> Self {
        Self {
            names: [LoginName::EMPTY; MAX_USERS],
            count: 0,
            page: 0,
            selected: None,
        }
    }
    pub fn load<D: Device>(
        &mut self,
        service: &Service<'_, '_, '_, D>,
    ) -> Result<(), &'static [u8]> {
        self.count = service.login_names(&mut self.names)?;
        self.page = 0;
        self.selected = None;
        Ok(())
    }
    fn choose(&mut self, index: usize) -> Action {
        if index >= self.count {
            return Action::Page;
        }
        self.selected = Some(index);
        self.page = index / 8;
        Action::Choose(self.names[index])
    }
    pub fn deselect(&mut self) {
        self.selected = None;
    }
    pub fn input(&mut self, key: Key) -> Action {
        match key {
            Key::PageUp | Key::Focus(108) => {
                self.page = self.page.saturating_sub(1);
                Action::Page
            }
            Key::PageDown | Key::Focus(109) => {
                self.page = (self.page + 1).min(self.count.saturating_sub(1) / 8);
                Action::Page
            }
            Key::Up | Key::Down if self.count > 0 => {
                let index = match (self.selected, key) {
                    (None, _) => 0,
                    (Some(i), Key::Up) => i.saturating_sub(1),
                    (Some(i), _) => i.saturating_add(1).min(self.count - 1),
                };
                self.choose(index)
            }
            Key::Focus(i) if (100..108).contains(&i) => self.choose(self.page * 8 + i - 100),
            _ => Action::None,
        }
    }
    pub fn hit(&self, x: usize, y: usize, w: usize, h: usize) -> Option<Key> {
        if w < 1920 || h < 1080 {
            return None;
        }
        if (130..830).contains(&x) && (230..790).contains(&y) {
            let row = (y - 230) / 70;
            if (y - 230) % 70 < 55 && self.page * 8 + row < self.count {
                return Some(Key::Focus(100 + row));
            }
        }
        if (820..875).contains(&y) {
            if (130..450).contains(&x) && self.page > 0 {
                return Some(Key::Focus(108));
            }
            if (510..830).contains(&x) && (self.page + 1) * 8 < self.count {
                return Some(Key::Focus(109));
            }
        }
        None
    }
    pub fn render(&self, c: &mut impl Canvas) {
        let (w, h) = c.size();
        if w < 1920 || h < 1080 {
            return;
        }
        c.rect(0, 0, w / 2, h, crate::ui::SIDE);
        crate::ui::rounded(c, 90, 60, 800, 940, 18, crate::ui::PAPER);
        text(c, 130, 100, b"sysVoid OS", 3, crate::ui::INK);
        text(c, 130, 170, b"Choose your account", 3, crate::ui::INK);
        for (row, name) in self.names[self.page * 8..self.count.min(self.page * 8 + 8)]
            .iter()
            .enumerate()
        {
            let selected = self.selected == Some(self.page * 8 + row);
            let y = 230 + row * 70;
            crate::ui::rounded(
                c,
                130,
                y,
                700,
                55,
                10,
                if selected {
                    crate::ui::TEAL
                } else {
                    crate::ui::LINE
                },
            );
            crate::ui::rounded(c, 132, y + 2, 696, 51, 9, crate::ui::PAPER);
            text(c, 150, y + 20, &name.name[..name.length], 2, crate::ui::INK);
        }
        if self.page > 0 {
            button(c, 130, b"Previous");
        }
        if (self.page + 1) * 8 < self.count {
            button(c, 510, b"Next");
        }
        text(
            c,
            130,
            915,
            b"You can also enter your username.",
            2,
            crate::ui::MUTED,
        );
        text(
            c,
            130,
            960,
            b"Choose an account, then enter its password.",
            2,
            crate::ui::TEAL,
        );
    }
}
fn button(c: &mut impl Canvas, x: usize, label: &[u8]) {
    crate::ui::rounded(c, x, 820, 320, 55, 10, crate::ui::SIDE);
    text(c, x + 20, 840, label, 2, crate::ui::INK);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_paging_selection_and_empty_rows() {
        let mut p = Picker::new();
        assert!(matches!(p.input(Key::Down), Action::None));
        for (i, n) in p.names.iter_mut().enumerate() {
            n.name[0] = b'a' + (i % 26) as u8;
            n.length = 1;
        }
        p.count = 32;
        assert!(matches!(p.input(Key::Down), Action::Choose(_)));
        assert_eq!(p.selected, Some(0));
        for _ in 0..10 {
            p.input(Key::PageDown);
        }
        assert_eq!(p.page, 3);
        assert!(matches!(p.input(Key::Focus(107)), Action::Choose(_)));
        assert_eq!(p.selected, Some(31));
        p.input(Key::Down);
        assert_eq!(p.selected, Some(31));
        p.deselect();
        assert!(p.selected.is_none());
        p.count = 25;
        assert_eq!(p.hit(200, 320, 1920, 1080), None);
        assert_eq!(p.hit(usize::MAX, usize::MAX, 1920, 1080), None);
        assert_eq!(p.hit(200, 240, 1200, 800), None);
    }
}
