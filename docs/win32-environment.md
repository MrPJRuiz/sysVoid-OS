# Minimal Win64 process/thread environment

The experimental win32-env-self-test feature extends the qualified original process and memory API gates. The preceding expanded memory validation passed in CI run 47655458317.

This independent implementation uses public interface descriptions and publicly observed x64 field offsets, not Microsoft implementation code. References: [TEB](https://learn.microsoft.com/en-us/windows/win32/api/winternl/ns-winternl-teb), [PEB](https://learn.microsoft.com/en-us/windows/win32/api/winternl/ns-winternl-peb), [NtCurrentTeb](https://learn.microsoft.com/en-us/windows/win32/api/winnt/nf-winnt-ntcurrentteb), and [public x64 TEB layout observations](https://www.vergiliusproject.com/kernels/x64/windows-11/24h2/_TEB). Internal layout offsets are version-sensitive and are not a Microsoft compatibility guarantee.

Two independent writable, NX user pages hold only the initial supported metadata. The TEB lives at 0x7f8000080000 and the PEB at 0x7f8000081000 in the original test process aperture. The TEB prefix contains stack bounds (0x08, 0x10), self pointer (0x30), process and single synthetic thread IDs (0x40, 0x48), PEB pointer (0x60), and last-error DWORD (0x68). The PEB contains a false initial BeingDebugged byte and the EXE base at 0x10. Other fields are zero and unsupported. These are not complete Windows structures.

The single-core scheduler installs the private user GS base before entering user mode, restores the kernel GS selector/base before handling a syscall or timer event, and restores them before returning from a recoverable user fault. The kernel establishes a neutral GS state after replacing the firmware GDT. Ordinary builds retain their prior execution path. Kernel identity remains scheduler-owned, not derived from user-writable metadata. Last-error APIs in environment-enabled tasks use checked copies to the fixed private TEB; other original test tasks retain the scheduler-owned fallback.

The original env.exe fixture verifies GS-based reads, stack bounds, self and PEB pointers, image base, initial last error, direct/API last-error coherence, and resistance to user metadata tampering. Two interleaved tasks write distinct values to private scratch bytes beyond the supported PEB prefix, return their distinct process IDs and reclaim their frames. Hosted tests check the environment layout and refuse overlapping mappings. Native validation additionally checks kernel GS restoration and all previous PE and ELF smoke gates.

## Qualification

```sh
source .test-tools/env.sh
uv run --no-project python scripts/check_pe.py
cargo build --release --locked --offline --features win32-env-self-test --target-dir target/win32-env-native
cargo build --release --locked --offline --manifest-path apps/boot-check/Cargo.toml --target x86_64-unknown-none --target-dir target
uv run --no-project python scripts/smoke_boot.py "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" --qemu "$SYSVOID_QEMU" --image target/win32-env-native/x86_64-unknown-uefi/release/sysvoid.efi --expect-win32-env
```

The branch workflow also attempts a supplemental QEMU/OVMF runner test. No result is claimed until the gate completes. Real multi-thread scheduling, loader lists, process parameters, environment strings, TLS, full TEB layout, NTDLL, arbitrary applications, and environment-specific fault-injection tests remain unimplemented or unqualified. The pinned emulator regression suite remains a merge prerequisite.
