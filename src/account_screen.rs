//! Allocation-free account renderer. Its view cannot contain password bytes.
use crate::account_form::{Message, Page, View};
pub const BACKGROUND: [u8; 3] = [6, 6, 8];
const PANEL: [u8; 3] = [16, 14, 23];
const LIME: [u8; 3] = [197, 241, 82];
const PURPLE: [u8; 3] = [133, 66, 163];
const WHITE: [u8; 3] = [237, 235, 243];
const MUTED: [u8; 3] = [155, 148, 170];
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
    let (w, h) = c.size();
    if w < 1920 || h < 1080 {
        return;
    }
    c.rect(0, 0, w, h, BACKGROUND);
    for (i, rgb) in crate::splash::pixels().enumerate() {
        let x = i % 1920;
        let y = i / 1920;
        if x % 2 == 0 && y % 2 == 0 {
            c.put(40 + x / 2, (h - 540) / 2 + y / 2, rgb);
        }
    }
    text(c, 130, h - 140, b"YOUR MACHINE. YOUR RULES.", 3, WHITE);
    text(
        c,
        130,
        h - 90,
        b"LOCAL ACCOUNTS. NO CLOUD SIGN-IN.",
        2,
        MUTED,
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
    text(c, x, y - 28, label, 2, MUTED);
    c.rect(x, y, 640, 64, if focus { LIME } else { [61, 48, 75] });
    c.rect(x + 2, y + 2, 636, 60, [10, 9, 15]);
    if let Some(n) = mask {
        for i in 0..n.min(46) {
            c.rect(x + 20 + i * 12, y + 28, 5, 5, WHITE);
        }
    } else {
        text(c, x + 20, y + 23, value, 2, WHITE);
    }
    if focus {
        c.rect(
            x + 20 + mask.unwrap_or(value.len()).min(46) * 12,
            y + 42,
            9,
            2,
            LIME,
        );
    }
}
pub fn render(c: &mut impl Canvas, v: &View<'_>, full: bool) {
    let (w, h) = c.size();
    if w < 1920 || h < 1080 {
        return;
    }
    let x = w / 2 + 70;
    let y = (h - 800) / 2;
    if full {
        c.rect(x, y, 760, 800, [45, 29, 59]);
        c.rect(x + 1, y + 1, 758, 798, PANEL);
        c.rect(x + 60, y + 58, 62, 4, LIME);
        text(
            c,
            x + 60,
            y + 92,
            match v.page {
                Page::Setup => b"CREATE YOUR ACCOUNT",
                Page::Login => b"WELCOME BACK",
                Page::Session => b"SIGNED IN LOCALLY",
            },
            3,
            WHITE,
        );
        text(
            c,
            x + 60,
            y + 134,
            match v.page {
                Page::Setup => b"FIRST USER BECOMES ADMINISTRATOR",
                Page::Login => b"ENTER YOUR LOCAL USERNAME AND PASSWORD",
                Page::Session => b"AUTHENTICATED SESSION IS READY",
            },
            2,
            MUTED,
        );
        text(
            c,
            x + 60,
            y + 750,
            if v.page == Page::Session {
                b"ENTER OR ESC TO SIGN OUT"
            } else {
                b"TAB NEXT   ENTER CONTINUE   ESC CLEAR"
            },
            2,
            MUTED,
        );
    }
    if v.page == Page::Session {
        text(c, x + 60, y + 220, b"WELCOME", 2, MUTED);
        text(c, x + 60, y + 265, v.name, 4, LIME);
        text(
            c,
            x + 60,
            y + 360,
            b"YOUR FILES STAY ON THIS MACHINE.",
            2,
            WHITE,
        );
        text(
            c,
            x + 60,
            y + 410,
            b"DESKTOP SESSION LAUNCH IS NEXT.",
            2,
            MUTED,
        );
        text(c, x + 60, y + 540, b"ENTER OR ESC TO SIGN OUT", 2, LIME);
        return;
    }
    field(c, x + 60, y + 220, b"USERNAME", v.name, None, v.focus == 0);
    text(
        c,
        x + 60,
        y + 291,
        b"LOWERCASE A-Z. NUMBERS. DASH OR UNDERSCORE.",
        2,
        MUTED,
    );
    field(
        c,
        x + 60,
        y + 340,
        b"PASSWORD",
        b"",
        Some(v.password_len),
        v.focus == 1,
    );
    if v.page == Page::Setup {
        field(
            c,
            x + 60,
            y + 460,
            b"CONFIRM PASSWORD",
            b"",
            Some(v.confirm_len),
            v.focus == 2,
        );
    }
    c.rect(x + 60, y + 570, 640, 48, PANEL);
    let (message, color): (&[u8], [u8; 3]) = match v.message {
        Message::None => (
            if v.page == Page::Setup {
                b"USE 15-128 CHARACTERS. US KEYBOARD."
            } else {
                b"THIS SIGN-IN DOES NOT USE THE INTERNET."
            },
            MUTED,
        ),
        Message::Policy => (b"CHECK USERNAME AND PASSWORD LENGTH.", [239, 154, 126]),
        Message::Mismatch => (b"PASSWORDS DID NOT MATCH. PLEASE RETYPE.", [239, 154, 126]),
        Message::InvalidLogin => (b"SIGN-IN FAILED. PLEASE TRY AGAIN.", [239, 154, 126]),
        Message::Throttled => (b"TOO MANY ATTEMPTS. WAIT BEFORE RETRYING.", [239, 154, 126]),
        Message::AccountChanged => (b"ACCOUNT UPDATED. PLEASE SIGN IN AGAIN.", LIME),
        Message::PasswordChanged => (b"PASSWORD CHANGED. PLEASE SIGN IN AGAIN.", LIME),
        Message::Created => (b"ACCOUNT CREATED. SIGN IN TO CONTINUE.", LIME),
        Message::Unavailable => (b"SERVICE UNAVAILABLE. RECOVERY REQUIRED.", [239, 154, 126]),
        Message::Limit => (b"THIS FIELD IS FULL.", [239, 154, 126]),
    };
    text(c, x + 60, y + 578, message, 2, color);
    let focus = v.focus == if v.page == Page::Setup { 3 } else { 2 };
    c.rect(x + 60, y + 640, 640, 64, if focus { LIME } else { PURPLE });
    text(
        c,
        x + 86,
        y + 662,
        if v.page == Page::Setup {
            b"CREATE LOCAL ACCOUNT  >"
        } else {
            b"SIGN IN  >"
        },
        2,
        if focus { BACKGROUND } else { WHITE },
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
        assert!(left.pixels.contains(&LIME));
        assert!(left.pixels.contains(&PURPLE));
    }
    #[test]
    fn clipping_and_unsupported_surface_do_not_escape_bounds() {
        let mut s = Surface::new(640, 480);
        background(&mut s);
        render(&mut s, &Form::new(true).view(), true);
        s.rect(639, 479, usize::MAX, usize::MAX, LIME);
        assert_eq!(s.pixels[640 * 480 - 1], LIME);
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
