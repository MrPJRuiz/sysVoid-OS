# Hosted IAT staging experiment

**Status: paired staging, combined layout and original-fixture native execution passed hosted CI and supplemental QEMU 8.2.2/OVMF 2024.02 (run 47653891341). DLL fault gate added; separate qualification pending.**

`src/pe_binding.rs` extends the existing read-only import/export inspection with an opt-in hosted unit-test experiment. It takes the explicitly selected original `SysVoidFixture.dll` bytes and the original EXE bytes, validates the two hypothetical nonoverlapping image ranges inside the current user aperture, resolves named and ordinal code exports, and stages both images into caller-owned data buffers with the validated 64-bit IAT slots replaced in the executable. Both destination sizes and all symbol lookups must pass before either buffer changes. The DLL is staged without modification. This module is included in the hosted test harness and opt-in paired kernel self-test only, not the ordinary inspector or desktop build.

The experiment accepts one fixture DLL basename, case-insensitively, with no DLL entry point or dependency directories. An embedded name does not establish trust. No DLL file search, module authentication, relocation, mapping, code execution, initialization, TLS, data exports, forwarders, runtime API, or general importing executable is supported. Only the separate fixed-base layout planner may provide mappings for the build-generated original pair; arbitrary supplied images are never executed by the kernel self-test. Existing general execution-plan rejection is unchanged.

## Pending validation

From a provisioned repository checkout, run:

```sh
source .test-tools/env.sh
uv run --no-project python scripts/check_pe.py
```

The draft tests cover full-image byte equality except for the two IAT entries, DLL staging equality, invalid module input, overlapping or invalid ranges, buffer-size mismatches, wrong module identity, missing ordinals, data exports, and forwarders. Rejected inputs must leave both buffers unchanged, including a failure on the second import after a successful first lookup. The fixture headers were checked separately: imports.exe has import and IAT directories only; exports.dll has an export directory only and a zero entry RVA. The initial paired staging tests passed hosted CI in run 47652269350. A branch-scoped GitHub Actions workflow now runs the existing hosted qualification script with the repository-pinned Rust toolchain. Before merging, require a successful hosted run, then run native smoke regressions in the pinned environment. No mapping or execution is enabled by these changes.

## Fixed-address paired process layout

The fixture build additionally links a separate EXE at 0x7f8000010000 and DLL at 0x7f8000020000 under target/pe-fixture/paired. The ordinary inspection fixtures are unchanged. The new pair is included in the reproducibility check.

The src/pe_pair_process.rs planner derives bases from the image headers, refuses addresses outside the user aperture, preflights a single checked page layout, requires a read-only non-executable IAT, stages both buffers, and supplies a shared Win64 entry/exit trampoline. The layout retains immutable references to the staged bytes. The planner itself performs no physical mapping or execution. The existing single-image execution path still refuses importing executables.

Tests check combined mapping permissions, exact bound IAT bytes, image collision refusal and unchanged destinations on rejection. This planner deliberately refuses relocation-dependent images; a generalized loader will require independent relocation and binding qualification.

## Subsequent gates

1. Qualify the fixed-base combined layout in hosted CI; explicitly identify trusted original fixture bytes before native integration.
2. Integrate the combined layout with the existing ring-3 mapper, W^X, user isolation, and cleanup on failure.
3. Opt-in ring-3 execution of the original DLL-backed fixture, including normal and fault exits.
4. Only then expand dependency lifecycle and implement a small independently authored Windows-compatible API subset.

## Opt-in native execution

Build the original fixtures first. The feature embeds only the fixed-base build-generated pair, never a user-selected program or DLL. The native self-test uses two separate page-table roots, checks both IAT slots point to the expected DLL code, rejects IAT/code writes through the existing user-memory service, and modifies one task's DLL data while confirming the other task is unchanged. Both original named and ordinal calls must return exit status 43 (41 incremented twice). The task owners are dropped and the frame allocator checkpoint reclaimed. The smoke test also requires subsequent ELF tasks to finish normally.

```sh
source .test-tools/env.sh
uv run --no-project python scripts/check_pe.py
cargo build --release --locked --offline --features pe-pair-execution-self-test --target-dir target/pe-pair-native
cargo build --release --locked --offline --manifest-path apps/boot-check/Cargo.toml --target x86_64-unknown-none --target-dir target
uv run --no-project python scripts/smoke_boot.py "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" --qemu "$SYSVOID_QEMU" --image target/pe-pair-native/x86_64-unknown-uefi/release/sysvoid.efi --expect-pe-pair
```

CI also attempts this smoke test using the Ubuntu runner's QEMU/OVMF packages; this is a supplemental compatibility check, not a substitute for the pinned environment. Relocatable dependencies and general Windows APIs remain future work. No desktop file association is enabled.

## DLL-origin fault containment

The separate pe-pair-fault-self-test feature enables the existing ring-3 recovery mechanism. The fixture generator links a second original DLL with identical exports and base but an intentional UD2 in the imported code. The normal paired execution test runs first. A failing process and a healthy peer then use independent address spaces; the test requires #UD vector 6, zero error code, the exact DLL instruction pointer 0x7f8000021000, zero fault address, a successful peer exit of 43 and frame reuse. The smoke gate also requires later ELF completion.

```sh
cargo build --release --locked --offline --features pe-pair-fault-self-test --target-dir target/pe-pair-fault-native
uv run --no-project python scripts/smoke_boot.py "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" --qemu "$SYSVOID_QEMU" --image target/pe-pair-fault-native/x86_64-unknown-uefi/release/sysvoid.efi --expect-pe-pair-fault
```

The fixture build and standalone ELF build described above must precede this command. The full pinned-toolchain smoke suite remains required before merging.
