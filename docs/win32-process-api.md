# Original Win32 process API subset

The independently authored runtime/win32/kernel32.rs and export definition implement an initial three-name subset of Kernel32.dll. No Microsoft binaries or source code are used. The interfaces are documented publicly:

- [GetCurrentProcessId](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getcurrentprocessid): a DWORD identifying the calling process. The experimental native call 4 returns the scheduler-owned task ID after restoring the boot page-table root.
- [GetCurrentProcess](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getcurrentprocess): returns the current-process pseudo-handle value -1. Other handle-consuming APIs are not implemented.
- [ExitProcess](https://learn.microsoft.com/windows/win32/api/processthreadsapi/nf-processthreadsapi-exitprocess): terminates the current single-threaded test task with the supplied 32-bit exit code via native exit call 1. Thread shutdown, DLL detach callbacks and the full Windows process lifecycle are not implemented.

The loader requires an explicit module selection and allows only these three exact symbol names for Kernel32, not ordinal imports. A filename is not proof of provenance: the opt-in kernel test embeds only the original build-generated EXE and DLL. Other executable loading paths remain unchanged.

The native probe checks the pseudo-handle, queries its own PID twice, explicitly exits with that value, and must not return from ExitProcess. Two interleaved tasks must exit with distinct scheduler IDs 0x4201 and 0x4202, and their frames must be reclaimed. The feature includes the preceding paired execution and DLL-fault regression gates.

## Verification

```sh
source .test-tools/env.sh
uv run --no-project python scripts/check_pe.py
cargo build --release --locked --offline --features win32-process-self-test --target-dir target/win32-process-native
cargo build --release --locked --offline --manifest-path apps/boot-check/Cargo.toml --target x86_64-unknown-none --target-dir target
uv run --no-project python scripts/smoke_boot.py "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" --qemu "$SYSVOID_QEMU" --image target/win32-process-native/x86_64-unknown-uefi/release/sysvoid.efi --expect-win32-process
```

The branch CI runs these tests using supplemental runner QEMU/OVMF. Pinned-environment and broader regressions remain merge prerequisites. This is not a general-purpose Kernel32 replacement: PEB/TEB, memory allocation, file handles, DLL lifecycle, threading, NTDLL, registry, and arbitrary EXE installation are not implemented by this gate.
