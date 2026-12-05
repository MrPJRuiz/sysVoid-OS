//! Exercise the real administrative panel against the account authority.
use crate::{
    Result,
    account_admin::{Action, Panel},
    account_form::Key,
    accounts::*,
    ext4::write::Device,
};
fn text(p: &mut Panel, b: &[u8]) {
    for &v in b {
        p.input(Key::Text(v));
    }
}
fn create(p: &mut Panel, name: &[u8], password: &[u8]) -> Action {
    p.input(Key::Focus(0));
    text(p, name);
    p.input(Key::Focus(1));
    text(p, password);
    p.input(Key::Focus(2));
    text(p, password);
    p.input(Key::Focus(4))
}
fn change(p: &mut Panel, button: usize) -> Action {
    p.input(Key::Focus(button));
    p.input(Key::Focus(0))
}
pub fn scenario<D: Device>(
    s: &mut Service<'_, '_, '_, D>,
    e: &mut impl Entropy,
    w: &mut [argon2::Block],
    now: u32,
) -> Result<()> {
    const OLD: &[u8] = b"correct horse sysvoid battery";
    const NEW: &[u8] = b"another private passphrase";
    let admin = s.login(b"pj", OLD, w, 1)?;
    let mut p = Panel::new(s, &admin)?;
    for button in [2, 3, 4] {
        let a = change(&mut p, button);
        assert!(!p.perform(s, &admin, a, e, w, now)?);
        assert!(s.profile(&admin)?.administrator);
    }
    let a = create(&mut p, b"localtest", NEW);
    assert_eq!(a, Action::Create);
    assert!(!p.perform(s, &admin, a, e, w, now)?);
    let guest = s.login(b"localtest", NEW, w, 2)?;
    assert_eq!(s.profile(&guest)?.uid, 1001);
    assert!(!s.profile(&guest)?.administrator);
    assert!(Panel::new(s, &guest).is_err());
    let a = create(&mut p, b"localtest", NEW);
    assert!(!p.perform(s, &admin, a, e, w, now)?);
    assert!(s.credentials(&guest).is_ok());
    p.input(Key::Escape);
    p.input(Key::Focus(101));
    p.input(Key::Focus(4));
    assert_eq!(p.input(Key::Enter), Action::None);
    assert!(s.credentials(&guest).is_ok());
    p.input(Key::Focus(1));
    text(&mut p, OLD);
    p.input(Key::Focus(1));
    text(&mut p, OLD);
    let a = p.input(Key::Focus(2));
    assert_eq!(a, Action::Reset);
    assert!(!p.perform(s, &admin, a, e, w, now)?);
    assert!(s.credentials(&guest).is_err());
    assert!(s.login(b"localtest", NEW, w, 3).is_err());
    let guest = s.login(b"localtest", OLD, w, 4)?;
    let a = change(&mut p, 2);
    assert!(!p.perform(s, &admin, a, e, w, now)?);
    assert!(s.credentials(&guest).is_err());
    assert!(s.login(b"localtest", OLD, w, 5).is_err());
    let a = change(&mut p, 2);
    assert!(!p.perform(s, &admin, a, e, w, now)?);
    let a = change(&mut p, 3);
    assert!(!p.perform(s, &admin, a, e, w, now)?);
    let promoted = s.login(b"localtest", OLD, w, 6)?;
    assert!(s.profile(&promoted)?.administrator);
    let a = change(&mut p, 3);
    assert!(!p.perform(s, &admin, a, e, w, now)?);
    assert!(s.credentials(&promoted).is_err());
    let a = change(&mut p, 4);
    assert!(!p.perform(s, &admin, a, e, w, now)?);
    assert!(s.login(b"localtest", OLD, w, 7).is_err());
    let a = create(&mut p, b"localtest", NEW);
    p.input(Key::Focus(3));
    assert!(!p.perform(s, &admin, a, e, w, now)?);
    let guest = s.login(b"localtest", NEW, w, 8)?;
    assert_eq!(s.profile(&guest)?.uid, 1002);
    assert!(s.profile(&guest)?.administrator);
    p.input(Key::Focus(100));
    let a = change(&mut p, 3);
    assert!(p.perform(s, &admin, a, e, w, now)?);
    assert!(s.credentials(&admin).is_err());
    let standard = s.login(b"pj", OLD, w, 9)?;
    assert!(!s.profile(&standard)?.administrator);
    assert!(Panel::new(s, &standard).is_err());
    assert!(p.perform(s, &standard, Action::Create, e, w, now).is_err());
    let admin = s.login(b"localtest", NEW, w, 10)?;
    assert!(s.profile(&admin)?.administrator);
    Ok(())
}
pub fn mutation<D: Device>(
    s: &mut Service<'_, '_, '_, D>,
    e: &mut impl Entropy,
    w: &mut [argon2::Block],
    now: u32,
    operation: &str,
) -> Result<()> {
    let admin = s.login(b"pj", b"correct horse sysvoid battery", w, 1)?;
    let mut p = Panel::new(s, &admin)?;
    p.input(Key::Focus(101));
    let a = if operation == "admin-reset" {
        p.input(Key::Focus(1));
        text(&mut p, b"correct horse sysvoid battery");
        p.input(Key::Focus(1));
        text(&mut p, b"correct horse sysvoid battery");
        p.input(Key::Focus(2))
    } else {
        change(
            &mut p,
            match operation {
                "admin-disable" => 2,
                "admin-role" => 3,
                "admin-remove" => 4,
                _ => return Err(b"unknown administrative test operation"),
            },
        )
    };
    assert!(!p.perform(s, &admin, a, e, w, now)?);
    Ok(())
}
