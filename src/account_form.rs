//! Bounded forms; render views contain lengths, never password bytes.
use zeroize::Zeroize;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Setup,
    Login,
    Session,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Text(u8),
    Up,
    Down,
    PageUp,
    PageDown,
    Home,
    #[allow(dead_code)]
    Focus(usize),
    Tab(bool),
    Backspace,
    Clear,
    Enter,
    Escape,
    FinishTest,
    Applications,
    Lock,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Submit,
    Logout,
    FinishTest,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Message {
    None,
    Policy,
    Mismatch,
    InvalidLogin,
    Throttled,
    Created,
    PasswordChanged,
    AccountChanged,
    Unavailable,
    Limit,
}
pub struct Form {
    page: Page,
    focus: usize,
    name: [u8; 32],
    name_len: usize,
    password: [u8; 128],
    password_len: usize,
    confirm: [u8; 128],
    confirm_len: usize,
    message: Message,
}
pub struct View<'a> {
    pub page: Page,
    pub focus: usize,
    pub name: &'a [u8],
    pub password_len: usize,
    pub confirm_len: usize,
    pub message: Message,
}
impl Form {
    pub fn new(setup: bool) -> Self {
        Self {
            page: if setup { Page::Setup } else { Page::Login },
            focus: 0,
            name: [0; 32],
            name_len: 0,
            password: [0; 128],
            password_len: 0,
            confirm: [0; 128],
            confirm_len: 0,
            message: Message::None,
        }
    }
    pub fn view(&self) -> View<'_> {
        View {
            page: self.page,
            focus: self.focus,
            name: &self.name[..self.name_len],
            password_len: self.password_len,
            confirm_len: self.confirm_len,
            message: self.message,
        }
    }
    pub fn select_name(&mut self, name: &[u8]) -> bool {
        if self.page != Page::Login || !crate::accounts::name_valid(name) {
            return false;
        }
        self.clear_secrets();
        self.name.zeroize();
        self.name[..name.len()].copy_from_slice(name);
        self.name_len = name.len();
        self.focus = 1;
        self.message = Message::None;
        true
    }
    pub fn credentials(&self) -> (&[u8], &[u8]) {
        (
            &self.name[..self.name_len],
            &self.password[..self.password_len],
        )
    }
    fn clear_secrets(&mut self) {
        self.password.zeroize();
        self.confirm.zeroize();
        self.password_len = 0;
        self.confirm_len = 0;
    }
    pub fn failed(&mut self, m: Message) {
        self.clear_secrets();
        self.focus = 1;
        self.message = m;
    }
    pub fn created(&mut self) {
        self.clear_secrets();
        self.page = Page::Login;
        self.focus = 1;
        self.message = Message::Created;
    }
    pub fn authenticated(&mut self) {
        self.clear_secrets();
        self.page = Page::Session;
        self.focus = 0;
        self.message = Message::None;
    }
    pub fn logged_out(&mut self) {
        self.clear_secrets();
        self.name.zeroize();
        self.name_len = 0;
        self.page = Page::Login;
        self.focus = 0;
        self.message = Message::None;
    }
    pub fn password_changed(&mut self) {
        self.logged_out();
        self.message = Message::PasswordChanged;
    }
    pub fn account_changed(&mut self) {
        self.logged_out();
        self.message = Message::AccountChanged;
    }
    pub fn input(&mut self, key: Key) -> Action {
        if key == Key::FinishTest {
            return Action::FinishTest;
        }
        if self.page == Page::Session {
            return if matches!(key, Key::Escape | Key::Enter) {
                Action::Logout
            } else {
                Action::None
            };
        }
        let fields = if self.page == Page::Setup { 4 } else { 3 };
        match key {
            Key::Focus(index) if index < fields => self.focus = index,
            Key::Tab(back) => {
                self.focus = if back {
                    (self.focus + fields - 1) % fields
                } else {
                    (self.focus + 1) % fields
                }
            }
            Key::Escape => {
                self.clear_secrets();
                self.focus = 0;
                self.message = Message::None;
            }
            Key::Enter => {
                if self.name_len == 0
                    || self.password_len == 0
                    || (self.page == Page::Setup
                        && (!crate::accounts::name_valid(&self.name[..self.name_len])
                            || !crate::accounts::password_valid(
                                &self.password[..self.password_len],
                            )))
                {
                    self.message = Message::Policy;
                    return Action::None;
                }
                if self.page == Page::Setup
                    && self.password[..self.password_len] != self.confirm[..self.confirm_len]
                {
                    self.failed(Message::Mismatch);
                    return Action::None;
                }
                return Action::Submit;
            }
            Key::Text(b) if b.is_ascii_graphic() || b == b' ' => {
                if self.focus == 0 {
                    if (b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-".contains(&b))
                        && self.name_len < 32
                    {
                        self.name[self.name_len] = b;
                        self.name_len += 1;
                    } else {
                        self.message = Message::Policy;
                    }
                } else if self.focus == 1 {
                    if self.password_len < 128 {
                        self.password[self.password_len] = b;
                        self.password_len += 1;
                    } else {
                        self.message = Message::Limit;
                    }
                } else if self.focus == 2 && self.page == Page::Setup {
                    if self.confirm_len < 128 {
                        self.confirm[self.confirm_len] = b;
                        self.confirm_len += 1;
                    } else {
                        self.message = Message::Limit;
                    }
                }
            }
            Key::Backspace | Key::Clear => {
                let (bytes, len): (&mut [u8], &mut usize) = match self.focus {
                    0 => (&mut self.name, &mut self.name_len),
                    1 => (&mut self.password, &mut self.password_len),
                    2 if self.page == Page::Setup => (&mut self.confirm, &mut self.confirm_len),
                    _ => return Action::None,
                };
                if key == Key::Clear {
                    bytes.zeroize();
                    *len = 0;
                } else if *len > 0 {
                    *len -= 1;
                    bytes[*len] = 0;
                }
            }
            _ => {}
        }
        Action::None
    }
}
impl Drop for Form {
    fn drop(&mut self) {
        self.clear_secrets();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn text(f: &mut Form, b: &[u8]) {
        for &v in b {
            f.input(Key::Text(v));
        }
    }
    #[test]
    fn account_selection_wipes_passwords_without_authenticating() {
        let mut setup = Form::new(true);
        assert!(!setup.select_name(b"pj"));
        let mut f = Form::new(false);
        assert!(!f.select_name(b"root"));
        text(&mut f, b"oldname");
        f.input(Key::Tab(false));
        text(&mut f, b"secret to discard");
        assert!(f.select_name(b"guest"));
        assert_eq!(f.view().name, b"guest");
        assert_eq!(f.view().page, Page::Login);
        assert_eq!(f.view().focus, 1);
        assert_eq!(f.view().password_len, 0);
        assert!(f.password.iter().chain(f.confirm.iter()).all(|&v| v == 0));
        assert_eq!(f.input(Key::Enter), Action::None);
        f.authenticated();
        assert!(!f.select_name(b"pj"));
    }
    #[test]
    fn mismatch_and_escape_wipe_arrays() {
        let mut f = Form::new(true);
        text(&mut f, b"pj");
        f.input(Key::Tab(false));
        text(&mut f, b"correct horse sysvoid battery");
        f.input(Key::Tab(false));
        text(&mut f, b"different password");
        assert_eq!(f.input(Key::Enter), Action::None);
        assert_eq!(f.view().message, Message::Mismatch);
        assert!(f.password.iter().chain(f.confirm.iter()).all(|&b| b == 0));
        text(&mut f, b"sensitive password");
        f.input(Key::Escape);
        assert!(f.password.iter().all(|&b| b == 0));
    }
    #[test]
    fn lifecycle_and_focus() {
        let mut f = Form::new(true);
        f.input(Key::Tab(true));
        assert_eq!(f.view().focus, 3);
        f.input(Key::Tab(false));
        text(&mut f, b"pj");
        f.input(Key::Tab(false));
        text(&mut f, b"correct horse sysvoid battery");
        f.input(Key::Tab(false));
        text(&mut f, b"correct horse sysvoid battery");
        assert_eq!(f.input(Key::Enter), Action::Submit);
        f.created();
        assert_eq!(f.view().page, Page::Login);
        assert_eq!(f.view().password_len, 0);
        text(&mut f, b"correct horse sysvoid battery");
        assert_eq!(f.input(Key::Enter), Action::Submit);
        f.authenticated();
        assert_eq!(f.input(Key::Escape), Action::Logout);
        f.logged_out();
        assert!(f.view().name.is_empty());
    }
    #[test]
    fn bounds_and_delete() {
        let mut f = Form::new(false);
        text(&mut f, &[b'a'; 40]);
        assert_eq!(f.view().name.len(), 32);
        f.input(Key::Tab(false));
        text(&mut f, &[b'Z'; 140]);
        assert_eq!(f.view().password_len, 128);
        f.input(Key::Text(0));
        assert_eq!(f.view().password_len, 128);
        f.input(Key::Backspace);
        assert_eq!(f.password[127], 0);
        f.input(Key::Clear);
        assert!(f.password.iter().all(|&b| b == 0));
    }
}
