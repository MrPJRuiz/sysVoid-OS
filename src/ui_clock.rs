//! Development monotonic clock: calibrate TSC against the QEMU PIT channel 2.
use core::arch::asm;
fn input(port: u16) -> u8 {
    let byte: u8;
    unsafe {
        asm!("in al,dx",in("dx")port,out("al")byte,options(nomem,nostack,preserves_flags));
    }
    byte
}
fn output(port: u16, byte: u8) {
    unsafe {
        asm!("out dx,al",in("dx")port,in("al")byte,options(nomem,nostack,preserves_flags));
    }
}
fn counter() -> u64 {
    let low: u32;
    let high: u32;
    unsafe {
        asm!("lfence","rdtsc",out("eax")low,out("edx")high,options(nomem,nostack));
    }
    u64::from(low) | (u64::from(high) << 32)
}
pub struct Clock {
    start: u64,
    frequency: u64,
}
impl Clock {
    pub fn new() -> Result<Self, &'static [u8]> {
        let original = input(0x61);
        output(0x61, original & !3);
        output(0x43, 0xb0);
        const COUNT: u16 = 59659;
        output(0x42, COUNT as u8);
        output(0x42, (COUNT >> 8) as u8);
        let start = counter();
        output(0x61, (original & !3) | 1);
        for _ in 0..10_000_000 {
            if input(0x61) & 0x20 != 0 {
                let elapsed = counter()
                    .checked_sub(start)
                    .ok_or(&b"monotonic clock moved backwards"[..])?;
                output(0x61, original);
                let frequency = elapsed
                    .checked_mul(1193182)
                    .ok_or(&b"clock calibration overflow"[..])?
                    / u64::from(COUNT);
                if frequency < 1_000_000 {
                    return Err(b"invalid clock calibration");
                }
                return Ok(Self {
                    start: counter(),
                    frequency,
                });
            }
            core::hint::spin_loop();
        }
        output(0x61, original);
        Err(b"monotonic clock unavailable")
    }
    pub fn milliseconds(&self) -> Result<u64, &'static [u8]> {
        let elapsed = counter()
            .checked_sub(self.start)
            .ok_or(&b"monotonic clock moved backwards"[..])?;
        (u128::from(elapsed) * 1000 / u128::from(self.frequency))
            .try_into()
            .map_err(|_| &b"monotonic millisecond overflow"[..])
    }
    pub fn seconds(&self) -> Result<u64, &'static [u8]> {
        Ok(counter()
            .checked_sub(self.start)
            .ok_or(&b"monotonic clock moved backwards"[..])?
            / self.frequency)
    }
}
