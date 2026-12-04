//! Fail-closed x86 seed source. No clock, counter, or deterministic fallback.
use crate::accounts::Entropy;
use core::arch::{asm, x86_64::__cpuid_count};
pub struct HardwareEntropy {
    previous: Option<u64>,
}
impl HardwareEntropy {
    pub const fn new() -> Self {
        Self { previous: None }
    }
}
impl Entropy for HardwareEntropy {
    fn fill(&mut self, bytes: &mut [u8]) -> Result<(), &'static [u8]> {
        // CPUID is available on every supported x86-64 CPU.
        if __cpuid_count(0, 0).eax < 7 || __cpuid_count(7, 0).ebx & (1 << 18) == 0 {
            return Err(b"secure hardware seed source unavailable");
        }
        for chunk in bytes.chunks_mut(8) {
            let mut word = None;
            for _ in 0..1024 {
                let value: u64;
                let ready: u8;
                // CPUID checked RDSEED support; carry reports temporary exhaustion.
                unsafe {
                    asm!("rdseed {value}","setc {ready}",value=out(reg)value,ready=out(reg_byte)ready,options(nomem,nostack));
                }
                if ready != 0 && value != 0 && value != u64::MAX && self.previous != Some(value) {
                    word = Some(value);
                    break;
                }
                core::hint::spin_loop();
            }
            let value = word.ok_or(&b"secure hardware seed source failed"[..])?;
            self.previous = Some(value);
            chunk.copy_from_slice(&value.to_le_bytes()[..chunk.len()]);
        }
        Ok(())
    }
}
