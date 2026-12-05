//! Bounded relative pointer, edge-triggered clicks and saved-background cursor.
use crate::{
    account_form::{Key, Page},
    account_screen::Canvas,
};
pub struct Pointer {
    x: usize,
    y: usize,
    width: usize,
    height: usize,
    buttons: u8,
    visible: bool,
    saved: [[u8; 3]; 384],
}
impl Pointer {
    pub fn new(w: usize, h: usize) -> Self {
        Self {
            x: w / 2,
            y: h / 2,
            width: w.max(1),
            height: h.max(1),
            buttons: 0,
            visible: false,
            saved: [[0; 3]; 384],
        }
    }
    pub fn motion(&mut self, dx: i16, dy: i16, buttons: u8) -> bool {
        self.x = self
            .x
            .saturating_add_signed(dx as isize)
            .min(self.width - 1);
        self.y = self
            .y
            .saturating_add_signed(dy as isize)
            .min(self.height - 1);
        let press = buttons & 1 != 0 && self.buttons & 1 == 0;
        self.buttons = buttons & 7;
        press
    }
    pub fn hide(&mut self, c: &mut impl Canvas) {
        if !self.visible {
            return;
        }
        for row in 0..24 {
            for col in 0..16 {
                if self.x + col < self.width && self.y + row < self.height {
                    c.put(self.x + col, self.y + row, self.saved[row * 16 + col]);
                }
            }
        }
        self.visible = false;
    }
    pub fn show(&mut self, c: &mut impl Canvas) {
        if self.visible {
            return;
        }
        for row in 0..24 {
            for col in 0..16 {
                if self.x + col < self.width && self.y + row < self.height {
                    let Some(rgb) = c.get(self.x + col, self.y + row) else {
                        return;
                    };
                    self.saved[row * 16 + col] = rgb;
                }
            }
        }
        for row in 0..24 {
            for col in 0..16 {
                if self.x + col >= self.width || self.y + row >= self.height {
                    continue;
                }
                let body = row < 18 && col <= row / 2;
                let stem = row >= 12 && col >= 5 && col <= 7;
                if body || stem {
                    c.put(
                        self.x + col,
                        self.y + row,
                        if col == 0 || col == row / 2 {
                            [197, 241, 82]
                        } else {
                            [245, 243, 250]
                        },
                    );
                }
            }
        }
        self.visible = true;
    }
    pub fn coordinates(&self) -> (usize, usize) {
        (self.x, self.y)
    }
    pub fn hit(&self, page: Page) -> Option<Key> {
        hit(page, self.x, self.y, self.width, self.height)
    }
}
fn inside(x: usize, y: usize, left: usize, top: usize, w: usize, h: usize) -> bool {
    x >= left && x - left < w && y >= top && y - top < h
}
pub fn hit(page: Page, x: usize, y: usize, w: usize, h: usize) -> Option<Key> {
    if w < 1920 || h < 1080 {
        return None;
    }
    if page == Page::Session {
        if inside(x, y, 90, 265, 700, 260) {
            return Some(Key::Focus(0));
        }
        if inside(x, y, 90, 590, 700, 220) {
            return Some(Key::Focus(1));
        }
        if inside(x, y, 90, 850, 700, 100) {
            return Some(Key::Focus(2));
        }
        if inside(x, y, w - 350, h - 80, 350, 80) {
            return Some(Key::Escape);
        }
        return None;
    }
    let left = w / 2 + 130;
    let top = (h - 800) / 2;
    for i in 0..if page == Page::Setup { 3 } else { 2 } {
        if inside(x, y, left, top + 220 + i * 120, 640, 64) {
            return Some(Key::Focus(i));
        }
    }
    if inside(x, y, left, top + 640, 640, 64) {
        Some(Key::Enter)
    } else {
        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edges_and_button_transitions() {
        let mut p = Pointer::new(1920, 1080);
        assert!(p.motion(i16::MAX, i16::MAX, 1));
        assert_eq!((p.x, p.y), (1919, 1079));
        assert!(!p.motion(0, 0, 1));
        assert!(!p.motion(0, 0, 0));
        assert!(p.motion(i16::MIN, i16::MIN, 1));
        assert_eq!((p.x, p.y), (0, 0));
    }
    #[test]
    fn click_targets_match_layout() {
        assert_eq!(hit(Page::Setup, 1100, 380, 1920, 1080), Some(Key::Focus(0)));
        assert_eq!(hit(Page::Login, 1100, 620, 1920, 1080), None);
        assert_eq!(hit(Page::Setup, 1100, 800, 1920, 1080), Some(Key::Enter));
        assert_eq!(
            hit(Page::Session, 150, 300, 1920, 1080),
            Some(Key::Focus(0))
        );
        assert_eq!(
            hit(Page::Session, 150, 650, 1920, 1080),
            Some(Key::Focus(1))
        );
        assert_eq!(
            hit(Page::Session, 1800, 1040, 1920, 1080),
            Some(Key::Escape)
        );
        assert_eq!(hit(Page::Setup, usize::MAX, 0, 1920, 1080), None);
    }
}

#[cfg(test)]
mod restore_tests {
    use super::*;
    struct Surface(Vec<[u8; 3]>);
    impl Canvas for Surface {
        fn size(&self) -> (usize, usize) {
            (32, 32)
        }
        fn get(&self, x: usize, y: usize) -> Option<[u8; 3]> {
            self.0.get(y * 32 + x).copied()
        }
        fn put(&mut self, x: usize, y: usize, rgb: [u8; 3]) {
            assert!(x < 32 && y < 32);
            self.0[y * 32 + x] = rgb;
        }
    }
    #[test]
    fn cursor_restores_pixels_at_center_and_edges() {
        let original: Vec<_> = (0..1024)
            .map(|i| [(i % 256) as u8, (i / 4) as u8, (i / 7) as u8])
            .collect();
        let mut s = Surface(original.clone());
        let mut p = Pointer::new(32, 32);
        for (dx, dy) in [(0, 0), (32767, 32767), (-32768, -32768)] {
            p.motion(dx, dy, 0);
            p.show(&mut s);
            assert_ne!(s.0, original);
            p.hide(&mut s);
            assert_eq!(s.0, original);
        }
    }
}
