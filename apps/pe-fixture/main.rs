//! Original no-runtime Windows-format fixture. It is not executed by this milestone.
#![no_std]
#[unsafe(no_mangle)]
pub extern "win64" fn sysvoid_pe_entry() -> u32 {
    42
}
