# Original NTDLL and dual-library PE execution

The preceding minimal PEB/TEB native gate passed in CI run 47656007051. This change introduces a separate win32-multi-self-test gate, retaining the earlier tests.

The original runtime/win32/ntdll.rs exports three environment helpers: RtlGetCurrentPeb, RtlGetLastWin32Error, and RtlSetLastWin32Error. They operate directly on the previously qualified private GS-relative environment fields. These are publicly observed NTDLL export names (see [export history](https://www.geoffchappell.com/studies/windows/win32/ntdll/history/names51.htm)); they are not a complete or stable documented NT system-call ABI. No Microsoft or other compatibility project's implementation code is included. Kernel32 retains its existing sysVoid service bridges; this milestone is not yet Kernel32 importing NTDLL.

src/pe_multi_process.rs validates exactly two explicitly supplied, original fixed-base DLLs, Kernel32 at 0x7f8000020000 and NTDLL at 0x7f8000030000 for the fixture. It resolves imports by module identity and exact allowed name rather than searching across exports, rejects wrong modules and unsupported names, checks image ranges, mapping permissions and destination lengths, and stages the three images only after preflight. IAT remains read-only/NX and code is not writable. General DLL search, transitive dependencies, relocations, initialization, forwarded exports and ordinal imports in this path remain unsupported.

The original multi.exe calls both DLLs, verifies PEB identity and that error state set by one DLL is read correctly by the other. Two isolated tasks must return their respective scheduler IDs and leave distinct private TEB error values. The VM test also checks protected DLL code, kernel GS restoration and frame reclamation. Hosted tests inspect exact bound IAT targets and rejection without staging writes. The fixture is rebuilt reproducibly alongside prior fixtures.

```sh
source .test-tools/env.sh
uv run --no-project python scripts/check_pe.py
cargo build --release --locked --offline --features win32-multi-self-test --target-dir target/win32-multi-native
cargo build --release --locked --offline --manifest-path apps/boot-check/Cargo.toml --target x86_64-unknown-none --target-dir target
uv run --no-project python scripts/smoke_boot.py "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" --qemu "$SYSVOID_QEMU" --image target/win32-multi-native/x86_64-unknown-uefi/release/sysvoid.efi --expect-win32-multi
```

Supplemental runner validation is configured but must complete before claiming success. Pinned emulator and wider regressions remain merge prerequisites. No general Windows application launch is enabled.
