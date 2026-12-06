# Hosted IAT staging experiment

**Status: paired data staging passed hosted CI; fixed-address combined layout added for qualification. Not a kernel execution feature.**

`src/pe_binding.rs` extends the existing read-only import/export inspection with an opt-in hosted unit-test experiment. It takes the explicitly selected original `SysVoidFixture.dll` bytes and the original EXE bytes, validates the two hypothetical nonoverlapping image ranges inside the current user aperture, resolves named and ordinal code exports, and stages both images into caller-owned data buffers with the validated 64-bit IAT slots replaced in the executable. Both destination sizes and all symbol lookups must pass before either buffer changes. The DLL is staged without modification. This module is included only in the hosted test harness. It is not linked into the kernel or the ordinary inspector.

The experiment accepts one fixture DLL basename, case-insensitively, with no DLL entry point or dependency directories. An embedded name does not establish trust. No DLL file search, module authentication, relocation, mapping, code execution, initialization, TLS, data exports, forwarders, runtime API, or general importing executable is supported. The output must not be mapped or executed. Existing execution-plan rejection is unchanged.

## Pending validation

From a provisioned repository checkout, run:

```sh
source .test-tools/env.sh
uv run --no-project python scripts/check_pe.py
```

The draft tests cover full-image byte equality except for the two IAT entries, DLL staging equality, invalid module input, overlapping or invalid ranges, buffer-size mismatches, wrong module identity, missing ordinals, data exports, and forwarders. Rejected inputs must leave both buffers unchanged, including a failure on the second import after a successful first lookup. The fixture headers were checked separately: imports.exe has import and IAT directories only; exports.dll has an export directory only and a zero entry RVA. The initial paired staging tests passed hosted CI in run 47652269350. A branch-scoped GitHub Actions workflow now runs the existing hosted qualification script with the repository-pinned Rust toolchain. Before merging, require a successful hosted run, then run native smoke regressions in the pinned environment. No mapping or execution is enabled by these changes.

## Fixed-address paired process layout

The fixture build additionally links a separate EXE at 0x7f8000010000 and DLL at 0x7f8000020000 under target/pe-fixture/paired. The ordinary inspection fixtures are unchanged. The new pair is included in the reproducibility check.

The hosted-only src/pe_pair_process.rs planner derives bases from the image headers, refuses addresses outside the user aperture, preflights a single checked page layout, requires a read-only non-executable IAT, stages both buffers, and supplies a shared Win64 entry/exit trampoline. The layout retains immutable references to the staged bytes. No physical page mappings or execution are performed. The existing single-image execution path still refuses importing executables.

Tests check combined mapping permissions, exact bound IAT bytes, image collision refusal and unchanged destinations on rejection. This planner deliberately refuses relocation-dependent images; a generalized loader will require independent relocation and binding qualification.

## Subsequent gates

1. Qualify the fixed-base combined layout in hosted CI; explicitly identify trusted original fixture bytes before native integration.
2. Integrate the combined layout with the existing ring-3 mapper, W^X, user isolation, and cleanup on failure.
3. Opt-in ring-3 execution of the original DLL-backed fixture, including normal and fault exits.
4. Only then expand dependency lifecycle and implement a small independently authored Windows-compatible API subset.
