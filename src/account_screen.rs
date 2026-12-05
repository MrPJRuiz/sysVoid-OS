//! Allocation-free account renderer. Its view cannot contain password bytes.
use crate::account_form::{Message, Page, View};
pub trait Canvas {
    fn size(&self) -> (usize, usize);
    fn put(&mut self, x: usize, y: usize, rgb: [u8; 3]);
    #[allow(dead_code)]
    fn get(&self, _x: usize, _y: usize) -> Option<[u8; 3]> {
        None
    }
    fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, color: [u8; 3]) {
        let (width, height) = self.size();
        for row in y..y.saturating_add(h).min(height) {
            for col in x..x.saturating_add(w).min(width) {
                self.put(col, row, color);
            }
        }
    }
}
fn glyph(byte: u8) -> [u8; 7] {
    match byte {
        b'a' => [0, 0, 14, 1, 15, 17, 15],
        b'b' => [16, 16, 30, 17, 17, 17, 30],
        b'c' => [0, 0, 14, 16, 16, 17, 14],
        b'd' => [1, 1, 15, 17, 17, 17, 15],
        b'e' => [0, 0, 14, 17, 31, 16, 14],
        b'f' => [6, 9, 8, 28, 8, 8, 8],
        b'g' => [0, 15, 17, 17, 15, 1, 14],
        b'h' => [16, 16, 30, 17, 17, 17, 17],
        b'i' => [4, 0, 12, 4, 4, 4, 14],
        b'j' => [2, 0, 6, 2, 2, 18, 12],
        b'k' => [16, 16, 18, 20, 24, 20, 18],
        b'l' => [12, 4, 4, 4, 4, 4, 14],
        b'm' => [0, 0, 26, 21, 21, 21, 21],
        b'n' => [0, 0, 30, 17, 17, 17, 17],
        b'o' => [0, 0, 14, 17, 17, 17, 14],
        b'p' => [0, 30, 17, 17, 30, 16, 16],
        b'q' => [0, 15, 17, 17, 15, 1, 1],
        b'r' => [0, 0, 22, 25, 16, 16, 16],
        b's' => [0, 0, 15, 16, 14, 1, 30],
        b't' => [8, 8, 28, 8, 8, 9, 6],
        b'u' => [0, 0, 17, 17, 17, 19, 13],
        b'v' => [0, 0, 17, 17, 17, 10, 4],
        b'w' => [0, 0, 17, 17, 21, 21, 10],
        b'x' => [0, 0, 17, 10, 4, 10, 17],
        b'y' => [0, 17, 17, 17, 15, 1, 14],
        b'z' => [0, 0, 31, 2, 4, 8, 31],
        b'!' => [4, 4, 4, 4, 4, 0, 4],
        b'"' => [10, 10, 10, 0, 0, 0, 0],
        b'#' => [10, 31, 10, 10, 31, 10, 0],
        b'$' => [4, 15, 20, 14, 5, 30, 4],
        b'%' => [17, 18, 2, 4, 8, 9, 17],
        b'&' => [12, 18, 20, 8, 21, 18, 13],
        b'\'' => [4, 4, 8, 0, 0, 0, 0],
        b'(' => [2, 4, 8, 8, 8, 4, 2],
        b')' => [8, 4, 2, 2, 2, 4, 8],
        b'*' => [0, 21, 14, 31, 14, 21, 0],
        b'+' => [0, 4, 4, 31, 4, 4, 0],
        b',' => [0, 0, 0, 0, 6, 6, 4],
        b';' => [0, 6, 6, 0, 6, 6, 4],
        b'<' => [1, 2, 4, 8, 4, 2, 1],
        b'=' => [0, 0, 31, 0, 31, 0, 0],
        b'?' => [14, 17, 1, 2, 4, 0, 4],
        b'@' => [14, 17, 23, 21, 23, 16, 14],
        b'[' => [14, 8, 8, 8, 8, 8, 14],
        b'\\' => [16, 8, 8, 4, 2, 2, 1],
        b']' => [14, 2, 2, 2, 2, 2, 14],
        b'^' => [4, 10, 17, 0, 0, 0, 0],
        b'`' => [8, 4, 2, 0, 0, 0, 0],
        b'{' => [2, 4, 4, 8, 4, 4, 2],
        b'|' => [4, 4, 4, 4, 4, 4, 4],
        b'}' => [8, 4, 4, 2, 4, 4, 8],
        b'~' => [0, 0, 9, 22, 0, 0, 0],
        b'A' => [14, 17, 17, 31, 17, 17, 17],
        b'B' => [30, 17, 17, 30, 17, 17, 30],
        b'C' => [14, 17, 16, 16, 16, 17, 14],
        b'D' => [30, 17, 17, 17, 17, 17, 30],
        b'E' => [31, 16, 16, 30, 16, 16, 31],
        b'F' => [31, 16, 16, 30, 16, 16, 16],
        b'G' => [14, 17, 16, 23, 17, 17, 15],
        b'H' => [17, 17, 17, 31, 17, 17, 17],
        b'I' => [14, 4, 4, 4, 4, 4, 14],
        b'J' => [7, 2, 2, 2, 2, 18, 12],
        b'K' => [17, 18, 20, 24, 20, 18, 17],
        b'L' => [16, 16, 16, 16, 16, 16, 31],
        b'M' => [17, 27, 21, 21, 17, 17, 17],
        b'N' => [17, 25, 21, 19, 17, 17, 17],
        b'O' => [14, 17, 17, 17, 17, 17, 14],
        b'P' => [30, 17, 17, 30, 16, 16, 16],
        b'Q' => [14, 17, 17, 17, 21, 18, 13],
        b'R' => [30, 17, 17, 30, 20, 18, 17],
        b'S' => [15, 16, 16, 14, 1, 1, 30],
        b'T' => [31, 4, 4, 4, 4, 4, 4],
        b'U' => [17, 17, 17, 17, 17, 17, 14],
        b'V' => [17, 17, 17, 17, 17, 10, 4],
        b'W' => [17, 17, 17, 21, 21, 27, 17],
        b'X' => [17, 17, 10, 4, 10, 17, 17],
        b'Y' => [17, 17, 10, 4, 4, 4, 4],
        b'Z' => [31, 1, 2, 4, 8, 16, 31],
        b'0' => [14, 17, 19, 21, 25, 17, 14],
        b'1' => [4, 12, 4, 4, 4, 4, 14],
        b'2' => [14, 17, 1, 2, 4, 8, 31],
        b'3' => [30, 1, 1, 14, 1, 1, 30],
        b'4' => [2, 6, 10, 18, 31, 2, 2],
        b'5' => [31, 16, 16, 30, 1, 1, 30],
        b'6' => [14, 16, 16, 30, 17, 17, 14],
        b'7' => [31, 1, 2, 4, 8, 8, 8],
        b'8' => [14, 17, 17, 14, 17, 17, 14],
        b'9' => [14, 17, 17, 15, 1, 1, 14],
        b'.' => [0, 0, 0, 0, 0, 6, 6],
        b':' => [0, 6, 6, 0, 6, 6, 0],
        b'-' => [0, 0, 0, 31, 0, 0, 0],
        b'_' => [0, 0, 0, 0, 0, 0, 31],
        b'/' => [1, 2, 2, 4, 8, 8, 16],
        b'>' => [16, 8, 4, 2, 4, 8, 16],
        b' ' => [0; 7],
        _ => [31, 17, 1, 2, 4, 0, 4],
    }
}
pub(crate) fn text(c: &mut impl Canvas, x: usize, y: usize, b: &[u8], s: usize, color: [u8; 3]) {
    for (i, &b) in b.iter().enumerate() {
        for (row, bits) in glyph(b).iter().enumerate() {
            for col in 0..5 {
                if bits & (1 << (4 - col)) != 0 {
                    c.rect(x + i * 6 * s + col * s, y + row * s, s, s, color);
                }
            }
        }
    }
}
pub fn background(c: &mut impl Canvas) {
    use crate::ui;
    let (w, h) = c.size();
    if w < 1920 || h < 1080 {
        return;
    }
    ui::wallpaper(c);
    ui::rounded(c, 90, 90, 800, 900, 18, ui::PAPER);
    ui::label(c, 130, 125, b"sysVoid OS", 28, ui::INK, 700);
    ui::label(c, 130, 235, b"Make yourself at home", 36, ui::INK, 700);
    ui::folder(c, 135, 350, 95);
    ui::label(
        c,
        130,
        490,
        b"Your computer. Your account.",
        24,
        ui::INK,
        700,
    );
    ui::label(
        c,
        130,
        547,
        b"Keep your files in your own private home folder.",
        18,
        ui::MUTED,
        700,
    );
    ui::label(
        c,
        130,
        590,
        b"Create a local account to get started.",
        18,
        ui::MUTED,
        700,
    );
    ui::label(
        c,
        130,
        820,
        b"No online account required.",
        20,
        ui::TEAL,
        700,
    );
    ui::label(
        c,
        130,
        861,
        b"Setup and sign-in work offline.",
        18,
        ui::MUTED,
        700,
    );
}
fn field(
    c: &mut impl Canvas,
    x: usize,
    y: usize,
    label: &[u8],
    value: &[u8],
    mask: Option<usize>,
    focus: bool,
) {
    use crate::ui;
    ui::label(c, x, y - 29, label, 18, ui::MUTED, 640);
    ui::rounded(
        c,
        x,
        y,
        640,
        64,
        10,
        if focus { ui::TEAL } else { ui::LINE },
    );
    ui::rounded(c, x + 2, y + 2, 636, 60, 9, ui::PAPER);
    if let Some(n) = mask {
        for i in 0..n.min(46) {
            ui::rounded(c, x + 20 + i * 12, y + 28, 5, 5, 2, ui::INK);
        }
    } else {
        ui::label(c, x + 20, y + 20, value, 18, ui::INK, 595);
    }
    if focus {
        let advance = mask
            .map(|n| n.min(46) * 12)
            .unwrap_or_else(|| ui::width(value, 18))
            .min(585);
        c.rect(x + 20 + advance, y + 44, 9, 2, ui::TEAL);
    }
}
pub fn render(c: &mut impl Canvas, v: &View<'_>, full: bool) {
    use crate::ui;
    let (w, h) = c.size();
    if w < 1920 || h < 1080 {
        return;
    }
    let x = w / 2 + 70;
    let y = (h - 800) / 2;
    if full {
        ui::rounded(c, x, y, 760, 800, 18, ui::PAPER);
        ui::rounded(c, x + 60, y + 58, 62, 4, 2, ui::TEAL);
        ui::label(
            c,
            x + 60,
            y + 91,
            match v.page {
                Page::Setup => b"Create your account",
                Page::Login => b"Welcome back",
                Page::Session => b"Signed in locally",
            },
            28,
            ui::INK,
            640,
        );
        ui::label(
            c,
            x + 60,
            y + 140,
            match v.page {
                Page::Setup => b"Your first account will be the administrator.",
                Page::Login => b"Use your local username and password.",
                Page::Session => b"Your authenticated session is ready.",
            },
            16,
            ui::MUTED,
            640,
        );
        ui::label(
            c,
            x + 60,
            y + 746,
            b"Your account stays on this computer.",
            16,
            ui::MUTED,
            640,
        );
    }
    if v.page == Page::Session {
        ui::label(c, x + 60, y + 220, b"Welcome", 20, ui::MUTED, 640);
        ui::label(c, x + 60, y + 265, v.name, 28, ui::TEAL, 640);
        ui::label(
            c,
            x + 60,
            y + 360,
            b"Your local session is ready.",
            20,
            ui::INK,
            640,
        );
        ui::rounded(c, x + 60, y + 640, 640, 64, 10, ui::TEAL);
        ui::label(c, x + 84, y + 659, b"Sign out", 20, ui::PAPER, 590);
        return;
    }
    field(c, x + 60, y + 220, b"Username", v.name, None, v.focus == 0);
    c.rect(x + 60, y + 290, 640, 25, ui::PAPER);
    ui::label(
        c,
        x + 60,
        y + 291,
        b"Use lowercase letters, numbers, a dash or underscore.",
        14,
        ui::MUTED,
        640,
    );
    field(
        c,
        x + 60,
        y + 340,
        b"Password",
        b"",
        Some(v.password_len),
        v.focus == 1,
    );
    if v.page == Page::Setup {
        field(
            c,
            x + 60,
            y + 460,
            b"Confirm password",
            b"",
            Some(v.confirm_len),
            v.focus == 2,
        );
    }
    c.rect(x + 60, y + 570, 640, 48, ui::PAPER);
    let message: &[u8] = match v.message {
        Message::None if v.page == Page::Setup => {
            b"Use a password of 15-128 characters. Keyboard: US."
        }
        Message::None => b"Choose an account or enter your username, then sign in.",
        Message::Policy => b"Check your username and password length.",
        Message::Mismatch => b"The passwords do not match. Please try again.",
        Message::InvalidLogin => b"Sign-in failed. Please try again.",
        Message::Throttled => b"Too many attempts. Please wait before trying again.",
        Message::AccountChanged => b"Account updated. Please sign in again.",
        Message::PasswordChanged => b"Password changed. Please sign in again.",
        Message::Created => b"Account created. Sign in to continue.",
        Message::Unavailable => b"Sign-in is unavailable. Recovery is required.",
        Message::Limit => b"This field is full.",
    };
    let color = match v.message {
        Message::None => ui::MUTED,
        Message::AccountChanged | Message::PasswordChanged | Message::Created => ui::TEAL,
        _ => [156, 63, 55],
    };
    ui::label(c, x + 60, y + 578, message, 16, color, 640);
    let focus = v.focus == if v.page == Page::Setup { 3 } else { 2 };
    ui::rounded(
        c,
        x + 60,
        y + 640,
        640,
        64,
        10,
        if focus { ui::INK } else { ui::TEAL },
    );
    ui::label(
        c,
        x + 84,
        y + 659,
        if v.page == Page::Setup {
            b"Create account"
        } else {
            b"Sign in"
        },
        20,
        ui::PAPER,
        590,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account_form::{Form, Key};
    struct Surface {
        width: usize,
        height: usize,
        pixels: Vec<[u8; 3]>,
    }
    impl Surface {
        fn new(w: usize, h: usize) -> Self {
            Self {
                width: w,
                height: h,
                pixels: vec![[0; 3]; w * h],
            }
        }
    }
    impl Canvas for Surface {
        fn size(&self) -> (usize, usize) {
            (self.width, self.height)
        }
        fn put(&mut self, x: usize, y: usize, rgb: [u8; 3]) {
            assert!(x < self.width && y < self.height);
            self.pixels[y * self.width + x] = rgb;
        }
    }
    #[test]
    fn same_length_secrets_produce_identical_pixels() {
        let mut a = Form::new(true);
        let mut b = Form::new(true);
        for f in [&mut a, &mut b] {
            f.input(Key::Text(b'p'));
            f.input(Key::Text(b'j'));
            f.input(Key::Tab(false));
        }
        for _ in 0..20 {
            a.input(Key::Text(b'A'));
            b.input(Key::Text(b'Z'));
        }
        let mut left = Surface::new(1920, 1080);
        let mut right = Surface::new(1920, 1080);
        render(&mut left, &a.view(), true);
        render(&mut right, &b.view(), true);
        assert_eq!(left.pixels, right.pixels);
        assert!(left.pixels.contains(&crate::ui::TEAL));
        assert!(left.pixels.contains(&crate::ui::PAPER));
    }
    #[test]
    fn clipping_and_unsupported_surface_do_not_escape_bounds() {
        let mut s = Surface::new(640, 480);
        background(&mut s);
        render(&mut s, &Form::new(true).view(), true);
        s.rect(639, 479, usize::MAX, usize::MAX, crate::ui::TEAL);
        assert_eq!(s.pixels[640 * 480 - 1], crate::ui::TEAL);
    }
}

#[cfg(test)]
mod case_tests {
    use super::*;
    #[test]
    fn filenames_and_previews_preserve_case_and_punctuation() {
        assert_ne!(glyph(b'A'), glyph(b'a'));
        assert_ne!(glyph(b';'), glyph(b'?'));
        assert_ne!(glyph(b'['), glyph(b']'));
        for byte in 32..=126 {
            assert!(glyph(byte).iter().all(|&bits| bits < 32));
        }
    }
}
