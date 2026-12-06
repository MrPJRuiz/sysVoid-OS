# Read-only DLL export inspection

The shared safe Rust export reader now answers named and ordinal lookups with
validated RVAs and explicit target kinds. It can match our importing EXE's
requests against our original DLL fixture. It does not load a DLL, produce a
callable address, patch the IAT, initialize a module or provide Windows APIs.
Importing executables remain refused by the execution planner.

The implementation follows Microsoft's public
[PE/COFF export format](https://learn.microsoft.com/en-us/windows/win32/debug/pe-format#the-edata-section-image-only).
`src/pe_exports.rs` is allocation-free. The image parser has a separate explicit
`Image::inspect_dll` entry point that requires the DLL flag; ordinary
`Image::parse` still refuses DLLs. A zero entry RVA is accepted only in DLL
inspection. Nonzero DLL entry RVAs retain the existing file-backed executable
entry checks, but no entry point is called.

## Supported subset

- AMD64 PE32+ DLL metadata with the existing image bounds/alignment policies.
  A nonempty export directory must fit within 64 KiB. At most 256 address slots
  and 256 names are supported. Count arithmetic and ordinal bias are checked.
- Export metadata and complete strings must be file-backed in readable,
  non-executable sections and inside the advertised export extent. Structural
  tables cannot overlap. Unaligned linker-produced arrays are read through byte
  slices rather than aligned pointer casts.
- Names must be nonempty printable ASCII, at most 256 bytes, and strictly sorted
  without duplicates. DLL metadata names use the same bounded ASCII basename
  policy as the import reader. Names remain case-sensitive; ordinal lookups
  subtract the directory's ordinal base and reject out-of-range slots or holes.
- Zero address slots are holes. Named slots cannot refer to holes. Multiple
  names/ordinals may refer to the same target. Named and ordinal-only exports
  remain distinct from the number of address-table slots.
- Direct targets must point at readable, file-backed section bytes, not headers
  or virtual zero-fill. RX targets are reported as `Code`; writable executable
  targets are refused. Non-executable targets are reported as `Data`.
- An address within the export extent is a forwarder, never direct code. Its
  complete bounded string is checked for a conservative module/symbol format;
  `#ordinal` suffixes must fit 16 bits. Forwarders are returned as their own kind
  and are never followed, resolved or recursively loaded.

Code classification checks section permissions and the first target byte's
backing, not the function's extent, ABI or behavior. A DLL's embedded name is
metadata, not proof of origin, signature validity or trusted module identity.
These subset rules deliberately do not claim universal Windows DLL support.

## Original fixture and matching proof

The original `exports.rs` and `imports.def` sources produce `assets/pe/exports.dll`
through the bundled LLVM linker, with no Windows SDK or proprietary payload:

| Export | Public ordinal | Target |
| --- | --- | --- |
| AddOne | 1 | RX code |
| FixtureValue | 3 | Writable non-executable data containing 41 |
| Ordinal-only function | 7 | Same code as AddOne |
| Forwarded | 9 | `OtherFixture.AddOne`, inspected without loading it |

The unused ordinal slots remain holes. The previous `imports.exe` fixture stays
byte-identical and requests AddOne by name and ordinal 7. The kernel checks the
DLL's type, entry policy, all target kinds, holes and case-sensitive lookup, then
matches both requests to the expected code RVA. It does not convert that RVA
into an address or call the function. The checked-in DLL is inspection data,
not an installed OS component. Default desktop builds do not embed it.

## Reproduce

```sh
source .test-tools/env.sh
uv run --no-project python scripts/check_pe.py
cargo run --release --manifest-path tools/pe-check/Cargo.toml \
  --target x86_64-unknown-linux-gnu -- --dll assets/pe/exports.dll
cargo build --release --locked --offline --features pe-exports-self-test \
  --target-dir target/pe-exports
uv run --no-project python scripts/smoke_boot.py "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" \
  --qemu "$SYSVOID_QEMU" \
  --image target/pe-exports/x86_64-unknown-uefi/release/sysvoid.efi \
  --expect-pe-exports
```

The native smoke gate requires import/export inspection markers and the
subsequent native ELF tasks to finish. Hosted tests cover target kinds, aliases,
holes, ordinal bias, exact name matching, malformed counts/tables/names,
forwarder format and bounds, DLL/application type separation, all truncated DLL
prefixes and 4096 deterministic mutations. Repeated EXE and DLL fixture builds
must be byte-identical. Ordinary inspection, `--plan` and `--relocate` refuse the
DLL; only the explicit read-only `--dll` mode accepts it. This is bounded
regression coverage, not an exhaustive security audit.

Actual DLL mapping, relocations as a dependency, trusted module selection,
reference/lifetime management, IAT binding, initialization and Windows API
contracts remain subsequent work.
