# Hosted IAT staging experiment

**Status: uncompiled draft, not a kernel feature.**

`src/pe_binding.rs` extends the existing read-only import/export inspection with an opt-in hosted unit-test experiment. It takes the explicitly selected original `SysVoidFixture.dll` bytes and the original EXE bytes, validates the two hypothetical nonoverlapping image ranges inside the current user aperture, resolves named and ordinal code exports, and stages the executable into a caller-owned data buffer with the validated 64-bit IAT slots replaced. This module is included only in the hosted test harness. It is not linked into the kernel or the ordinary inspector.

The experiment accepts one fixture DLL basename, case-insensitively, with no DLL entry point or dependency directories. An embedded name does not establish trust. No DLL file search, module authentication, relocation, mapping, code execution, initialization, TLS, data exports, forwarders, runtime API, or general importing executable is supported. The output must not be mapped or executed. Existing execution-plan rejection is unchanged.

## Pending validation

From a provisioned repository checkout, run:

```sh
source .test-tools/env.sh
uv run --no-project python scripts/check_pe.py
```

The draft tests cover the two original named/ordinal imports and refusal of invalid module input, overlapping ranges and unaligned addresses without output mutation. The fixture headers were checked separately: imports.exe has import and IAT directories only; exports.dll has an export directory only and a zero entry RVA. The Rust tests have not been executed in the editing session. Before merging, extend refusal cases for missing symbols, data/forwarded exports, wrong identity, invalid output size, and compare all non-IAT staged bytes against the unbound image. Run existing host and native smoke regressions in the pinned environment.

## Subsequent gates

1. Qualified dependency staging and independent relocation checks, with explicit module provenance.
2. Transactional process layout for both images, W^X, user isolation, and cleanup on failure.
3. Opt-in ring-3 execution of the original DLL-backed fixture, including normal and fault exits.
4. Only then expand dependency lifecycle and implement a small independently authored Windows-compatible API subset.
