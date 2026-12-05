//! Local password settings. Renderers receive lengths, never secret bytes.
use crate::{account_form::Key, account_screen::Canvas};
use zeroize::Zeroize;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Message {
    None,
    Policy,
    Mismatch,
    Invalid,
    Throttled,
    Limit,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Submit,
    Close,
    Manage,
}
pub struct View {
    pub focus: usize,
    pub lengths: [usize; 3],
    pub message: Message,
    pub administrator: bool,
}
pub struct Settings {
    secrets: [[u8; 128]; 3],
    lengths: [usize; 3],
    focus: usize,
    message: Message,
    administrator: bool,
}
impl Settings {
    pub fn new() -> Self {
        Self {
            secrets: [[0; 128]; 3],
            lengths: [0; 3],
            focus: 0,
            message: Message::None,
            administrator: false,
        }
    }
    pub fn for_user(administrator: bool) -> Self {
        let mut s = Self::new();
        s.administrator = administrator;
        s
    }
    pub fn view(&self) -> View {
        View {
            focus: self.focus,
            lengths: self.lengths,
            message: self.message,
            administrator: self.administrator,
        }
    }
    pub fn passwords(&self) -> (&[u8], &[u8]) {
        (
            &self.secrets[0][..self.lengths[0]],
            &self.secrets[1][..self.lengths[1]],
        )
    }
    fn clear(&mut self) {
        self.secrets.zeroize();
        self.lengths = [0; 3];
    }
    pub fn failed(&mut self, message: Message) {
        self.clear();
        self.focus = 0;
        self.message = message;
    }
    pub fn input(&mut self, key: Key) -> Action {
        match key {
            Key::Escape => {
                self.clear();
                return Action::Close;
            }
            Key::Tab(back) => {
                let fields = if self.administrator { 6 } else { 5 };
                self.focus = (self.focus + if back { fields - 1 } else { 1 }) % fields;
            }
            Key::Focus(5) | Key::Enter
                if self.administrator && (key == Key::Focus(5) || self.focus == 5) =>
            {
                self.clear();
                return Action::Manage;
            }
            Key::Focus(3) => {
                self.focus = 3;
                return self.input(Key::Enter);
            }
            Key::Focus(4) => {
                self.clear();
                return Action::Close;
            }
            Key::Focus(i) if i < 3 => self.focus = i,
            Key::Enter if self.focus == 4 => {
                self.clear();
                return Action::Close;
            }
            Key::Enter => {
                if self.lengths[0] == 0
                    || !crate::accounts::password_valid(&self.secrets[1][..self.lengths[1]])
                {
                    self.failed(Message::Policy);
                } else if self.secrets[1][..self.lengths[1]] != self.secrets[2][..self.lengths[2]] {
                    self.failed(Message::Mismatch);
                } else {
                    return Action::Submit;
                }
            }
            Key::Text(b) if self.focus < 3 && (b.is_ascii_graphic() || b == b' ') => {
                let len = &mut self.lengths[self.focus];
                if *len < 128 {
                    self.secrets[self.focus][*len] = b;
                    *len += 1;
                    self.message = Message::None;
                } else {
                    self.message = Message::Limit;
                }
            }
            Key::Clear if self.focus < 3 => {
                self.secrets[self.focus].zeroize();
                self.lengths[self.focus] = 0;
            }
            Key::Backspace if self.focus < 3 && self.lengths[self.focus] > 0 => {
                self.lengths[self.focus] -= 1;
                self.secrets[self.focus][self.lengths[self.focus]] = 0;
            }
            _ => {}
        }
        Action::None
    }
}
impl Drop for Settings {
    fn drop(&mut self) {
        self.clear();
    }
}
pub fn hit(x: usize, y: usize, w: usize, h: usize) -> Option<Key> {
    hit_for_user(x, y, w, h, false)
}
pub fn hit_for_user(x: usize, y: usize, w: usize, h: usize, administrator: bool) -> Option<Key> {
    if w < 1920 || h < 1080 {
        return None;
    }
    if (1700..1756).contains(&x) && (119..159).contains(&y) {
        return Some(Key::Focus(4));
    }
    if administrator && (1000..1700).contains(&x) && (210..280).contains(&y) {
        return Some(Key::Focus(5));
    }
    for i in 0..3 {
        if (180..820).contains(&x) && (290 + i * 120..354 + i * 120).contains(&y) {
            return Some(Key::Focus(i));
        }
    }
    if (700..770).contains(&y) {
        if (180..580).contains(&x) {
            return Some(Key::Focus(3));
        }
        if (620..820).contains(&x) {
            return Some(Key::Focus(4));
        }
    }
    None
}
pub fn render(c: &mut impl Canvas, name: &[u8], v: &View) {
    use crate::ui;
    let (w, h) = c.size();
    if w < 1920 || h < 1080 {
        return;
    }
    ui::rounded(c, 144, 118, 1640, 830, 18, ui::LINE);
    ui::rounded(c, 140, 110, 1640, 830, 18, ui::PAPER);
    ui::label(c, 180, 127, b"Settings", 28, ui::INK, 1200);
    ui::button(c, 1700, 119, 56, b"X", false);
    c.rect(141, 175, 1638, 1, ui::LINE);
    ui::label(c, 180, 207, b"Change password", 28, ui::INK, 700);
    ui::rounded(c, 1000, 310, 700, 320, 14, ui::SIDE);
    ui::label(c, 1030, 337, b"Your local account", 24, ui::INK, 630);
    ui::label(c, 1030, 383, name, 24, ui::TEAL, 630);
    ui::label(
        c,
        1030,
        429,
        if v.administrator {
            b"Administrator"
        } else {
            b"Standard account"
        },
        18,
        ui::MUTED,
        630,
    );
    ui::label(
        c,
        1030,
        490,
        b"Your password stays on this computer.",
        18,
        ui::INK,
        630,
    );
    ui::label(
        c,
        1030,
        525,
        b"No online account or internet connection is needed.",
        18,
        ui::MUTED,
        630,
    );
    ui::label(
        c,
        1030,
        572,
        b"Changing your password signs you out.",
        18,
        ui::MUTED,
        630,
    );
    if v.administrator {
        ui::rounded(
            c,
            1000,
            210,
            700,
            70,
            11,
            if v.focus == 5 { ui::TEAL } else { ui::LINE },
        );
        ui::rounded(c, 1002, 212, 696, 66, 10, ui::SIDE);
        ui::label(c, 1025, 231, b"Manage local accounts", 20, ui::INK, 650);
    }
    for (i, label) in [
        b"Current password".as_slice(),
        b"New password",
        b"Confirm new password",
    ]
    .iter()
    .enumerate()
    {
        let y = 290 + i * 120;
        ui::label(c, 180, y - 29, label, 18, ui::MUTED, 640);
        ui::rounded(
            c,
            180,
            y,
            640,
            64,
            10,
            if v.focus == i { ui::TEAL } else { ui::LINE },
        );
        ui::rounded(c, 182, y + 2, 636, 60, 9, ui::PAPER);
        for n in 0..v.lengths[i].min(46) {
            ui::rounded(c, 200 + n * 12, y + 28, 5, 5, 2, ui::INK);
        }
    }
    ui::label(
        c,
        180,
        635,
        b"Use 15-128 characters for your new password.",
        18,
        ui::MUTED,
        760,
    );
    for (i, x, width, label) in [
        (3, 180, 400, b"Change password".as_slice()),
        (4, 620, 200, b"Cancel".as_slice()),
    ] {
        ui::rounded(
            c,
            x,
            700,
            width,
            70,
            11,
            if v.focus == i { ui::INK } else { ui::LINE },
        );
        ui::rounded(
            c,
            x + 2,
            702,
            width - 4,
            66,
            10,
            if i == 3 { ui::TEAL } else { ui::SIDE },
        );
        ui::label(
            c,
            x + 22,
            721,
            label,
            20,
            if i == 3 { ui::PAPER } else { ui::INK },
            width - 44,
        );
    }
    let message: &[u8] = match v.message {
        Message::None => b"Choose Change password to save, or Cancel to return.",
        Message::Policy => b"Enter your current password and a new password of 15-128 characters.",
        Message::Mismatch => b"The new passwords do not match. Please try again.",
        Message::Invalid => b"Your current password was not accepted. Please try again.",
        Message::Throttled => b"Too many attempts. Please wait before trying again.",
        Message::Limit => b"Passwords can contain up to 128 characters.",
    };
    ui::label(
        c,
        180,
        817,
        message,
        18,
        if v.message == Message::None {
            ui::MUTED
        } else {
            [156, 63, 55]
        },
        1500,
    );
    ui::taskbar_settings(c);
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fill(s: &mut Settings, values: [&[u8]; 3]) {
        for (i, value) in values.iter().enumerate() {
            s.input(Key::Focus(i));
            for &b in *value {
                s.input(Key::Text(b));
            }
        }
    }
    #[test]
    fn administration_is_gated_and_opening_it_clears_secrets() {
        let mut standard = Settings::for_user(false);
        assert_eq!(standard.input(Key::Focus(5)), Action::None);
        assert_eq!(hit_for_user(1200, 240, 1920, 1080, false), None);
        let mut admin = Settings::for_user(true);
        fill(
            &mut admin,
            [
                b"current secret",
                b"new private passphrase",
                b"new private passphrase",
            ],
        );
        assert_eq!(admin.input(Key::Focus(5)), Action::Manage);
        assert!(admin.secrets.iter().flatten().all(|&b| b == 0));
        let mut admin = Settings::for_user(true);
        admin.input(Key::Tab(true));
        assert_eq!(admin.input(Key::Enter), Action::Manage);
        assert_eq!(
            hit_for_user(1200, 240, 1920, 1080, true),
            Some(Key::Focus(5))
        );
    }
    #[test]
    fn validation_and_cancellation_wipe_all_secret_arrays() {
        let mut s = Settings::new();
        fill(
            &mut s,
            [
                b"old secret",
                b"new private passphrase",
                b"different passphrase",
            ],
        );
        assert_eq!(s.input(Key::Enter), Action::None);
        assert_eq!(s.view().message, Message::Mismatch);
        assert!(s.secrets.iter().flatten().all(|&b| b == 0));
        fill(&mut s, [b"old", b"short", b"short"]);
        s.input(Key::Enter);
        assert_eq!(s.view().message, Message::Policy);
        fill(
            &mut s,
            [
                b"old secret",
                b"new private passphrase",
                b"new private passphrase",
            ],
        );
        assert_eq!(s.input(Key::Enter), Action::Submit);
        assert_eq!(
            s.passwords(),
            (
                b"old secret".as_slice(),
                b"new private passphrase".as_slice()
            )
        );
        s.failed(Message::Invalid);
        assert_eq!(s.view().lengths, [0; 3]);
        assert!(s.secrets.iter().flatten().all(|&b| b == 0));
        fill(
            &mut s,
            [b"old", b"new private passphrase", b"new private passphrase"],
        );
        assert_eq!(s.input(Key::Escape), Action::Close);
        assert!(s.secrets.iter().flatten().all(|&b| b == 0));
    }
    #[test]
    fn bounds_focus_delete_and_hits() {
        let mut s = Settings::new();
        s.input(Key::Tab(true));
        assert_eq!(s.view().focus, 4);
        s.input(Key::Tab(false));
        for _ in 0..140 {
            s.input(Key::Text(b'z'));
        }
        assert_eq!(s.view().lengths, [128, 0, 0]);
        s.input(Key::Backspace);
        assert_eq!(s.secrets[0][127], 0);
        s.input(Key::Clear);
        assert!(s.secrets[0].iter().all(|&b| b == 0));
        assert_eq!(hit(200, 320, 1920, 1080), Some(Key::Focus(0)));
        assert_eq!(hit(200, 440, 1920, 1080), Some(Key::Focus(1)));
        assert_eq!(hit(200, 560, 1920, 1080), Some(Key::Focus(2)));
        assert_eq!(hit(200, 720, 1920, 1080), Some(Key::Focus(3)));
        assert_eq!(hit(1725, 140, 1920, 1080), Some(Key::Focus(4)));
        assert_eq!(hit(700, 720, 1920, 1080), Some(Key::Focus(4)));
        assert_eq!(hit(usize::MAX, usize::MAX, 1920, 1080), None);
        assert_eq!(hit(200, 320, 1200, 800), None);
    }
}
