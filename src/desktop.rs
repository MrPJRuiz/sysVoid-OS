//! Keyboard desktop and authenticated diagnostic-task launch.
use crate::{
    account_form::Key,
    account_screen::{BACKGROUND, Canvas},
};
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Ready,
    Running,
    Complete,
}
#[derive(PartialEq, Eq, Debug)]
pub enum Action {
    None,
    Launch,
    Logout,
    Lock,
    Files,
    Settings,
    Repaint,
}
pub struct Desktop {
    pub state: State,
    pub selected: usize,
    menu: Option<crate::launcher::Menu>,
}
impl Desktop {
    pub fn new() -> Self {
        Self {
            state: State::Ready,
            selected: 0,
            menu: None,
        }
    }
    pub fn input(&mut self, key: Key) -> Action {
        if self.state == State::Running {
            return Action::None;
        }
        if matches!(key, Key::Lock | Key::Focus(3)) {
            self.menu = None;
            return Action::Lock;
        }
        if let Some(menu) = self.menu.as_mut() {
            use crate::launcher::{Action as MenuAction, App};
            return match menu.input(key) {
                MenuAction::None => Action::None,
                MenuAction::Redraw => Action::Repaint,
                MenuAction::Close => {
                    self.menu = None;
                    Action::Repaint
                }
                MenuAction::Lock => {
                    self.menu = None;
                    Action::Lock
                }
                MenuAction::SignOut => {
                    self.menu = None;
                    Action::Logout
                }
                MenuAction::Launch(app) => {
                    self.menu = None;
                    self.selected = match app {
                        App::Diagnostics => 0,
                        App::Files => 1,
                        App::Settings => 2,
                    };
                    match app {
                        App::Diagnostics => {
                            self.state = State::Running;
                            Action::Launch
                        }
                        App::Files => Action::Files,
                        App::Settings => Action::Settings,
                    }
                }
            };
        }
        if key == Key::Applications {
            self.menu = Some(crate::launcher::Menu::new());
            return Action::Repaint;
        }
        match key {
            Key::Tab(back) => {
                self.selected = (self.selected + if back { 2 } else { 1 }) % 3;
                Action::Repaint
            }
            Key::Down | Key::Up => {
                self.selected = (self.selected + if key == Key::Up { 2 } else { 1 }) % 3;
                Action::Repaint
            }
            Key::Focus(index) if index < 3 => {
                self.selected = index;
                if index == 2 {
                    Action::Settings
                } else if index == 1 {
                    Action::Files
                } else {
                    self.state = State::Running;
                    Action::Launch
                }
            }
            Key::Enter => {
                if self.selected == 2 {
                    Action::Settings
                } else if self.selected == 1 {
                    Action::Files
                } else {
                    self.state = State::Running;
                    Action::Launch
                }
            }
            Key::Escape => Action::Logout,
            _ => Action::None,
        }
    }
    pub fn render(&self, c: &mut impl Canvas, name: &[u8]) {
        render(c, name, self.state, self.selected);
        if let Some(menu) = self.menu.as_ref() {
            menu.render(c);
        }
    }
    pub fn dismiss_menu(&mut self) {
        self.menu = None;
    }
    pub fn menu_open(&self) -> bool {
        self.menu.is_some()
    }
    pub fn hit(&self, x: usize, y: usize, w: usize, h: usize) -> Option<Key> {
        if let Some(menu) = self.menu.as_ref() {
            return menu.hit(x, y, w, h);
        }
        if w >= 1920 && h >= 1080 && (0..320).contains(&x) && (h - 80..h).contains(&y) {
            return Some(Key::Applications);
        }
        if w < 1920 || h < 1080 {
            return None;
        }
        if (w - 600..w - 370).contains(&x) && (h - 80..h).contains(&y) {
            return Some(Key::Focus(3));
        }
        for (i, top, height) in [(0, 265, 260), (1, 590, 220), (2, 850, 100)] {
            if (90..790).contains(&x) && (top..top + height).contains(&y) {
                return Some(Key::Focus(i));
            }
        }
        if (w - 350..w).contains(&x) && (h - 80..h).contains(&y) {
            return Some(Key::Escape);
        }
        None
    }
}
pub fn render(c: &mut impl Canvas, name: &[u8], state: State, selected: usize) {
    use crate::account_screen::text;
    let (w, h) = c.size();
    if w < 1920 || h < 1080 {
        return;
    }
    c.rect(0, 0, w, h, BACKGROUND);
    for (i, rgb) in crate::splash::pixels().enumerate() {
        let x = i % 1920;
        let y = i / 1920;
        if x % 2 == 0 && y % 2 == 0 {
            c.put(w - 1000 + x / 2, 230 + y / 2, rgb);
        }
    }
    c.rect(0, 0, w, 68, [16, 14, 23]);
    c.rect(0, 67, w, 1, [133, 66, 163]);
    text(c, 32, 23, b"SYSVOID OS", 3, [237, 235, 243]);
    text(c, w - 440, 27, name, 2, [197, 241, 82]);
    text(c, 90, 135, b"YOUR LOCAL WORKSPACE", 3, [237, 235, 243]);
    text(c, 90, 190, b"OFFLINE. PRIVATE. YOURS.", 2, [155, 148, 170]);
    c.rect(
        90,
        265,
        700,
        260,
        if selected == 0 {
            [197, 241, 82]
        } else {
            [133, 66, 163]
        },
    );
    c.rect(92, 267, 696, 256, [16, 14, 23]);
    text(c, 125, 305, b"SESSION DIAGNOSTICS", 3, [237, 235, 243]);
    text(
        c,
        125,
        365,
        b"CHECK YOUR SESSION AND PRIVATE FILES.",
        2,
        [155, 148, 170],
    );
    text(
        c,
        125,
        440,
        match state {
            State::Ready => b"ENTER TO OPEN",
            State::Running => b"RUNNING...",
            State::Complete => b"CHECK COMPLETE. ENTER TO RUN AGAIN",
        },
        2,
        [197, 241, 82],
    );
    if state == State::Complete {
        text(
            c,
            850,
            850,
            b"PRIVATE FILE READ/WRITE PASSED.",
            2,
            [197, 241, 82],
        );
        text(
            c,
            850,
            890,
            b"PROTECTED SYSTEM FILES REMAIN PRIVATE.",
            2,
            [155, 148, 170],
        );
    }
    c.rect(
        90,
        590,
        700,
        220,
        if selected == 1 {
            [197, 241, 82]
        } else {
            [133, 66, 163]
        },
    );
    c.rect(92, 592, 696, 216, [16, 14, 23]);
    text(c, 125, 630, b"FILE EXPLORER", 3, [237, 235, 243]);
    text(
        c,
        125,
        685,
        b"PRIVATE FOLDERS, FILE ACTIONS AND PREVIEWS.",
        2,
        [155, 148, 170],
    );
    text(
        c,
        125,
        750,
        b"CLICK OR SELECT AND PRESS ENTER",
        2,
        [197, 241, 82],
    );
    c.rect(
        90,
        850,
        700,
        100,
        if selected == 2 {
            [197, 241, 82]
        } else {
            [133, 66, 163]
        },
    );
    c.rect(92, 852, 696, 96, [16, 14, 23]);
    text(c, 125, 885, b"ACCOUNT SETTINGS", 3, [237, 235, 243]);
    c.rect(0, h - 80, w, 80, [16, 14, 23]);
    text(c, 32, h - 49, b"F1 APPLICATIONS", 2, [197, 241, 82]);
    text(c, w - 570, h - 49, b"F2 LOCK", 2, [197, 241, 82]);
    text(c, w - 350, h - 49, b"ESC TO SIGN OUT", 2, [155, 148, 170]);
}
#[cfg(target_os = "uefi")]
pub fn launch<D: crate::ext4::write::Device>(
    authority: &mut crate::accounts::Service<'_, '_, '_, D>,
    session: &crate::accounts::Session,
    frames: &mut crate::memory::FrameAllocator,
    image: &[u8],
    timer: bool,
    now: u32,
    next_task: &mut u64,
) -> Result<(), &'static [u8]> {
    let first = *next_task;
    *next_task = first
        .checked_add(2)
        .filter(|_| first != 0)
        .ok_or(&b"desktop task IDs exhausted"[..])?;
    authority.with_tasks(
        &[(first, session), (first + 1, session)],
        |mount: &mut crate::access::Mount<'_, '_, D>, identities| {
            let mut files = crate::file_calls::Files::new(mount, identities, now)?;
            crate::userspace::run_session(frames, image, timer, first, &mut files)?;
            for number in [10usize, 11, 12, 13, 14, 16, 18, 20, 27] {
                if files.successes[number - 10] < 2 {
                    return Err(b"desktop application coverage incomplete");
                }
            }
            if files.rejected < 2 || files.closed_tasks != 2 || files.handles_remaining() != 0 {
                return Err(b"desktop task teardown incomplete");
            }
            Ok(())
        },
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lock_dismisses_launcher_and_routes_taskbar() {
        let mut d = Desktop::new();
        d.input(Key::Applications);
        assert_eq!(d.input(Key::Lock), Action::Lock);
        assert!(!d.menu_open());
        assert_eq!(d.hit(1400, 1040, 1920, 1080), Some(Key::Focus(3)));
        d.input(Key::Applications);
        assert_eq!(d.input(Key::Focus(204)), Action::Lock);
        assert!(!d.menu_open());
    }
    #[test]
    fn launcher_dispatch_dismissal_and_signout() {
        let mut d = Desktop::new();
        assert_eq!(d.hit(100, 1040, 1920, 1080), Some(Key::Applications));
        assert_eq!(d.input(Key::Applications), Action::Repaint);
        assert!(d.menu_open());
        assert_eq!(d.input(Key::Escape), Action::Repaint);
        assert!(!d.menu_open());
        d.input(Key::Applications);
        for b in b"explorer" {
            d.input(Key::Text(*b));
        }
        assert_eq!(d.input(Key::Enter), Action::Files);
        assert!(!d.menu_open());
        assert_eq!(d.selected, 1);
        d.input(Key::Applications);
        assert_eq!(d.input(Key::Focus(201)), Action::Settings);
        d.input(Key::Applications);
        assert_eq!(d.input(Key::Focus(202)), Action::Launch);
        assert_eq!(d.state, State::Running);
        assert_eq!(d.input(Key::Applications), Action::None);
        d.state = State::Complete;
        d.input(Key::Applications);
        assert_eq!(d.input(Key::Focus(203)), Action::Logout);
    }
    #[test]
    fn account_settings_focus_and_keyboard_navigation() {
        let mut d = Desktop::new();
        assert_eq!(d.input(Key::Tab(true)), Action::Repaint);
        assert_eq!(d.input(Key::Enter), Action::Settings);
        assert_eq!(d.state, State::Ready);
        assert_eq!(d.input(Key::Down), Action::Repaint);
        assert_eq!(d.selected, 0);
        assert_eq!(d.input(Key::Focus(2)), Action::Settings);
        assert_eq!(d.input(Key::Up), Action::Repaint);
        assert_eq!(d.input(Key::Enter), Action::Files);
    }
    #[test]
    fn launch_and_logout_state() {
        let mut d = Desktop::new();
        assert_eq!(d.input(Key::Enter), Action::Launch);
        assert_eq!(d.input(Key::Enter), Action::None);
        assert_eq!(d.input(Key::Escape), Action::None);
        d.state = State::Complete;
        assert_eq!(d.input(Key::Escape), Action::Logout);
        assert_eq!(d.input(Key::Enter), Action::Launch);
    }
}
