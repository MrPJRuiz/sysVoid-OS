# Read-only PE32+ import inspection

The shared safe Rust inspector now identifies DLL requests before any binding is
attempted. This is a prerequisite for a loader, not DLL loading or a Windows API
implementation. The execution planner still refuses images with imports, including
the fixture inspected here. No DLL search, registry lookup, network access,
module initialization, export resolution or IAT write occurs.

The parser follows the public Microsoft
[PE/COFF import format](https://learn.microsoft.com/en-us/windows/win32/debug/pe-format#the-idata-section).
`src/pe_imports.rs` is allocation-free and returns immutable, borrowed DLL names,
named imports with hints, ordinal imports and the corresponding IAT slot RVAs.
Names and ordinals are requests, not proof that a function exists or is compatible.

## Accepted subset and bounds

- Up to 32 DLL descriptors, 256 imports in total and 4096 directory bytes.
  Descriptor and thunk arrays must terminate within validated, file-backed data.
  Import metadata must reside in readable, non-executable sections, not headers,
  executable pages or virtual zero-fill.
- DLL basenames contain at most 128 ASCII characters, use a `.dll` suffix and
  contain only letters, digits, dots, underscores and hyphens. Paths and `..`
  sequences are refused. Duplicate DLL names are refused case-insensitively.
  No filesystem path is resolved by this parser.
- Symbol names are case-sensitive, nonempty printable ASCII strings up to 256
  bytes, with a complete two-byte hint and terminator in the same backing range.
  Ordinals retain their 16-bit value. Reserved thunk bits, misaligned tables,
  missing terminators and out-of-range addresses are refused.
- Unbound ILT and IAT words must match, including the null terminator. A zero
  OriginalFirstThunk uses the IAT as its lookup table. Exact own-table aliasing
  is supported for that case; partial and cross-module table overlap is refused.
- IAT ranges cannot overlap descriptors, DLL names or hint/name records. If
  directory 12 advertises an IAT extent, it must cover the inspected slots.
  A nonempty IAT with no import directory is refused.
- Bound timestamps/forwarder chains, bound-import directory 11 and delay-import
  directory 13 are unsupported. These are conservative subset policies, not a
  claim that all Windows executables follow this layout.

The immutable plan deliberately contains no callable addresses or write methods.
The [bounded export reader](pe-exports.md) now validates direct/forwarded targets
and supports read-only named/ordinal lookup. A future binder still needs trusted module identity,
correct process mappings and a defined API contract before resolving these slots.

## Independent fixture

`apps/pe-fixture/exports.rs` and `imports.def` define an original test DLL with a
named AddOne export and an ordinal-only export at 7. The build script uses Rust
COFF output and bundled LLVM linking to generate a scratch DLL/import library,
then links `apps/pe-fixture/imports.rs` against that library. The original `assets/pe/imports.exe` and `assets/pe/exports.dll` are checked in
as inspection data. The DLL is not installed as an OS component. No Windows SDK or proprietary DLL is used.
The two imports therefore come from a real linker rather than hand-written PE
header bytes. Fixture rebuilds must remain byte-identical.

## Qualification

The hosted CLI prints imports when inspecting a file:

```sh
source .test-tools/env.sh
uv run --no-project python scripts/check_pe.py
cargo run --release --manifest-path tools/pe-check/Cargo.toml \
  --target x86_64-unknown-linux-gnu -- assets/pe/imports.exe
cargo build --release --locked --offline --features pe-imports-self-test \
  --target-dir target/pe-imports
uv run --no-project python scripts/smoke_boot.py "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" \
  --qemu "$SYSVOID_QEMU" \
  --image target/pe-imports/x86_64-unknown-uefi/release/sysvoid.efi \
  --expect-pe-imports
```

The kernel reads the same fixture after firmware handoff and verifies one DLL,
one named import and ordinal 7 at the expected IAT RVAs. Its marker explicitly
reports that binding is disabled. Subsequent native ELF task checks must finish.

Host tests cover real named/ordinal imports, IAT fallback, absent imports,
malformed descriptors/names/thunks, unsupported bound/delay imports, exact and
exceeded module/import budgets, cross-module IAT overlap, all truncated fixture
prefixes and 4096 deterministic mutations. The CLI also proves that the actual
importing fixture remains refused by both execution-plan entry paths. This is
bounded regression coverage, not an exhaustive security audit.
