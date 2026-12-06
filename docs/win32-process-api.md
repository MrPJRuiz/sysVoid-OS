# Original Win32 process API subset

The independently authored runtime/win32/kernel32.rs and export definition implement an initial process subset of Kernel32.dll. No Microsoft binaries or source code are used. The interfaces are documented publicly:

- [GetCurrentProcessId](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getcurrentprocessid): a DWORD identifying the calling process. The experimental native call 4 returns the scheduler-owned task ID after restoring the boot page-table root.
- [GetCurrentProcess](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getcurrentprocess): returns the current-process pseudo-handle value -1. Other handle-consuming APIs are not implemented.
- [ExitProcess](https://learn.microsoft.com/windows/win32/api/processthreadsapi/nf-processthreadsapi-exitprocess): terminates the current single-threaded test task with the supplied 32-bit exit code via native exit call 1. Thread shutdown, DLL detach callbacks and the full Windows process lifecycle are not implemented.

The loader requires an explicit module selection and allows only the explicitly implemented process and memory symbol names for Kernel32, not ordinal imports. A filename is not proof of provenance: the opt-in kernel test embeds only the original build-generated EXE and DLL. Other executable loading paths remain unchanged.

The native probe checks the pseudo-handle, queries its own PID twice, explicitly exits with that value, and must not return from ExitProcess. Two interleaved tasks must exit with distinct scheduler IDs 0x4201 and 0x4202, and their frames must be reclaimed. The feature includes the preceding paired execution and DLL-fault regression gates.

## Verification

```sh
source .test-tools/env.sh
uv run --no-project python scripts/check_pe.py
cargo build --release --locked --offline --features win32-process-self-test --target-dir target/win32-process-native
cargo build --release --locked --offline --manifest-path apps/boot-check/Cargo.toml --target x86_64-unknown-none --target-dir target
uv run --no-project python scripts/smoke_boot.py "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" --qemu "$SYSVOID_QEMU" --image target/win32-process-native/x86_64-unknown-uefi/release/sysvoid.efi --expect-win32-process
```

The branch CI runs these tests using supplemental runner QEMU/OVMF. Pinned-environment and broader regressions remain merge prerequisites. This is not a general-purpose Kernel32 replacement: PEB/TEB, general memory allocation, file handles, DLL lifecycle, threading, NTDLL, registry, and arbitrary EXE installation are not implemented by this gate.

## Bounded virtual memory subset

The separate win32-memory-self-test feature adds three original API wrappers. The publicly documented contracts are [VirtualAlloc](https://learn.microsoft.com/en-us/windows/win32/api/memoryapi/nf-memoryapi-virtualalloc), [VirtualFree](https://learn.microsoft.com/en-us/windows/win32/api/memoryapi/nf-memoryapi-virtualfree), and [VirtualProtect](https://learn.microsoft.com/en-us/windows/win32/api/memoryapi/nf-memoryapi-virtualprotect).

Each original test task preallocates one private physical frame and reserves a dedicated initially unmapped virtual slot at 0x7f8000100000, aligned to 64 KiB. VirtualAlloc accepts only a null requested address, 1–4096 bytes, MEM_RESERVE|MEM_COMMIT, and PAGE_READONLY or PAGE_READWRITE. VirtualFree accepts the returned base, zero size and MEM_RELEASE; it unmaps and clears the frame for reuse. VirtualProtect accepts that base and a range of 1–4096 bytes, changes between read-only and read-write, and writes the previous protection to a validated writable user pointer before changing the mapping. Invalid calls return zero. All mappings remain NX; executable allocations are intentionally refused. Changes occur with the boot CR3 restored, and task reactivation flushes translations. The physical frame remains reserved to its task until checkpoint reclamation.

Two interleaved original PE tasks check invalid requests, zero-on-allocation, private PID-valued data, previous protection, invalid output pointer handling, refusal of executable protection, release and double-release, zero-on-reuse, and explicit exit. The kernel independently checks the actual PTE and user-buffer permissions after each dispatch and that released pages are inaccessible. This is not a general heap manager; multiple allocations, larger regions, independent commit/decommit, arbitrary addresses, executable pages, demand paging and GetLastError are not implemented. Ordinary builds do not expose the experimental calls.

```sh
cargo build --release --locked --offline --features win32-memory-self-test --target-dir target/win32-memory-native
uv run --no-project python scripts/smoke_boot.py "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" --qemu "$SYSVOID_QEMU" --image target/win32-memory-native/x86_64-unknown-uefi/release/sysvoid.efi --expect-win32-memory
```

The original fixtures and standalone ELF must be built first. Process API CI run 47654636010 and the initial single-page memory API CI run 47655102676 passed.

## Expanded private allocations and last-error state

The current branch supersedes the single-page implementation described above. Each test process now has four independent 64 KiB-aligned virtual slots with four private 4 KiB physical frames each. Each slot supports up to 16 KiB committed in one reserve-and-commit operation; total committed capacity is 64 KiB per test process. Addresses are still selected by the kernel, not the guest. VirtualProtect accepts byte subranges of one committed region, rounds to the affected pages and returns the previous protection of the first page. It rejects ranges extending beyond that region and invalid old-protection pointers before changing any PTE. All heap pages remain NX. VirtualFree unmaps and zeroes the whole allocated region.

The original Kernel32 subset also exports GetLastError and SetLastError. The DWORD value is maintained by the scheduler per task (one thread per test task); it starts at zero, is preserved on successful memory calls and is set on failure. The supported failure codes are 8 (allocation capacity exhausted), 87 (invalid parameter), 487 (invalid address) and 998 (inaccessible output pointer). This is not yet a Windows TEB or multithreaded implementation.

The expanded PE fixture exercises all four concurrent regions, allocation exhaustion, page rounding, partial cross-page protection, out-of-range protection rejection, independent release, zeroing and task-local error reporting. The kernel checks every heap leaf mapping after dispatch and requires all regions to be released before exit. The same CI smoke gate now qualifies the expanded fixture. The new changes require separate validation; neither the general desktop loader nor arbitrary Windows EXEs are enabled.
