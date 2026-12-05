//! Bounded USB boot descriptors and report decoding. No allocation or DMA access.
use crate::account_form::Key;
type Result<T> = core::result::Result<T, &'static [u8]>;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Keyboard,
    Mouse,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Endpoint {
    pub kind: Kind,
    pub configuration: u8,
    pub interface: u8,
    pub address: u8,
    pub packet: u16,
    pub interval: u8,
}
pub fn configuration(bytes: &[u8]) -> Result<Endpoint> {
    if bytes.len() < 9 || bytes[0] != 9 || bytes[1] != 2 {
        return Err(b"invalid USB configuration header");
    }
    let total = u16::from_le_bytes([bytes[2], bytes[3]]) as usize;
    if total != bytes.len() || total > 256 || bytes[4] == 0 || bytes[5] == 0 || bytes[7] & 128 == 0
    {
        return Err(b"invalid USB configuration bounds");
    }
    let mut at = 9;
    let mut interface = None;
    let mut endpoint = None;
    while at < total {
        if total - at < 2 {
            return Err(b"truncated USB descriptor");
        }
        let n = bytes[at] as usize;
        if n < 2 || n > total - at {
            return Err(b"invalid USB descriptor length");
        }
        let d = &bytes[at..at + n];
        if d[1] == 4 {
            if n != 9 {
                return Err(b"invalid USB interface");
            }
            interface = if d[3] == 0 && d[4] == 1 && d[5] == 3 && d[6] == 1 {
                match d[7] {
                    1 => Some((d[2], Kind::Keyboard)),
                    2 => Some((d[2], Kind::Mouse)),
                    _ => None,
                }
            } else {
                None
            };
        } else if d[1] == 5 && interface.is_some() {
            if n != 7 || d[2] & 0xf0 != 0x80 || d[2] & 15 == 0 || d[3] != 3 || d[6] == 0 {
                return Err(b"unsupported USB HID endpoint");
            }
            let packet = u16::from_le_bytes([d[4], d[5]]);
            let (iface, kind) = interface.unwrap();
            if !(if kind == Kind::Keyboard { 8 } else { 3 }..=64).contains(&packet)
                || endpoint.is_some()
            {
                return Err(b"ambiguous or oversized USB HID endpoint");
            }
            endpoint = Some(Endpoint {
                kind,
                configuration: bytes[5],
                interface: iface,
                address: d[2],
                packet,
                interval: d[6],
            });
        }
        at += n;
    }
    endpoint.ok_or(b"no supported USB boot interface")
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Key(Key),
    Pointer { dx: i16, dy: i16, buttons: u8 },
}
#[derive(Default)]
pub struct Keyboard {
    previous: [u8; 6],
    caps: bool,
}
impl Keyboard {
    pub fn report(&mut self, bytes: &[u8]) -> Result<[Option<Event>; 6]> {
        if bytes.len() < 8 || bytes[1] != 0 {
            return Err(b"invalid USB boot keyboard report");
        }
        let keys: [u8; 6] = bytes[2..8].try_into().unwrap();
        let mut result = [None; 6];
        // Rollover/error reports carry no usable key information.
        if keys.iter().any(|&k| (1..=3).contains(&k)) {
            return Ok(result);
        }
        for (i, &k) in keys.iter().enumerate() {
            if k != 0 && keys[..i].contains(&k) {
                return Err(b"duplicate USB key usage");
            }
        }
        let new_caps = keys.contains(&0x39) && !self.previous.contains(&0x39);
        if new_caps {
            self.caps = !self.caps;
        }
        if bytes[0] & 0xcc != 0 {
            self.previous = keys;
            return Ok(result);
        }
        let shift = bytes[0] & 0x22 != 0;
        let control = bytes[0] & 0x11 != 0;
        for (i, &k) in keys.iter().enumerate() {
            if k == 0 || self.previous.contains(&k) {
                continue;
            }
            let key = match k {
                0x52 => Some(Key::Up),
                0x51 => Some(Key::Down),
                0x4b => Some(Key::PageUp),
                0x4e => Some(Key::PageDown),
                0x4a => Some(Key::Home),
                0x28 => Some(Key::Enter),
                0x29 => Some(Key::Escape),
                0x2a => Some(Key::Backspace),
                0x2b => Some(Key::Tab(shift)),
                0x43 => Some(Key::FinishTest),
                0x3a => Some(Key::Applications),
                0x3b => Some(Key::Lock),
                0x04..=0x1d => {
                    let c = b'a' + k - 4;
                    if control {
                        if c == b'u' { Some(Key::Clear) } else { None }
                    } else {
                        Some(Key::Text(if shift ^ self.caps {
                            c.to_ascii_uppercase()
                        } else {
                            c
                        }))
                    }
                }
                0x1e..=0x27 => Some(Key::Text(if shift {
                    b"!@#$%^&*()"[(k - 0x1e) as usize]
                } else {
                    b"1234567890"[(k - 0x1e) as usize]
                })),
                0x2c => Some(Key::Text(b' ')),
                0x2d..=0x38 => {
                    let p = if shift {
                        b"_+{}|~:\"~<>?"
                    } else {
                        b"-=[]\\#;'`,./"
                    };
                    Some(Key::Text(p[(k - 0x2d) as usize]))
                }
                _ => None,
            };
            result[i] = key.map(Event::Key);
        }
        self.previous = keys;
        Ok(result)
    }
}
pub fn mouse(bytes: &[u8]) -> Result<Event> {
    if bytes.len() < 3 {
        return Err(b"short USB boot mouse report");
    }
    Ok(Event::Pointer {
        dx: i16::from(bytes[1] as i8),
        dy: i16::from(bytes[2] as i8),
        buttons: bytes[0] & 7,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keyboard_press_release_rollover_and_modifiers() {
        let mut d = Keyboard::default();
        let mut r = [0; 8];
        r[2] = 4;
        assert_eq!(d.report(&r).unwrap()[0], Some(Event::Key(Key::Text(b'a'))));
        assert!(d.report(&r).unwrap().iter().all(Option::is_none));
        d.report(&[0; 8]).unwrap();
        r[0] = 2;
        assert_eq!(d.report(&r).unwrap()[0], Some(Event::Key(Key::Text(b'A'))));
        r[2] = 1;
        assert!(d.report(&r).unwrap().iter().all(Option::is_none));
        assert!(d.report(&[0]).is_err());
    }
    #[test]
    fn signed_mouse_and_button_mask() {
        assert_eq!(
            mouse(&[255, 255, 128, 77]).unwrap(),
            Event::Pointer {
                dx: -1,
                dy: -128,
                buttons: 7
            }
        );
        assert!(mouse(&[0, 1]).is_err());
    }
    #[test]
    fn descriptor_bounds() {
        let mut b = [
            9, 2, 25, 0, 1, 1, 0, 128, 50, 9, 4, 0, 0, 1, 3, 1, 1, 0, 7, 5, 129, 3, 8, 0, 10,
        ];
        assert_eq!(configuration(&b).unwrap().kind, Kind::Keyboard);
        for n in 0..b.len() {
            assert!(configuration(&b[..n]).is_err());
        }
        b[18] = 0;
        assert!(configuration(&b).is_err());
    }
}

#[cfg(test)]
mod hostile_tests {
    use super::*;
    #[test]
    fn bounded_descriptor_and_usage_mutations_never_panic() {
        let base = [
            9, 2, 25, 0, 1, 1, 0, 128, 50, 9, 4, 0, 0, 1, 3, 1, 1, 0, 7, 5, 129, 3, 8, 0, 10,
        ];
        for at in 0..base.len() {
            for value in 0..=255 {
                let mut b = base;
                b[at] = value;
                let _ = configuration(&b);
            }
        }
        for usage in 0..=255 {
            for modifier in 0..=255 {
                let mut keys = Keyboard::default();
                let mut r = [0; 8];
                r[0] = modifier;
                r[2] = usage;
                let _ = keys.report(&r);
            }
        }
    }
    #[test]
    fn caps_control_and_punctuation_are_separate_from_modifiers() {
        let mut keys = Keyboard::default();
        let mut r = [0; 8];
        r[2] = 0x39;
        keys.report(&r).unwrap();
        keys.report(&[0; 8]).unwrap();
        r[2] = 4;
        assert_eq!(
            keys.report(&r).unwrap()[0],
            Some(Event::Key(Key::Text(b'A')))
        );
        keys.report(&[0; 8]).unwrap();
        r[0] = 2;
        r[2] = 0x1e;
        assert_eq!(
            keys.report(&r).unwrap()[0],
            Some(Event::Key(Key::Text(b'!')))
        );
        keys.report(&[0; 8]).unwrap();
        r[0] = 1;
        r[2] = 0x18;
        assert_eq!(keys.report(&r).unwrap()[0], Some(Event::Key(Key::Clear)));
        keys.report(&[0; 8]).unwrap();
        r[0] = 4;
        r[2] = 4;
        assert!(keys.report(&r).unwrap().iter().all(Option::is_none));
    }
}

#[cfg(test)]
mod launcher_key_tests {
    use super::*;
    #[test]
    fn f1_is_edge_triggered() {
        let mut k = Keyboard::default();
        let report = [0, 0, 0x3a, 0, 0, 0, 0, 0];
        assert_eq!(
            k.report(&report).unwrap()[0],
            Some(Event::Key(Key::Applications))
        );
        assert!(k.report(&report).unwrap().iter().all(Option::is_none));
        k.report(&[0; 8]).unwrap();
        assert_eq!(
            k.report(&report).unwrap()[0],
            Some(Event::Key(Key::Applications))
        );
    }
}

#[cfg(test)]
mod lock_key_tests {
    use super::*;
    #[test]
    fn f2_boot_report_is_edge_triggered() {
        let mut k = Keyboard::default();
        let r = [0, 0, 0x3b, 0, 0, 0, 0, 0];
        assert_eq!(k.report(&r).unwrap()[0], Some(Event::Key(Key::Lock)));
        assert!(k.report(&r).unwrap().iter().all(Option::is_none));
        k.report(&[0; 8]).unwrap();
        assert_eq!(k.report(&r).unwrap()[0], Some(Event::Key(Key::Lock)));
    }
}
