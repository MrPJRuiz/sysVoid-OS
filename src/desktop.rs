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
    Files,
    Settings,
    Repaint,
}
pub struct Desktop {
    pub state: State,
    pub selected: usize,
}
impl Desktop {
    pub fn new() -> Self {
        Self {
            state: State::Ready,
            selected: 0,
        }
    }
    pub fn input(&mut self, key: Key) -> Action {
        if self.state == State::Running {
            return Action::None;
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
    text(c, 32, h - 49, b"APPLICATIONS", 2, [197, 241, 82]);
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
