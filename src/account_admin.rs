//! Bounded administrator UI over the existing local account authority.
use crate::{
    account_form::Key,
    account_screen::Canvas,
    accounts::{self, Entropy, Profile, Service, Session},
    ext4::write::Device,
    ui::text,
};
use zeroize::Zeroize;
type Result<T> = core::result::Result<T, &'static [u8]>;
const EMPTY: Profile = Profile {
    uid: 0,
    gid: 0,
    administrator: false,
    enabled: false,
    name: [0; 32],
    name_len: 0,
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Enabled,
    Role,
    Remove,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    List,
    Create,
    Reset,
    Confirm(Change),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Close,
    Create,
    Reset,
    Change(Change),
}
pub struct Panel {
    profiles: [Profile; accounts::MAX_USERS],
    count: usize,
    selected: usize,
    focus: usize,
    page: Page,
    name: [u8; 32],
    name_len: usize,
    passwords: [[u8; 128]; 2],
    lengths: [usize; 2],
    administrator: bool,
    message: &'static [u8],
}
impl Panel {
    pub fn new<D: Device>(service: &Service<'_, '_, '_, D>, session: &Session) -> Result<Self> {
        let mut p = Self {
            profiles: [EMPTY; accounts::MAX_USERS],
            count: 0,
            selected: 0,
            focus: 0,
            page: Page::List,
            name: [0; 32],
            name_len: 0,
            passwords: [[0; 128]; 2],
            lengths: [0; 2],
            administrator: false,
            message: b"Select an account to manage its access.",
        };
        p.load(service, session)?;
        Ok(p)
    }
    fn load<D: Device>(
        &mut self,
        service: &Service<'_, '_, '_, D>,
        session: &Session,
    ) -> Result<()> {
        self.count = service.list(session, &mut self.profiles)?;
        self.selected = self.selected.min(self.count.saturating_sub(1));
        Ok(())
    }
    fn clear(&mut self) {
        self.passwords.zeroize();
        self.lengths = [0; 2];
    }
    fn back(&mut self) {
        self.clear();
        self.name.zeroize();
        self.name_len = 0;
        self.administrator = false;
        self.page = Page::List;
        self.focus = 0;
        self.message = b"Select an account to manage its access.";
    }
    fn activate(&mut self) -> Action {
        match self.page {
            Page::List => match self.focus {
                0 => {
                    self.clear();
                    self.name.zeroize();
                    self.name_len = 0;
                    self.administrator = false;
                    self.page = Page::Create;
                    self.focus = 0;
                    self.message = b"New accounts start with a private home folder.";
                }
                1 => {
                    self.clear();
                    self.page = Page::Reset;
                    self.focus = 0;
                    self.message = b"Resetting the password signs this account out.";
                }
                2..=4 => {
                    self.page = Page::Confirm(match self.focus {
                        2 => Change::Enabled,
                        3 => Change::Role,
                        _ => Change::Remove,
                    });
                    self.focus = 1;
                    self.message = b"Review this account before continuing.";
                }
                5 => return Action::Close,
                _ => {}
            },
            Page::Create | Page::Reset => {
                let create = self.page == Page::Create;
                let cancel = if create { 5 } else { 3 };
                if self.focus == cancel {
                    self.back();
                    return Action::None;
                }
                if create && self.focus == 3 {
                    self.administrator = !self.administrator;
                    return Action::None;
                }
                if (create && !accounts::name_valid(&self.name[..self.name_len]))
                    || !accounts::password_valid(&self.passwords[0][..self.lengths[0]])
                {
                    self.clear();
                    self.focus = if create { 1 } else { 0 };
                    self.message = b"Use a valid username and a password of 15-128 characters.";
                } else if self.passwords[0][..self.lengths[0]]
                    != self.passwords[1][..self.lengths[1]]
                {
                    self.clear();
                    self.focus = if create { 1 } else { 0 };
                    self.message = b"The passwords do not match. Please try again.";
                } else {
                    return if create {
                        Action::Create
                    } else {
                        Action::Reset
                    };
                }
            }
            Page::Confirm(change) => {
                if self.focus == 0 {
                    return Action::Change(change);
                }
                self.back();
            }
        }
        Action::None
    }
    pub fn input(&mut self, key: Key) -> Action {
        let fields = match self.page {
            Page::List => 6,
            Page::Create => 6,
            Page::Reset => 4,
            Page::Confirm(_) => 2,
        };
        match key {
            Key::Escape => {
                if self.page == Page::List {
                    self.clear();
                    return Action::Close;
                }
                self.back();
            }
            Key::Tab(back) => {
                self.focus = (self.focus + if back { fields - 1 } else { 1 }) % fields
            }
            Key::Up | Key::Down | Key::PageUp | Key::PageDown if self.page == Page::List => {
                let step = if matches!(key, Key::PageUp | Key::PageDown) {
                    8
                } else {
                    1
                };
                self.selected = if matches!(key, Key::Up | Key::PageUp) {
                    self.selected.saturating_sub(step)
                } else {
                    (self.selected + step).min(self.count.saturating_sub(1))
                };
            }
            Key::Focus(i) if self.page == Page::List && (100..108).contains(&i) => {
                let index = self.selected / 8 * 8 + i - 100;
                if index < self.count {
                    self.selected = index;
                }
            }
            Key::Focus(i) if i < fields => {
                self.focus = i;
                if matches!(self.page, Page::List | Page::Confirm(_))
                    || (self.page == Page::Create && i >= 3)
                    || (self.page == Page::Reset && i >= 2)
                {
                    return self.activate();
                }
            }
            Key::Enter => return self.activate(),
            Key::Text(b) if b.is_ascii_graphic() || b == b' ' => {
                if self.page == Page::Create && self.focus == 0 {
                    if self.name_len < 32
                        && (b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-".contains(&b))
                    {
                        self.name[self.name_len] = b;
                        self.name_len += 1;
                    }
                } else if let Some(i) = self.password_index() {
                    if self.lengths[i] < 128 {
                        self.passwords[i][self.lengths[i]] = b;
                        self.lengths[i] += 1;
                    } else {
                        self.message = b"Passwords can contain up to 128 characters.";
                    }
                }
            }
            Key::Backspace | Key::Clear => {
                if self.page == Page::Create && self.focus == 0 {
                    if key == Key::Clear {
                        self.name.zeroize();
                        self.name_len = 0;
                    } else if self.name_len > 0 {
                        self.name_len -= 1;
                        self.name[self.name_len] = 0;
                    }
                } else if let Some(i) = self.password_index() {
                    if key == Key::Clear {
                        self.passwords[i].zeroize();
                        self.lengths[i] = 0;
                    } else if self.lengths[i] > 0 {
                        self.lengths[i] -= 1;
                        self.passwords[i][self.lengths[i]] = 0;
                    }
                }
            }
            _ => {}
        }
        Action::None
    }
    fn password_index(&self) -> Option<usize> {
        match (self.page, self.focus) {
            (Page::Create, 1..=2) => Some(self.focus - 1),
            (Page::Reset, 0..=1) => Some(self.focus),
            _ => None,
        }
    }
    /// Returns true only when the successful operation revoked the caller's session.
    pub fn perform<D: Device>(
        &mut self,
        service: &mut Service<'_, '_, '_, D>,
        session: &Session,
        action: Action,
        entropy: &mut impl Entropy,
        workspace: &mut [argon2::Block],
        now: u32,
    ) -> Result<bool> {
        let actor = service.profile(session)?;
        if !actor.administrator {
            return Err(accounts::DENIED);
        }
        // Enforce authority checks even for calls that did not originate from input().
        if !matches!(
            (self.page, action),
            (Page::Create, Action::Create)
                | (Page::Reset, Action::Reset)
                | (
                    Page::Confirm(Change::Enabled),
                    Action::Change(Change::Enabled)
                )
                | (Page::Confirm(Change::Role), Action::Change(Change::Role))
                | (
                    Page::Confirm(Change::Remove),
                    Action::Change(Change::Remove)
                )
        ) {
            return Err(accounts::DENIED);
        }
        let target = self.profiles[self.selected];
        let mut current = [EMPTY; accounts::MAX_USERS];
        let count = service.list(session, &mut current)?;
        if action == Action::Create {
            if !accounts::name_valid(&self.name[..self.name_len])
                || !accounts::password_valid(&self.passwords[0][..self.lengths[0]])
                || self.passwords[0][..self.lengths[0]] != self.passwords[1][..self.lengths[1]]
            {
                return Err(accounts::DENIED);
            }
            if count == accounts::MAX_USERS
                || current[..count]
                    .iter()
                    .any(|u| u.name[..u.name_len] == self.name[..self.name_len])
            {
                self.clear();
                self.focus = 0;
                self.message =
                    b"That username already exists, or the account limit has been reached.";
                return Ok(false);
            }
            service.create(
                session,
                &self.name[..self.name_len],
                &self.passwords[0][..self.lengths[0]],
                self.administrator,
                entropy,
                workspace,
                now,
            )?;
        } else {
            if !current[..count].iter().any(|u| {
                u.uid == target.uid
                    && u.name == target.name
                    && u.name_len == target.name_len
                    && u.enabled == target.enabled
                    && u.administrator == target.administrator
            }) {
                return Err(accounts::DENIED);
            }
            let removes_admin = matches!(action, Action::Change(Change::Remove))
                || matches!(action, Action::Change(Change::Enabled)) && target.enabled
                || matches!(action, Action::Change(Change::Role)) && target.administrator;
            if target.enabled
                && target.administrator
                && removes_admin
                && current[..count]
                    .iter()
                    .filter(|u| u.enabled && u.administrator)
                    .count()
                    == 1
            {
                self.back();
                self.message = b"Keep at least one enabled administrator account.";
                return Ok(false);
            }
            let name = &target.name[..target.name_len];
            match action {
                Action::Reset => {
                    if !accounts::password_valid(&self.passwords[0][..self.lengths[0]])
                        || self.passwords[0][..self.lengths[0]]
                            != self.passwords[1][..self.lengths[1]]
                    {
                        return Err(accounts::DENIED);
                    }
                    service.reset_password(
                        session,
                        name,
                        &self.passwords[0][..self.lengths[0]],
                        entropy,
                        workspace,
                        now,
                    )?;
                }
                Action::Change(Change::Enabled) => {
                    service.set_access(session, name, !target.enabled, target.administrator, now)?
                }
                Action::Change(Change::Role) => {
                    service.set_access(session, name, target.enabled, !target.administrator, now)?
                }
                Action::Change(Change::Remove) => service.remove(session, name, now)?,
                _ => return Err(accounts::DENIED),
            }
            if target.uid == actor.uid {
                self.back();
                return Ok(true);
            }
        }
        self.back();
        self.load(service, session)?;
        self.message = b"Account updated.";
        Ok(false)
    }
    pub fn hit(&self, x: usize, y: usize, w: usize, h: usize) -> Option<Key> {
        if w < 1920 || h < 1080 {
            return None;
        }
        match self.page {
            Page::List => {
                if (700..770).contains(&y) {
                    if (90..270).contains(&x) {
                        return Some(Key::PageUp);
                    }
                    if (310..490).contains(&x) {
                        return Some(Key::PageDown);
                    }
                }
                if (90..890).contains(&x) && (240..640).contains(&y) {
                    return Some(Key::Focus(100 + (y - 240) / 50));
                }
                for (i, top) in [230, 330, 430, 530, 630, 850].iter().enumerate() {
                    if (1000..1700).contains(&x) && (*top..*top + 70).contains(&y) {
                        return Some(Key::Focus(i));
                    }
                }
            }
            Page::Create | Page::Reset => {
                let create = self.page == Page::Create;
                let n = if create { 3 } else { 2 };
                for i in 0..n {
                    if (180..820).contains(&x) && (290 + i * 120..354 + i * 120).contains(&y) {
                        return Some(Key::Focus(i));
                    }
                }
                if create && (180..820).contains(&x) && (620..690).contains(&y) {
                    return Some(Key::Focus(3));
                }
                if (720..790).contains(&y) {
                    if (180..580).contains(&x) {
                        return Some(Key::Focus(if create { 4 } else { 2 }));
                    }
                    if (620..820).contains(&x) {
                        return Some(Key::Focus(if create { 5 } else { 3 }));
                    }
                }
            }
            Page::Confirm(_) => {
                if (600..670).contains(&y) {
                    if (180..580).contains(&x) {
                        return Some(Key::Focus(0));
                    }
                    if (620..820).contains(&x) {
                        return Some(Key::Focus(1));
                    }
                }
            }
        }
        None
    }
    pub fn render(&self, c: &mut impl Canvas) {
        View {
            profiles: &self.profiles,
            count: self.count,
            selected: self.selected,
            focus: self.focus,
            page: self.page,
            name: &self.name,
            name_len: self.name_len,
            lengths: self.lengths,
            administrator: self.administrator,
            message: self.message,
        }
        .render(c);
    }
}
// This rendering boundary intentionally cannot contain password bytes.
struct View<'a> {
    profiles: &'a [Profile; accounts::MAX_USERS],
    count: usize,
    selected: usize,
    focus: usize,
    page: Page,
    name: &'a [u8; 32],
    name_len: usize,
    lengths: [usize; 2],
    administrator: bool,
    message: &'static [u8],
}
impl View<'_> {
    fn render(&self, c: &mut impl Canvas) {
        let (w, h) = c.size();
        if w < 1920 || h < 1080 {
            return;
        }
        c.rect(0, 0, w, h, crate::ui::SIDE);
        crate::ui::rounded(c, 60, 90, 1800, 900, 16, crate::ui::PAPER);
        text(c, 90, 115, b"Manage local accounts", 3, crate::ui::INK);
        match self.page {
            Page::List => {
                for (row, p) in self.profiles
                    [self.selected / 8 * 8..self.count.min(self.selected / 8 * 8 + 8)]
                    .iter()
                    .enumerate()
                {
                    let index = self.selected / 8 * 8 + row;
                    let y = 240 + row * 50;
                    c.rect(
                        90,
                        y,
                        800,
                        46,
                        if index == self.selected {
                            crate::ui::SELECT
                        } else {
                            crate::ui::PAPER
                        },
                    );
                    crate::ui::label(
                        c,
                        110,
                        y + 12,
                        &p.name[..p.name_len],
                        18,
                        crate::ui::INK,
                        390,
                    );
                    text(
                        c,
                        520,
                        y + 14,
                        if p.administrator {
                            b"Admin"
                        } else {
                            b"Standard"
                        },
                        2,
                        crate::ui::TEAL,
                    );
                    text(
                        c,
                        680,
                        y + 14,
                        if p.enabled { b"Enabled" } else { b"Disabled" },
                        2,
                        crate::ui::MUTED,
                    );
                }
                for (i, (y, label)) in [
                    (230, b"Create account".as_slice()),
                    (330, b"Reset password"),
                    (
                        430,
                        if self.profiles[self.selected].enabled {
                            b"Disable account"
                        } else {
                            b"Enable account"
                        },
                    ),
                    (
                        530,
                        if self.profiles[self.selected].administrator {
                            b"Make standard user"
                        } else {
                            b"Make administrator"
                        },
                    ),
                    (630, b"Remove account"),
                    (850, b"Back to Settings"),
                ]
                .iter()
                .enumerate()
                {
                    button(c, 1000, *y, 700, label, self.focus == i);
                }
                button(c, 90, 700, 180, b"Previous", false);
                button(c, 310, 700, 180, b"Next", false);
                text(
                    c,
                    90,
                    805,
                    b"Select an account, then choose an action.",
                    2,
                    crate::ui::MUTED,
                );
            }
            Page::Create | Page::Reset => {
                let create = self.page == Page::Create;
                text(
                    c,
                    180,
                    190,
                    if create {
                        b"Create local account"
                    } else {
                        b"Reset password for"
                    },
                    3,
                    crate::ui::INK,
                );
                if !create {
                    let p = self.profiles[self.selected];
                    text(c, 180, 230, &p.name[..p.name_len], 2, crate::ui::TEAL);
                }
                for i in 0usize..if create { 3 } else { 2 } {
                    let y = 290 + i * 120;
                    let name = create && i == 0;
                    let pi = if create { i.saturating_sub(1) } else { i };
                    text(
                        c,
                        180,
                        y - 28,
                        if name {
                            b"Username"
                        } else if pi == 0 {
                            b"Password (15-128 characters)"
                        } else {
                            b"Confirm password"
                        },
                        2,
                        crate::ui::MUTED,
                    );
                    c.rect(
                        180,
                        y,
                        640,
                        64,
                        if self.focus == i {
                            crate::ui::TEAL
                        } else {
                            crate::ui::SELECT
                        },
                    );
                    c.rect(182, y + 2, 636, 60, crate::ui::PAPER);
                    if name {
                        text(
                            c,
                            200,
                            y + 23,
                            &self.name[..self.name_len],
                            2,
                            crate::ui::INK,
                        );
                    } else {
                        for n in 0..self.lengths[pi].min(46) {
                            c.rect(200 + n * 12, y + 28, 5, 5, crate::ui::INK);
                        }
                    }
                }
                if create {
                    button(
                        c,
                        180,
                        620,
                        640,
                        if self.administrator {
                            b"Role: Administrator"
                        } else {
                            b"Role: Standard user"
                        },
                        self.focus == 3,
                    );
                }
                button(
                    c,
                    180,
                    720,
                    400,
                    if create {
                        b"Create account"
                    } else {
                        b"Reset password"
                    },
                    self.focus == if create { 4 } else { 2 },
                );
                button(
                    c,
                    620,
                    720,
                    200,
                    b"Cancel",
                    self.focus == if create { 5 } else { 3 },
                );
            }
            Page::Confirm(change) => {
                let p = self.profiles[self.selected];
                text(c, 180, 240, &p.name[..p.name_len], 3, crate::ui::TEAL);
                text(
                    c,
                    180,
                    330,
                    match change {
                        Change::Enabled => {
                            if p.enabled {
                                b"Disable this account?"
                            } else {
                                b"Enable this account?"
                            }
                        }
                        Change::Role => {
                            if p.administrator {
                                b"Remove administrator access?"
                            } else {
                                b"Grant administrator access?"
                            }
                        }
                        Change::Remove => b"Remove this account?",
                    },
                    3,
                    crate::ui::INK,
                );
                text(
                    c,
                    180,
                    410,
                    if change == Change::Remove {
                        b"The login is removed. The home folder is kept."
                    } else {
                        b"This account will be signed out of existing sessions."
                    },
                    2,
                    crate::ui::MUTED,
                );
                button(c, 180, 600, 400, b"Continue", self.focus == 0);
                button(c, 620, 600, 200, b"Cancel", self.focus == 1);
            }
        }
        text(c, 90, 960, self.message, 2, crate::ui::TEAL);
        crate::ui::taskbar_settings(c);
    }
}
impl Drop for Panel {
    fn drop(&mut self) {
        self.clear();
    }
}
fn button(c: &mut impl Canvas, x: usize, y: usize, w: usize, label: &[u8], focus: bool) {
    use crate::ui;
    ui::rounded(c, x, y, w, 70, 10, if focus { ui::TEAL } else { ui::LINE });
    ui::rounded(c, x + 2, y + 2, w - 4, 66, 9, ui::SIDE);
    ui::label(c, x + 20, y + 22, label, 18, ui::INK, w - 40);
}
#[cfg(test)]
mod tests {
    use super::*;
    fn panel() -> Panel {
        Panel {
            profiles: [EMPTY; accounts::MAX_USERS],
            count: 32,
            selected: 0,
            focus: 0,
            page: Page::List,
            name: [0; 32],
            name_len: 0,
            passwords: [[0; 128]; 2],
            lengths: [0; 2],
            administrator: false,
            message: b"",
        }
    }
    fn type_text(p: &mut Panel, b: &[u8]) {
        for &v in b {
            p.input(Key::Text(v));
        }
    }
    #[test]
    fn bounded_paging_and_confirmation_default_to_cancel() {
        let mut p = panel();
        let next = p.hit(400, 735, 1920, 1080).unwrap();
        assert_eq!(next, Key::PageDown);
        p.input(next);
        assert_eq!(p.selected, 8);
        let previous = p.hit(180, 735, 1920, 1080).unwrap();
        assert_eq!(previous, Key::PageUp);
        p.input(previous);
        assert_eq!(p.selected, 0);
        p.input(next);
        p.input(Key::Focus(107));
        assert_eq!(p.selected, 15);
        for _ in 0..10 {
            p.input(Key::PageDown);
        }
        assert_eq!(p.selected, 31);
        p.input(Key::Focus(4));
        assert_eq!(p.page, Page::Confirm(Change::Remove));
        assert_eq!(p.input(Key::Enter), Action::None);
        assert_eq!(p.page, Page::List);
        p.input(Key::Focus(3));
        assert_eq!(p.input(Key::Focus(0)), Action::Change(Change::Role));
        assert_eq!(p.hit(usize::MAX, usize::MAX, 1920, 1080), None);
        assert_eq!(p.hit(200, 620, 1200, 800), None);
    }
    #[test]
    fn form_mismatch_cancel_and_bounds_clear_secret_bytes() {
        let mut p = panel();
        p.input(Key::Focus(0));
        type_text(&mut p, &[b'n'; 40]);
        assert_eq!(p.name_len, 32);
        p.input(Key::Focus(1));
        type_text(&mut p, &[b'x'; 140]);
        assert_eq!(p.lengths[0], 128);
        p.input(Key::Backspace);
        assert_eq!(p.passwords[0][127], 0);
        p.input(Key::Focus(2));
        type_text(&mut p, b"a different password");
        assert_eq!(p.input(Key::Focus(4)), Action::None);
        assert!(p.passwords.iter().flatten().all(|&b| b == 0));
        p.input(Key::Focus(1));
        type_text(&mut p, b"private typed password");
        p.input(Key::Escape);
        assert!(p.passwords.iter().flatten().all(|&b| b == 0));
        assert_eq!(p.page, Page::List);
        p.input(Key::Focus(1));
        assert_eq!(p.page, Page::Reset);
        type_text(&mut p, b"private typed password");
        p.input(Key::Focus(3));
        assert!(p.passwords.iter().flatten().all(|&b| b == 0));
        assert_eq!(p.page, Page::List);
    }
}
