//! Locked desktop form. Only a fresh, identity-bound authority login may resume it.
use crate::{
    account_form::Key,
    account_screen::{Canvas, text},
    accounts::Profile,
};
use zeroize::Zeroize;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Message {
    None,
    Invalid,
    Throttled,
    Required,
    Limit,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Unlock,
    SignOut,
}
pub struct Lock {
    name: [u8; 32],
    name_len: usize,
    uid: u32,
    password: [u8; 128],
    length: usize,
    focus: usize,
    message: Message,
}
struct View<'a> {
    name: &'a [u8],
    length: usize,
    focus: usize,
    message: Message,
}
impl Lock {
    pub fn new(profile: Profile) -> Self {
        Self {
            name: profile.name,
            name_len: profile.name_len,
            uid: profile.uid,
            password: [0; 128],
            length: 0,
            focus: 0,
            message: Message::None,
        }
    }
    pub fn credentials(&self) -> (&[u8], u32, &[u8]) {
        (
            &self.name[..self.name_len],
            self.uid,
            &self.password[..self.length],
        )
    }
    fn clear(&mut self) {
        self.password.zeroize();
        self.length = 0;
    }
    pub fn failed(&mut self, message: Message) {
        self.clear();
        self.focus = 0;
        self.message = message;
    }
    pub fn input(&mut self, key: Key) -> Action {
        match key {
            Key::Focus(0) => self.focus = 0,
            Key::Focus(1) => {
                self.focus = 1;
                return self.input(Key::Enter);
            }
            Key::Focus(2) => {
                self.clear();
                return Action::SignOut;
            }
            Key::Tab(back) => self.focus = (self.focus + if back { 2 } else { 1 }) % 3,
            Key::Enter if self.focus == 2 => {
                self.clear();
                return Action::SignOut;
            }
            Key::Enter => {
                if self.length == 0 {
                    self.failed(Message::Required);
                } else {
                    return Action::Unlock;
                }
            }
            Key::Escape => {
                self.clear();
                self.focus = 0;
                self.message = Message::None;
            }
            Key::Text(b) if self.focus == 0 && (b.is_ascii_graphic() || b == b' ') => {
                if self.length < 128 {
                    self.password[self.length] = b;
                    self.length += 1;
                    self.message = Message::None;
                } else {
                    self.message = Message::Limit;
                }
            }
            Key::Clear if self.focus == 0 => self.clear(),
            Key::Backspace if self.focus == 0 && self.length > 0 => {
                self.length -= 1;
                self.password[self.length] = 0;
            }
            _ => {}
        }
        Action::None
    }
    pub fn hit(&self, x: usize, y: usize, w: usize, h: usize) -> Option<Key> {
        if w < 1920 || h < 1080 {
            return None;
        }
        if (640..1280).contains(&x) && (450..514).contains(&y) {
            return Some(Key::Focus(0));
        }
        if (590..660).contains(&y) {
            if (640..1000).contains(&x) {
                return Some(Key::Focus(1));
            }
            if (1040..1280).contains(&x) {
                return Some(Key::Focus(2));
            }
        }
        None
    }
    pub fn render(&self, c: &mut impl Canvas) {
        View {
            name: &self.name[..self.name_len],
            length: self.length,
            focus: self.focus,
            message: self.message,
        }
        .render(c);
    }
}
impl Drop for Lock {
    fn drop(&mut self) {
        self.clear();
    }
}
impl View<'_> {
    fn render(&self, c: &mut impl Canvas) {
        let (w, h) = c.size();
        if w < 1920 || h < 1080 {
            return;
        }
        c.rect(0, 0, w, h, [6, 6, 8]);
        text(c, 640, 230, b"SYSVOID OS - LOCKED", 3, [237, 235, 243]);
        text(c, 640, 315, self.name, 3, [197, 241, 82]);
        text(
            c,
            640,
            400,
            b"ENTER YOUR PASSWORD TO UNLOCK",
            2,
            [155, 148, 170],
        );
        c.rect(
            640,
            450,
            640,
            64,
            if self.focus == 0 {
                [197, 241, 82]
            } else {
                [61, 48, 75]
            },
        );
        c.rect(642, 452, 636, 60, [16, 14, 23]);
        for i in 0..self.length.min(46) {
            c.rect(660 + i * 12, 478, 5, 5, [237, 235, 243]);
        }
        for (i, x, width, label) in [
            (1, 640, 360, b"UNLOCK".as_slice()),
            (2, 1040, 240, b"SIGN OUT".as_slice()),
        ] {
            c.rect(
                x,
                590,
                width,
                70,
                if self.focus == i {
                    [197, 241, 82]
                } else {
                    [133, 66, 163]
                },
            );
            c.rect(x + 2, 592, width - 4, 66, [16, 14, 23]);
            text(c, x + 20, 616, label, 2, [237, 235, 243]);
        }
        text(
            c,
            640,
            720,
            match self.message {
                Message::None => b"YOUR DESKTOP IS LOCKED.",
                Message::Invalid => b"PASSWORD NOT ACCEPTED. PLEASE TRY AGAIN.",
                Message::Throttled => b"TOO MANY ATTEMPTS. WAIT BEFORE RETRYING.",
                Message::Required => b"ENTER YOUR LOCAL PASSWORD.",
                Message::Limit => b"PASSWORD LIMIT: 128 CHARACTERS.",
            },
            2,
            [197, 241, 82],
        );
        text(
            c,
            640,
            800,
            b"TAB TO SELECT. ENTER TO CONTINUE.",
            2,
            [155, 148, 170],
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn lock() -> Lock {
        Lock::new(Profile {
            uid: 1000,
            gid: 1000,
            name: {
                let mut n = [0; 32];
                n[..2].copy_from_slice(b"pj");
                n
            },
            name_len: 2,
            administrator: true,
            enabled: true,
        })
    }
    #[test]
    fn locked_input_cannot_resume_without_authority_and_wipes_passwords() {
        let mut l = lock();
        assert_eq!(l.input(Key::Enter), Action::None);
        for b in b"private password" {
            l.input(Key::Text(*b));
        }
        assert_eq!(l.input(Key::Enter), Action::Unlock);
        l.failed(Message::Invalid);
        assert!(l.password.iter().all(|&v| v == 0));
        for key in [
            Key::Escape,
            Key::Applications,
            Key::Lock,
            Key::FinishTest,
            Key::Focus(200),
            Key::Focus(5),
        ] {
            assert_eq!(l.input(key), Action::None);
        }
        for _ in 0..140 {
            l.input(Key::Text(b'z'));
        }
        assert_eq!(l.length, 128);
        l.input(Key::Backspace);
        assert_eq!(l.password[127], 0);
        l.input(Key::Escape);
        assert_eq!(l.length, 0);
        assert!(l.password.iter().all(|&v| v == 0));
        l.input(Key::Text(b'x'));
        assert_eq!(l.input(Key::Focus(2)), Action::SignOut);
        assert!(l.password.iter().all(|&v| v == 0));
    }
    #[test]
    fn hit_targets_are_bounded() {
        let l = lock();
        assert_eq!(l.hit(700, 480, 1920, 1080), Some(Key::Focus(0)));
        assert_eq!(l.hit(700, 620, 1920, 1080), Some(Key::Focus(1)));
        assert_eq!(l.hit(1100, 620, 1920, 1080), Some(Key::Focus(2)));
        assert_eq!(l.hit(usize::MAX, usize::MAX, 1920, 1080), None);
    }
}
