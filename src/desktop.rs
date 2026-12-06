//! Keyboard desktop and authenticated diagnostic-task launch.
use crate::{account_form::Key, account_screen::Canvas};
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Ready,
    Running,
    Complete,
    Interrupted,
}
#[derive(PartialEq, Eq, Debug)]
pub enum Action {
    None,
    Launch,
    Logout,
    Lock,
    Files,
    Bin,
    Settings,
    #[cfg(feature = "win32-desktop-self-test")]
    WindowsApps,
    #[cfg(feature = "registry-editor-preview")]
    Registry,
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
        if self.state == State::Interrupted
            && self.menu.is_none()
            && matches!(key, Key::Focus(5) | Key::Escape)
        {
            self.state = State::Ready;
            return Action::Repaint;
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
                        #[cfg(feature = "win32-desktop-self-test")]
                        App::WindowsApps=>2,
                        #[cfg(feature = "registry-editor-preview")]
                        App::Registry => 2,
                    };
                    match app {
                        App::Diagnostics => {
                            self.state = State::Running;
                            Action::Launch
                        }
                        App::Files => Action::Files,
                        App::Settings => Action::Settings,
                        #[cfg(feature = "win32-desktop-self-test")]
                        App::WindowsApps=>Action::WindowsApps,
                        #[cfg(feature = "registry-editor-preview")]
                        App::Registry => Action::Registry,
                    }
                }
            };
        }
        if key == Key::Applications {
            self.menu = Some(crate::launcher::Menu::new());
            return Action::Repaint;
        }
        if key == Key::Focus(4) {
            return Action::Bin;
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
        if let Some(menu) = self.menu.as_ref() {
            menu.render(c);
        } else {
            render(c, name, self.state, self.selected);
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
        if self.state == State::Interrupted
            && w >= 1920
            && h >= 1080
            && (w - 220..w - 72).contains(&x)
            && (h - 145..h - 107).contains(&y)
        {
            return Some(Key::Focus(5));
        }
        if w < 1920 || h < 1080 || x >= w || y >= h || y < h - 72 {
            return None;
        }
        match x {
            0..=244 => Some(Key::Applications),
            260..=405 => Some(Key::Focus(1)),
            420..=602 => Some(Key::Focus(2)),
            615..=665 => Some(Key::Focus(4)),
            _ => None,
        }
    }
}
/// Shell routing keys are disjoint from application row and field focus IDs.
pub fn taskbar_hit(x: usize, y: usize, w: usize, h: usize) -> Option<Key> {
    match Desktop::new().hit(x, y, w, h) {
        Some(Key::Focus(i)) => Some(Key::Focus(4000 + i)),
        key => key,
    }
}
pub fn render(c: &mut impl Canvas, name: &[u8], state: State, _selected: usize) {
    use crate::ui;
    let (w, h) = c.size();
    if w < 1920 || h < 1080 {
        return;
    }
    ui::wallpaper(c);
    ui::label(c, w - 260, 35, b"sysVoid OS", 20, ui::PAPER, 220);
    ui::label(c, w - 260, 66, name, 16, ui::PAPER, 220);
    if state == State::Complete {
        ui::rounded(c, w - 510, h - 170, 460, 68, 12, ui::PAPER);
        ui::label(
            c,
            w - 488,
            h - 153,
            b"Session check completed",
            20,
            ui::TEAL,
            420,
        );
    }
    if state == State::Interrupted {
        ui::rounded(c, w - 610, h - 260, 560, 170, 12, ui::PAPER);
        ui::label(
            c,
            w - 588,
            h - 240,
            b"Session check stopped unexpectedly",
            20,
            ui::INK,
            520,
        );
        ui::label(
            c,
            w - 588,
            h - 204,
            b"You can keep using your desktop.",
            16,
            ui::INK,
            520,
        );
        ui::rounded(c, w - 220, h - 145, 148, 38, 8, ui::TEAL);
        ui::label(c, w - 202, h - 136, b"Continue", 16, ui::PAPER, 120);
    }
    ui::taskbar(c, false);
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
) -> Result<bool, &'static [u8]> {
    let first = *next_task;
    *next_task = first
        .checked_add(2)
        .filter(|_| first != 0)
        .ok_or(&b"desktop task IDs exhausted"[..])?;
    authority.with_tasks(
        &[(first, session), (first + 1, session)],
        |mount: &mut crate::access::Mount<'_, '_, D>, identities| {
            let mut files = crate::file_calls::Files::new(mount, identities, now)?;
            let faulted =
                crate::userspace::run_session_report(frames, image, timer, first, &mut files)?;
            for number in [10usize, 11, 12, 13, 14, 16, 18, 20, 27] {
                if faulted == 0 && files.successes[number - 10] < 2 {
                    return Err(b"desktop application coverage incomplete");
                }
            }
            if (faulted == 0 && files.rejected < 2)
                || files.closed_tasks != 2
                || files.handles_remaining() != 0
            {
                return Err(b"desktop task teardown incomplete");
            }
            Ok(faulted != 0)
        },
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shell_targets_do_not_collide_with_window_fields_or_outside_coordinates() {
        assert_eq!(taskbar_hit(300, 1040, 1920, 1080), Some(Key::Focus(4001)));
        assert_eq!(taskbar_hit(500, 1040, 1920, 1080), Some(Key::Focus(4002)));
        assert_eq!(taskbar_hit(640, 1040, 1920, 1080), Some(Key::Focus(4004)));
        assert_eq!(taskbar_hit(120, 1040, 1920, 1080), Some(Key::Applications));
        for (x, y) in [
            (300, 1080),
            (1920, 1040),
            (usize::MAX, usize::MAX),
            (300, 500),
            (1800, 1040),
        ] {
            assert_eq!(taskbar_hit(x, y, 1920, 1080), None);
        }
    }
    #[test]
    fn lock_dismisses_launcher_and_routes_taskbar() {
        let mut d = Desktop::new();
        d.input(Key::Applications);
        assert_eq!(d.input(Key::Lock), Action::Lock);
        assert!(!d.menu_open());
        assert_eq!(d.hit(1400, 1040, 1920, 1080), None);
        assert_eq!(d.hit(300, 1040, 1920, 1080), Some(Key::Focus(1)));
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
    fn interrupted_notice_click_dismisses_without_signing_out() {
        let mut d = Desktop::new();
        d.state = State::Interrupted;
        assert_eq!(d.hit(1770, 953, 1920, 1080), Some(Key::Focus(5)));
        assert_eq!(d.hit(1770, 953, 1919, 1080), None);
        assert_eq!(d.input(Key::Focus(5)), Action::Repaint);
        assert_eq!(d.state, State::Ready);
        d.state = State::Interrupted;
        assert_eq!(d.input(Key::Escape), Action::Repaint);
        assert_eq!(d.input(Key::Escape), Action::Logout);
        d.state = State::Interrupted;
        assert_eq!(d.input(Key::Focus(1)), Action::Files);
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
