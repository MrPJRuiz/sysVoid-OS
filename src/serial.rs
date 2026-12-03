use core::arch::asm;

const COM1: u16 = 0x3f8;

pub fn init() {
    out(COM1 + 1, 0);
    out(COM1 + 3, 0x80);
    out(COM1, 1);
    out(COM1 + 1, 0);
    out(COM1 + 3, 3);
    out(COM1 + 2, 0xc7);
}

pub fn write(message: &[u8]) {
    for &byte in message {
        // Physical systems can lack a UART. Diagnostics must never stall boot.
        let mut ready = false;
        for _ in 0..10_000 {
            let status = input(COM1 + 5);
            if status == 0xff {
                return;
            }
            if status & 0x20 != 0 {
                ready = true;
                break;
            }
        }
        if !ready {
            return;
        }
        out(COM1, byte);
    }
}

pub fn write_hex(mut value: u64) {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut encoded = *b"0x0000000000000000";
    for digit in encoded[2..].iter_mut().rev() {
        *digit = DIGITS[(value & 15) as usize];
        value >>= 4;
    }
    write(&encoded);
}

fn input(port: u16) -> u8 {
    let byte: u8;
    unsafe {
        asm!("in al, dx", out("al") byte, in("dx") port, options(nomem, nostack, preserves_flags))
    };
    byte
}

fn out(port: u16, byte: u8) {
    unsafe {
        asm!("out dx, al", in("dx") port, in("al") byte, options(nomem, nostack, preserves_flags))
    };
}
