# Restricted PE32+ execution proof

The opt-in kernel now executes two instances of our original, import-free x64
PE console fixture at CPU privilege level 3 in separate address spaces. This is
an execution proof for a small supported subset, not a Windows application runtime.
Ordinary desktop builds do not offer an EXE launch association.

## Entry and memory contract

`src/pe_process.rs` accepts console images with no nonempty data directories.
Imports, relocations, TLS, exception metadata and other directories are refused,
not silently skipped. The preferred base must fit the existing user aperture
at `0x7f8000000000`; the image must end before the reserved entry bridge at
`0x7f80001fd000`. Ordinary Windows image bases are currently refused. The loader
does not relocate images. The current aperture is 2 MiB including reserved pages.

`src/load_layout.rs` validates format-neutral mappings used by both ELF and PE.
Headers are read-only/non-executable, code is read-only/executable, writable data
and stack are non-executable, and the stack guard is unmapped. Overlapping pages,
writable executable sections and entries outside file-backed code are refused.
The kernel copies image bytes into private frames before entering user mode.

The bridge reserves 32 bytes of Win64 home space, aligns the stack before CALL,
and clears the four integer argument registers. The original fixture checks CPL3,
stack alignment, all four home slots and register inputs. It changes private data
from zero to 42 and returns that value. The bridge translates the return value
into sysVoid's native exit syscall; this is not Windows `ExitProcess`.
Two instances independently return 42, with separate data and page-table roots.
Their frame allocation checkpoint is reclaimed after normal completion.

## Verification

Load `.test-tools/env.sh`, then run:

```sh
uv run --no-project python scripts/check_pe.py
cargo build --release --locked --offline --features pe-execution-self-test \
  --target-dir target/pe-execution-self-test
uv run --no-project python scripts/smoke_boot.py "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" \
  --qemu "$SYSVOID_QEMU" \
  --image target/pe-execution-self-test/x86_64-unknown-uefi/release/sysvoid.efi \
  --expect-pe-execution
```

The normal execution mode also requires the subsequent existing ELF tasks to
complete. Separate `pe-nx-self-test`, `pe-code-write-self-test` and
`pe-stack-guard-self-test` builds use `--expect-pe-nx`, `--expect-pe-write` and
`--expect-pe-guard`, respectively. Each runs the successful execution checks first,
then deliberately triggers a hardware page fault at the expected address and
with the expected error bits. These are terminal diagnostic tests: faults still
halt the kernel. Per-process fault recovery and cleanup after faults remain work.

The hosted inspector's `--plan` option validates and prints mappings as data;
it does not execute the input. Repeated fixture builds must be byte-identical.

## Remaining gates

Recover from process faults without halting the OS; add bounded relocations and
import binding, process/thread environment and a deliberately small documented
API subset. PEB/TEB, DLL loading, registry, installers, Direct3D and anti-cheat
compatibility are not implemented by this milestone. No proprietary Windows
payload is included and no arbitrary downloaded EXE is executed by these tests.
