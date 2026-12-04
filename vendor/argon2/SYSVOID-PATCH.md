# sysVoid platform patch to RustCrypto Argon2 0.6.0

Source: https://crates.io/crates/argon2/0.6.0 (RustCrypto/password-hashes).
The original MIT and Apache-2.0 licenses are retained alongside the full source,
changelog and upstream tests. This is the latest stable release selected on
2026-12-04, not an independently maintained password algorithm.

Only the six x86 runtime AVX2 dispatch cfg predicates in src/lib.rs additionally
exclude target_os="uefi". The UEFI kernel uses upstream's existing scalar
compression path. Hosted targets retain the original runtime AVX2 dispatch.

The stock crate generates Rust's unsupported-target-feature LLVM warning for
AVX2 on the UEFI soft-float target. Do not enable kernel vector state or change
password parameters merely to suppress that warning. No hashing, indexing,
encoding, memory, or comparison algorithm has been changed. The shared wrapper
is checked against an independent argon2-cffi/libargon2 result and a native boot.
Reevaluate this small platform patch when updating the upstream release.
