# Bounded PE32+ base relocation

An opt-in native test now runs our original import-free PE image at two chosen
load addresses, despite its ordinary preferred base of `0x140000000` being outside
the prototype user aperture. This extends the earlier fixed-address proof; it
is not a Windows runtime, an address-space allocator or ASLR.

The implementation follows Microsoft's public
[PE/COFF relocation format](https://learn.microsoft.com/en-us/windows/win32/debug/pe-format#the-reloc-section-image-only).
`src/pe_reloc.rs` is allocation-free safe Rust shared by the hosted inspector and
kernel. It validates the whole relocation table before changing a caller-owned
staging buffer. Only then are headers/sections copied and validated pointer
fixups written. The execution plan retains an immutable borrow of these bytes;
the existing page mapper copies them into private frames with final permissions.
Code can therefore receive a fixup without granting writable executable pages to
the application. Source file bytes are never changed.

## Accepted subset

- AMD64 PE32+ console images accepted by the existing parser and process planner.
  Only directory 5 (base relocations) may be nonempty. Imports, TLS, exception
  metadata, signatures and other directories remain unsupported by this runner.
- `IMAGE_REL_BASED_DIR64` (10) and skipped `ABSOLUTE` (0) padding entries.
  Directory/block starts are 4-byte aligned, page RVAs are 4-KiB aligned, and
  block sizes include the header and must fit the complete directory.
- Up to 16 KiB of directory bytes, 128 blocks and 512 actual fixups. Every 8-byte
  target must fit within one page and one readable, file-backed section.
  Headers, zero-fill, overlapping fixups and writes into relocation metadata
  are refused. Unknown relocation types are refused.
- Original pointer values must point inside the preferred image extent. The
  loader preserves that relative offset at the new base with checked arithmetic.
  External pointers and overflow are refused. This deliberately narrow policy
  does not implement all possible Windows relocation behavior.
- Moving an image with stripped or missing relocation information is refused.
  A nonempty table is validated even when the load base equals the preferred base.
  The plan requires a 64-KiB-aligned chosen address inside the existing 2-MiB
  aperture, ending before its entry bridge, stack guard and stack.

This validates the supplied table, not whether the compiler/linker listed every
absolute reference. Malformed or incomplete application logic can still fault.

## Original fixture and native proof

`apps/pe-fixture/reloc.rs` contains an absolute code operand pointing at a data
pointer, which itself points at a private value initialized to 41. Rust emits
COFF and the bundled LLVM linker emits the original `assets/pe/relocated.exe`
with two DIR64 fixups. No Windows SDK or proprietary runtime is included.

The kernel stages two copies at `0x7f8000010000` and `0x7f8000050000`. Each runs
in its own user address space, follows both adjusted pointers, increments its
private value and returns 42 through the existing native exit bridge. The test
checks initial/final values, inaccessible original and peer addresses, read-only
code and reusable frames after both contexts finish. Existing PE and subsequent
ELF probes must also complete.

```sh
source .test-tools/env.sh
uv run --no-project python scripts/check_pe.py
cargo build --release --locked --offline --features pe-relocation-self-test \
  --target-dir target/pe-relocation
uv run --no-project python scripts/smoke_boot.py "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" \
  --qemu "$SYSVOID_QEMU" \
  --image target/pe-relocation/x86_64-unknown-uefi/release/sysvoid.efi \
  --expect-pe-relocation
```

The read-only hosted CLI also accepts `--relocate 0xBASE FILE` to stage and print
a plan without executing it. `--plan` retains the earlier preferred-base-only
contract and refuses images requiring relocation processing. Hosted tests cover
positive/negative/zero deltas, code/data fixups, source/destination guards,
malformed blocks, pointer/target/type/overlap rejection, budgets, unsupported
imports, invalid chosen addresses, and 4096 deterministic byte mutations. Fixture
rebuilds must be byte-identical. This is bounded regression coverage, not an
exhaustive fuzzing or security audit.

The default desktop does not launch arbitrary EXEs. DLL binding, PEB/TEB, Windows
APIs, installers, Direct3D and vendor-qualified anti-cheat remain subsequent work.
