# PE32+ inspection and data staging

This is the first implemented Windows-format application foundation. It is
not a Windows application runner. No installed-app association, DLL loading,
registry, Windows API, DirectX or anti-cheat support is enabled by this work.

## Shared implementation

`src/pe.rs` is allocation-free, safe Rust shared between a small hosted inspector
and the opt-in kernel verification build. It follows the publicly documented
[Microsoft PE/COFF format](https://learn.microsoft.com/en-us/windows/win32/debug/pe-format).
It checks DOS/PE/COFF/optional-header bounds, x64/PE32+ identity, application
flags and subsystem, section tables, alignment, raw/mapped ranges and overlap,
file-backed executable entry bytes, and top-level data-directory bounds.
Certificate-directory addresses are treated as file offsets rather than RVAs.
Directory presence does not authenticate a signature or validate its contents.

The initial accepted subset is intentionally narrower than Windows:

- AMD64 PE32+ executable applications; GUI/console subsystem labels are accepted.
  DLLs, drivers, UEFI images and 32-bit/other architectures are refused.
- 1-96 sections, 512-65536-byte power-of-two file alignment and
  4096-2097152-byte power-of-two section alignment. Smaller section alignments
  are outside this initial page-isolated design.
- At most 16 standard directories and a declared image size up to 64 MiB.
  The preferred base must be 64-KiB aligned in the lower canonical address range.
  These are PE staging policies, not limits on copying files in Files.
- Entry bytes must be file-backed executable section data. RVAs into header
  padding, virtual zero-fill, or across backing ranges are not entry points.

`stage_into` accepts a caller-supplied buffer exactly matching the declared
image size, zeroes it, copies headers and raw section data into their layout,
and leaves virtual tails/gaps zero. Wrong-size destinations and writable plus
executable section flags are refused before modifying the destination. Empty
raw sections never index their ignored raw offset.

This is ordinary data copying: no executable pages are installed, preferred
addresses are not reserved, no imports/relocations/TLS callbacks are resolved,
and no entry point is called. W^X staging policy is not evidence that future
process mappings are implemented. File contents and signatures remain untrusted.

## Original independently linked fixture

`apps/pe-fixture/main.rs` is original import-free source. The build script uses
the pinned Rust compiler to produce an x64 COFF object and its bundled LLVM
linker to produce the checked-in Windows-subsystem PE image. This provides a
real linker-produced fixture independent of the parser, rather than testing
only manually assembled header bytes. No Windows SDK or proprietary DLL is
bundled. See `assets/pe/README.md` for provenance and the reproducible hash.

## Hosted checks

```sh
source .test-tools/env.sh
uv run --no-project python scripts/check_pe.py
```

The 11 tests cover fixture layout/staging, byte-for-byte header/raw copies,
zero-filled BSS with ignored raw offsets, every truncated fixture prefix,
architecture/subsystem rejection, malicious sizes/offsets/alignment, overlapping
sections, executable entry restrictions, file-backed RVA boundaries, certificate
file-offset handling, and unchanged destinations on rejected staging. A
reproducible set of 4096 byte mutations also exercises parser/staging bounds.
This is bounded regression coverage, not an exhaustive fuzzing/security audit.

The read-only CLI stages data in host memory and explicitly reports that Windows
execution is unavailable. It accepts regular files up to 128 MiB. The check also
verifies reproducible fixture builds and unsupported-format refusals without
modifying inputs. When available, the actual UEFI kernel is refused as a Windows
application because it uses the EFI subsystem.

## Native kernel verification

```sh
cargo build --release --locked --offline --features pe-self-test \
  --target-dir target/pe-self-test
cargo build --release --locked --offline --manifest-path apps/boot-check/Cargo.toml \
  --target x86_64-unknown-none --target-dir target
uv run --no-project python scripts/smoke_boot.py CODE VARS \
  --qemu /path/to/qemu-system-x86_64 \
  --image target/pe-self-test/x86_64-unknown-uefi/release/sysvoid.efi \
  --expect-pe-staging
```

After ExitBootServices, the kernel inspects the embedded fixture, stages and
checks its layout as data, and emits an explicit execution-disabled marker.
The smoke test requires that marker plus existing framebuffer, timer, memory
and native ELF task checks. A normal ELF boot alone cannot satisfy this mode.
The opt-in fixture is not included in ordinary builds. This test does not call
Windows code or establish a Windows process ABI.

## Subsequent execution gate

The separate [restricted PE execution proof](pe-execution.md) now maps and runs
our original import-free fixture under an explicit entry/exit contract. The
inspection and staging APIs described above still only handle data. The [bounded relocation gate](pe-relocation.md) and qualified user-fault recovery
now extend that proof. Windows runtime services remain subsequent work.

The shared [import inspection gate](pe-imports.md) now validates named and ordinal
requests as data. It does not enable DLL loading or execution of importing apps.

The separate [DLL export inspection gate](pe-exports.md) now supports read-only
lookup and import matching. Application parsing still refuses DLLs.
