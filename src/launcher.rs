//! Fixed installed application catalog and bounded local launcher state.
use crate::{account_form::Key, account_screen::Canvas};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum App {
    Files,
    Settings,
    Diagnostics,
    #[cfg(feature = "win32-desktop-self-test")]
    WindowsApps,
    #[cfg(feature = "registry-editor-preview")]
    Registry,
}
struct Entry {
    app: App,
    name: &'static [u8],
    detail: &'static [u8],
}
const APPS: &[Entry] = &[
    Entry {
        app: App::Files,
        name: b"File Explorer",
        detail: b"Browse your private files",
    },
    Entry {
        app: App::Settings,
        name: b"Account Settings",
        detail: b"Passwords and local accounts",
    },
    Entry {
        app: App::Diagnostics,
        name: b"Session Diagnostics",
        detail: b"Check your session and storage",
    },
    #[cfg(feature = "win32-desktop-self-test")]
    Entry {app:App::WindowsApps,name:b"Windows Applications",detail:b"Install and launch trusted local PE apps"},
    #[cfg(feature = "registry-editor-preview")]
    Entry {app:App::Registry,name:b"Registry Editor",detail:b"Browse and edit your private settings"},
];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Focus {
    App(usize),
    SignOut,
    Lock,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Redraw,
    Close,
    Launch(App),
    SignOut,
    Lock,
}
pub struct Menu {
    query: [u8; 32],
    length: usize,
    focus: Focus,
}
impl Menu {
    pub fn new() -> Self {
        Self {
            query: [0; 32],
            length: 0,
            focus: Focus::App(0),
        }
    }
    fn matches(&self) -> ([usize; APPS.len()], usize) {
        let mut rows = [0; APPS.len()];
        let mut count = 0;
        for (i, entry) in APPS.iter().enumerate() {
            if self.length == 0
                || entry.name.windows(self.length).any(|s| {
                    s.iter()
                        .zip(&self.query[..self.length])
                        .all(|(&a, &b)| a.eq_ignore_ascii_case(&b))
                })
            {
                rows[count] = i;
                count += 1;
            }
        }
        (rows, count)
    }
    pub fn input(&mut self, key: Key) -> Action {
        let (rows, count) = self.matches();
        match key {
            Key::Applications | Key::Escape | Key::Focus(299) => return Action::Close,
            Key::Focus(203) => return Action::SignOut,
            Key::Focus(204) => return Action::Lock,
            Key::Focus(i) if (200..203).contains(&i) || (i>=205 && i<202+APPS.len()) => {
                let row = if i>=205 {i-202}else{i-200};
                if row < count {
                    return Action::Launch(APPS[rows[row]].app);
                }
                return Action::None;
            }
            Key::Up | Key::Down | Key::Tab(_) => {
                let back = key == Key::Up || key == Key::Tab(true);
                self.focus = match self.focus {
                    Focus::Lock => {
                        if back {
                            if count == 0 {
                                Focus::App(0)
                            } else {
                                Focus::App(count - 1)
                            }
                        } else {
                            Focus::SignOut
                        }
                    }
                    Focus::SignOut if back => Focus::Lock,
                    Focus::SignOut => {
                        if count == 0 {
                            Focus::App(0)
                        } else {
                            Focus::App(if back { count - 1 } else { 0 })
                        }
                    }
                    Focus::App(i) => {
                        if count == 0 {
                            Focus::Lock
                        } else if back {
                            if i == 0 {
                                Focus::SignOut
                            } else {
                                Focus::App(i - 1)
                            }
                        } else if i + 1 >= count {
                            Focus::Lock
                        } else {
                            Focus::App(i + 1)
                        }
                    }
                };
            }
            Key::Enter => {
                return match self.focus {
                    Focus::App(i) if i < count => Action::Launch(APPS[rows[i]].app),
                    Focus::SignOut => Action::SignOut,
                    Focus::Lock => Action::Lock,
                    _ => Action::None,
                };
            }
            Key::Text(b) if (b.is_ascii_graphic() || b == b' ') && self.length < 32 => {
                self.query[self.length] = b;
                self.length += 1;
                self.focus = Focus::App(0);
            }
            Key::Backspace if self.length > 0 => {
                self.length -= 1;
                self.query[self.length] = 0;
                self.focus = Focus::App(0);
            }
            Key::Clear => {
                self.query = [0; 32];
                self.length = 0;
                self.focus = Focus::App(0);
            }
            _ => return Action::None,
        }
        Action::Redraw
    }
    pub fn hit(&self, x: usize, y: usize, w: usize, h: usize) -> Option<Key> {
        if w < 1920 || h < 1080 {
            return None;
        }
        let top = h - (650+(APPS.len()-3)*85);
        let (_, count) = self.matches();
        if (24..764).contains(&x) && (top..top + 560+(APPS.len()-3)*85).contains(&y) {
            if (54..734).contains(&x) {
                for i in 0..count {
                    if (top + 150 + i * 85..top + 220 + i * 85).contains(&y) {
                        return Some(Key::Focus(if i>=3 {202+i}else{200+i}));
                    }
                }
                if (top + 395+(APPS.len()-3)*85..top + 445+(APPS.len()-3)*85).contains(&y) {
                    return Some(Key::Focus(204));
                }
                if (top + 470+(APPS.len()-3)*85..top + 520+(APPS.len()-3)*85).contains(&y) {
                    return Some(Key::Focus(203));
                }
            }
            return None;
        }
        Some(Key::Focus(299))
    }
    pub fn render(&self, c: &mut impl Canvas) {
        use crate::ui;
        let (_, h) = c.size();
        let top = h - (650+(APPS.len()-3)*85);
        ui::rounded(c, 24, top + 8, 740, 560+(APPS.len()-3)*85, 18, [47, 64, 66]);
        ui::rounded(c, 24, top, 740, 560+(APPS.len()-3)*85, 18, ui::PAPER);
        ui::label(c, 54, top + 23, b"Applications", 28, ui::INK, 650);
        ui::rounded(c, 54, top + 75, 680, 55, 10, ui::SIDE);
        ui::label(
            c,
            74,
            top + 91,
            if self.length == 0 {
                b"Search applications..."
            } else {
                &self.query[..self.length]
            },
            20,
            ui::MUTED,
            630,
        );
        let (rows, count) = self.matches();
        for (i, index) in rows[..count].iter().enumerate() {
            let entry = &APPS[*index];
            let y = top + 150 + i * 85;
            ui::rounded(
                c,
                54,
                y,
                680,
                70,
                10,
                if self.focus == Focus::App(i) {
                    ui::SELECT
                } else {
                    ui::PAPER
                },
            );
            if entry.app == App::Files {
                ui::folder(c, 76, y + 17, 40);
            } else {
                ui::document(c, 76, y + 17, 40);
            }
            ui::label(c, 135, y + 7, entry.name, 24, ui::INK, 560);
            ui::label(c, 135, y + 40, entry.detail, 14, ui::MUTED, 560);
        }
        if count == 0 {
            ui::label(
                c,
                74,
                top + 175,
                b"No matching applications",
                20,
                ui::MUTED,
                620,
            );
        }
        ui::button(c, 54, top + 395+(APPS.len()-3)*85, 680, b"Lock", self.focus == Focus::Lock);
        ui::button(
            c,
            54,
            top + 470+(APPS.len()-3)*85,
            680,
            b"Sign out",
            self.focus == Focus::SignOut,
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_navigation_and_no_match_never_sign_out_by_default() {
        let mut m = Menu::new();
        for b in b"SeTTings" {
            m.input(Key::Text(*b));
        }
        assert_eq!(m.input(Key::Enter), Action::Launch(App::Settings));
        m.input(Key::Text(b'z'));
        assert_eq!(m.input(Key::Enter), Action::None);
        for _ in 0..80 {
            m.input(Key::Text(b'x'));
        }
        assert_eq!(m.length, 32);
        m.input(Key::Backspace);
        assert_eq!(m.query[31], 0);
        m.input(Key::Clear);
        assert_eq!(m.input(Key::Enter), Action::Launch(App::Files));
        m.input(Key::Tab(true));
        assert_eq!(m.input(Key::Enter), Action::SignOut);
        assert_eq!(m.input(Key::Escape), Action::Close);
    }
    #[test]
    fn hit_testing_follows_filtered_rows_and_dismisses_outside_clicks() {
        let mut m = Menu::new();
        assert_eq!(m.hit(100, 600-(APPS.len()-3)*85, 1920, 1080), Some(Key::Focus(200)));
        for b in b"diagnostics" {
            m.input(Key::Text(*b));
        }
        assert_eq!(m.input(Key::Focus(200)), Action::Launch(App::Diagnostics));
        assert_eq!(m.hit(100, 700, 1920, 1080), None);
        assert_eq!(m.hit(1000, 600, 1920, 1080), Some(Key::Focus(299)));
        assert_eq!(
            m.hit(usize::MAX, usize::MAX, 1920, 1080),
            Some(Key::Focus(299))
        );
        assert_eq!(m.hit(100, 600, 1200, 800), None);
    }
}
