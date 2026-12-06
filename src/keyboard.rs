//! QEMU development i8042 keyboard and translated US set-1 decoder.
use crate::account_form::Key;
#[derive(Default)]
pub struct Decoder {
    left: bool,
    right: bool,
    caps: bool,
    caps_down: bool,
    extended: bool,
    pause: u8,
    control: bool,
    applications_down: bool,
    lock_down: bool,
}
impl Decoder {
    pub fn feed(&mut self, b: u8) -> Option<Key> {
        if self.pause > 0 {
            self.pause -= 1;
            return None;
        }
        if b == 0xe1 {
            self.pause = 5;
            return None;
        }
        if b == 0xe0 {
            self.extended = true;
            return None;
        }
        if self.extended {
            self.extended = false;
            if b & 128 == 0 {
                return match b {
                    0x48 => Some(Key::Up),
                    0x50 => Some(Key::Down),
                    0x49 => Some(Key::PageUp),
                    0x51 => Some(Key::PageDown),
                    0x47 => Some(Key::Home),
                    _ => None,
                };
            }
            return None;
        }
        let release = b & 128 != 0;
        let code = b & 127;
        match code {
            0x2a => {
                self.left = !release;
                return None;
            }
            0x36 => {
                self.right = !release;
                return None;
            }
            0x1d => {
                self.control = !release;
                return None;
            }
            0x3c => {
                let pressed = !release && !self.lock_down;
                self.lock_down = !release;
                return if pressed { Some(Key::Lock) } else { None };
            }
            0x3b => {
                let pressed = !release && !self.applications_down;
                self.applications_down = !release;
                return if pressed {
                    Some(Key::Applications)
                } else {
                    None
                };
            }
            0x3a => {
                if !release && !self.caps_down {
                    self.caps = !self.caps;
                }
                self.caps_down = !release;
                return None;
            }
            _ => {}
        }
        if release {
            return None;
        }
        let shift = self.left || self.right;
        match code {
            1 => return Some(Key::Escape),
            0x0e => return Some(Key::Backspace),
            0x0f => return Some(Key::Tab(shift)),
            0x1c => return Some(Key::Enter),
            0x44 => return Some(Key::FinishTest),
            _ => {}
        }
        let plain = match code {
            0x02..=0x0d => b"1234567890-="[(code - 2) as usize],
            0x10..=0x1b => b"qwertyuiop[]"[(code - 0x10) as usize],
            0x1e..=0x28 => b"asdfghjkl;'"[(code - 0x1e) as usize],
            0x29 => b'`',
            0x2b => b'\\',
            0x2c..=0x35 => b"zxcvbnm,./"[(code - 0x2c) as usize],
            0x39 => b' ',
            _ => return None,
        };
        if self.control {
            return if plain == b'u' {
                Some(Key::Clear)
            } else {
                None
            };
        }
        let value = if plain.is_ascii_lowercase() {
            if shift ^ self.caps {
                plain.to_ascii_uppercase()
            } else {
                plain
            }
        } else if shift {
            match plain {
                b'1' => b'!',
                b'2' => b'@',
                b'3' => b'#',
                b'4' => b'$',
                b'5' => b'%',
                b'6' => b'^',
                b'7' => b'&',
                b'8' => b'*',
                b'9' => b'(',
                b'0' => b')',
                b'-' => b'_',
                b'=' => b'+',
                b'[' => b'{',
                b']' => b'}',
                b';' => b':',
                b'\'' => b'"',
                b'`' => b'~',
                b'\\' => b'|',
                b',' => b'<',
                b'.' => b'>',
                b'/' => b'?',
                _ => plain,
            }
        } else {
            plain
        };
        Some(Key::Text(value))
    }
}
#[cfg(target_os = "uefi")]
mod device {
    use super::*;
    use core::arch::asm;
    fn input(p: u16) -> u8 {
        let b: u8;
        unsafe {
            asm!("in al,dx",in("dx")p,out("al")b,options(nomem,nostack,preserves_flags));
        }
        b
    }
    fn output(p: u16, b: u8) {
        unsafe {
            asm!("out dx,al",in("dx")p,in("al")b,options(nomem,nostack,preserves_flags));
        }
    }
    fn send(p: u16, b: u8) -> Result<(), &'static [u8]> {
        for _ in 0..100000 {
            let s = input(0x64);
            if s == 255 {
                break;
            }
            if s & 2 == 0 {
                output(p, b);
                return Ok(());
            }
            core::hint::spin_loop();
        }
        Err(b"keyboard controller unavailable")
    }
    fn receive() -> Result<u8, &'static [u8]> {
        for _ in 0..100000 {
            let s = input(0x64);
            if s == 255 {
                break;
            }
            if s & 1 != 0 {
                let b = input(0x60);
                if s & 0xe0 == 0 {
                    return Ok(b);
                }
            }
            core::hint::spin_loop();
        }
        Err(b"keyboard response timeout")
    }
    fn command(b: u8) -> Result<(), &'static [u8]> {
        send(0x60, b)?;
        if receive()? != 0xfa {
            return Err(b"keyboard command rejected");
        }
        Ok(())
    }
    pub struct Keyboard {
        decoder: Decoder,
    }
    impl Keyboard {
        pub fn new() -> Result<Self, &'static [u8]> {
            send(0x64, 0xad)?;
            send(0x64, 0xa7)?;
            for _ in 0..256 {
                if input(0x64) & 1 == 0 {
                    break;
                }
                input(0x60);
            }
            send(0x64, 0x20)?;
            let config = receive()?;
            send(0x64, 0x60)?;
            send(0x60, (config | 0x40) & !0x13)?;
            send(0x64, 0xae)?;
            command(0xf5)?;
            command(0xf0)?;
            command(2)?;
            command(0xf4)?;
            Ok(Self {
                decoder: Decoder::default(),
            })
        }
        // Switch to the mouse phase of the guarded input probe. The same
        // i8042 owner demultiplexes auxiliary bytes; no concurrent reader.
        #[cfg(feature = "win32-mouse-self-test")]
        pub fn enable_mouse(&mut self)->Result<(),&'static [u8]>{
            send(0x64,0xad)?;
            for _ in 0..256{if input(0x64)&1==0{break;}input(0x60);}
            send(0x64,0x20)?;
            let config=receive()?;
            send(0x64,0x60)?;
            send(0x60,config&!0x22)?;
            send(0x64,0xa8)?;
            for command in [0xf6,0xf4]{
                send(0x64,0xd4)?;send(0x60,command)?;
                let mut ack=false;
                for _ in 0..100000{
                    let s=input(0x64);
                    if s==255{break;}
                    if s&1!=0{
                        let b=input(0x60);
                        if s&0xe0==0x20{
                            if b!=0xfa{return Err(b"PS/2 mouse command refused");}
                            ack=true;break;
                        }
                    }
                    core::hint::spin_loop();
                }
                if !ack{return Err(b"PS/2 mouse response timeout");}
            }
            Ok(())
        }
        #[cfg(feature = "win32-mouse-self-test")]
        pub fn poll_mouse(&mut self,decoder:&mut crate::ps2_mouse::Decoder)->Option<crate::ps2_mouse::Packet>{
            let s=input(0x64);
            if s==255||s&1==0{return None;}
            let b=input(0x60);
            if s&0x20==0{return None;}
            if s&0xc0!=0{decoder.reset();return None;}
            decoder.feed(b)
        }
        pub fn poll(&mut self) -> Option<Key> {
            let s = input(0x64);
            if s == 255 || s & 1 == 0 {
                return None;
            }
            let b = input(0x60);
            if s & 0xe0 != 0 {
                return None;
            }
            self.decoder.feed(b)
        }
    }
}
#[cfg(target_os = "uefi")]
pub use device::Keyboard;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn modifiers_prefixes() {
        let mut d = Decoder::default();
        assert_eq!(d.feed(0x1e), Some(Key::Text(b'a')));
        assert_eq!(d.feed(0x9e), None);
        d.feed(0x2a);
        assert_eq!(d.feed(0x1e), Some(Key::Text(b'A')));
        d.feed(0x36);
        d.feed(0xaa);
        assert_eq!(d.feed(0x1e), Some(Key::Text(b'A')));
        d.feed(0xb6);
        d.feed(0xe0);
        assert_eq!(d.feed(0x1e), None);
        d.feed(0xe1);
        for _ in 0..5 {
            assert_eq!(d.feed(0x1e), None);
        }
        assert_eq!(d.feed(0x1e), Some(Key::Text(b'a')));
    }
    #[test]
    fn caps_control_punctuation() {
        let mut d = Decoder::default();
        d.feed(0x3a);
        d.feed(0x3a);
        d.feed(0xba);
        assert_eq!(d.feed(0x10), Some(Key::Text(b'Q')));
        d.feed(0x2a);
        assert_eq!(d.feed(0x10), Some(Key::Text(b'q')));
        assert_eq!(d.feed(2), Some(Key::Text(b'!')));
        assert_eq!(d.feed(0x0f), Some(Key::Tab(true)));
        d.feed(0xaa);
        d.feed(0x1d);
        assert_eq!(d.feed(0x16), Some(Key::Clear));
    }
}

#[cfg(test)]
mod launcher_key_tests {
    use super::*;
    #[test]
    fn f1_make_and_break() {
        let mut d = Decoder::default();
        assert_eq!(d.feed(0x3b), Some(Key::Applications));
        assert_eq!(d.feed(0x3b), None);
        assert_eq!(d.feed(0xbb), None);
        assert_eq!(d.feed(0x3b), Some(Key::Applications));
    }
}

#[cfg(test)]
mod lock_key_tests {
    use super::*;
    #[test]
    fn f2_make_release_is_edge_triggered() {
        let mut d = Decoder::default();
        assert_eq!(d.feed(0x3c), Some(Key::Lock));
        assert_eq!(d.feed(0x3c), None);
        assert_eq!(d.feed(0xbc), None);
        assert_eq!(d.feed(0x3c), Some(Key::Lock));
    }
}
