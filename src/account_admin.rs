//! Bounded administrator UI over the existing local account authority.
use crate::{
    account_form::Key,
    account_screen::{Canvas, text},
    accounts::{self, Entropy, Profile, Service, Session},
    ext4::write::Device,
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
            message: b"SELECT AN ACCOUNT. UP/DOWN TO BROWSE.",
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
        self.message = b"SELECT AN ACCOUNT. UP/DOWN TO BROWSE.";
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
                    self.message = b"NEW ACCOUNTS START WITH A PRIVATE HOME.";
                }
                1 => {
                    self.clear();
                    self.page = Page::Reset;
                    self.focus = 0;
                    self.message = b"RESET REVOKES ALL SESSIONS FOR THIS ACCOUNT.";
                }
                2..=4 => {
                    self.page = Page::Confirm(match self.focus {
                        2 => Change::Enabled,
                        3 => Change::Role,
                        _ => Change::Remove,
                    });
                    self.focus = 1;
                    self.message = b"REVIEW THE SELECTED ACCOUNT BEFORE APPLYING.";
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
                    self.message = b"USE A VALID NAME AND A 15-128 CHARACTER PASSWORD.";
                } else if self.passwords[0][..self.lengths[0]]
                    != self.passwords[1][..self.lengths[1]]
                {
                    self.clear();
                    self.focus = if create { 1 } else { 0 };
                    self.message = b"PASSWORDS DO NOT MATCH. PLEASE RETYPE.";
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
                        self.message = b"PASSWORD LIMIT: 128 CHARACTERS.";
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
                self.message = b"NAME ALREADY EXISTS OR ACCOUNT LIMIT REACHED.";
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
                self.message = b"KEEP AT LEAST ONE ENABLED ADMINISTRATOR.";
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
        self.message = b"ACCOUNT UPDATED.";
        Ok(false)
    }
    pub fn hit(&self, x: usize, y: usize, w: usize, h: usize) -> Option<Key> {
        if w < 1920 || h < 1080 {
            return None;
        }
        match self.page {
            Page::List => {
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
                if create && (180..820).contains(&x) && (620..680).contains(&y) {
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
        c.rect(0, 0, w, h, [6, 6, 8]);
        text(c, 90, 90, b"MANAGE LOCAL ACCOUNTS", 3, [237, 235, 243]);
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
                            [61, 48, 75]
                        } else {
                            [16, 14, 23]
                        },
                    );
                    text(c, 110, y + 14, &p.name[..p.name_len], 2, [237, 235, 243]);
                    text(
                        c,
                        520,
                        y + 14,
                        if p.administrator {
                            b"ADMIN"
                        } else {
                            b"STANDARD"
                        },
                        2,
                        [197, 241, 82],
                    );
                    text(
                        c,
                        680,
                        y + 14,
                        if p.enabled { b"ENABLED" } else { b"DISABLED" },
                        2,
                        [155, 148, 170],
                    );
                }
                for (i, (y, label)) in [
                    (230, b"CREATE ACCOUNT".as_slice()),
                    (330, b"RESET PASSWORD"),
                    (
                        430,
                        if self.profiles[self.selected].enabled {
                            b"DISABLE ACCOUNT"
                        } else {
                            b"ENABLE ACCOUNT"
                        },
                    ),
                    (
                        530,
                        if self.profiles[self.selected].administrator {
                            b"MAKE STANDARD USER"
                        } else {
                            b"MAKE ADMINISTRATOR"
                        },
                    ),
                    (630, b"REMOVE ACCOUNT"),
                    (850, b"BACK TO SETTINGS"),
                ]
                .iter()
                .enumerate()
                {
                    button(c, 1000, *y, 700, label, self.focus == i);
                }
                text(
                    c,
                    90,
                    710,
                    b"UP/DOWN: SELECT. PAGE UP/DOWN: MORE ACCOUNTS.",
                    2,
                    [155, 148, 170],
                );
            }
            Page::Create | Page::Reset => {
                let create = self.page == Page::Create;
                text(
                    c,
                    180,
                    190,
                    if create {
                        b"CREATE LOCAL ACCOUNT"
                    } else {
                        b"RESET PASSWORD FOR"
                    },
                    3,
                    [237, 235, 243],
                );
                if !create {
                    let p = self.profiles[self.selected];
                    text(c, 180, 230, &p.name[..p.name_len], 2, [197, 241, 82]);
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
                            b"USERNAME"
                        } else if pi == 0 {
                            b"PASSWORD (15-128 CHARACTERS)"
                        } else {
                            b"CONFIRM PASSWORD"
                        },
                        2,
                        [155, 148, 170],
                    );
                    c.rect(
                        180,
                        y,
                        640,
                        64,
                        if self.focus == i {
                            [197, 241, 82]
                        } else {
                            [61, 48, 75]
                        },
                    );
                    c.rect(182, y + 2, 636, 60, [16, 14, 23]);
                    if name {
                        text(
                            c,
                            200,
                            y + 23,
                            &self.name[..self.name_len],
                            2,
                            [237, 235, 243],
                        );
                    } else {
                        for n in 0..self.lengths[pi].min(46) {
                            c.rect(200 + n * 12, y + 28, 5, 5, [237, 235, 243]);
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
                            b"ROLE: ADMINISTRATOR"
                        } else {
                            b"ROLE: STANDARD USER"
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
                        b"CREATE ACCOUNT"
                    } else {
                        b"RESET PASSWORD"
                    },
                    self.focus == if create { 4 } else { 2 },
                );
                button(
                    c,
                    620,
                    720,
                    200,
                    b"CANCEL",
                    self.focus == if create { 5 } else { 3 },
                );
            }
            Page::Confirm(change) => {
                let p = self.profiles[self.selected];
                text(c, 180, 240, &p.name[..p.name_len], 3, [197, 241, 82]);
                text(
                    c,
                    180,
                    330,
                    match change {
                        Change::Enabled => {
                            if p.enabled {
                                b"DISABLE THIS ACCOUNT?"
                            } else {
                                b"ENABLE THIS ACCOUNT?"
                            }
                        }
                        Change::Role => {
                            if p.administrator {
                                b"REMOVE ADMINISTRATOR ACCESS?"
                            } else {
                                b"GRANT ADMINISTRATOR ACCESS?"
                            }
                        }
                        Change::Remove => b"REMOVE THIS ACCOUNT?",
                    },
                    3,
                    [237, 235, 243],
                );
                text(
                    c,
                    180,
                    410,
                    if change == Change::Remove {
                        b"HOME FOLDER IS RETAINED. THE LOGIN IS REMOVED."
                    } else {
                        b"EXISTING SESSIONS FOR THIS ACCOUNT ARE REVOKED."
                    },
                    2,
                    [155, 148, 170],
                );
                button(c, 180, 600, 400, b"CONFIRM", self.focus == 0);
                button(c, 620, 600, 200, b"CANCEL", self.focus == 1);
            }
        }
        text(c, 90, 960, self.message, 2, [197, 241, 82]);
    }
}
impl Drop for Panel {
    fn drop(&mut self) {
        self.clear();
    }
}
fn button(c: &mut impl Canvas, x: usize, y: usize, w: usize, label: &[u8], focus: bool) {
    c.rect(
        x,
        y,
        w,
        70,
        if focus {
            [197, 241, 82]
        } else {
            [133, 66, 163]
        },
    );
    c.rect(x + 2, y + 2, w - 4, 66, [16, 14, 23]);
    text(c, x + 20, y + 26, label, 2, [237, 235, 243]);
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
        p.input(Key::PageDown);
        assert_eq!(p.selected, 8);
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
