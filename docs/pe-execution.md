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
does not relocate images in this entry path. A separate [relocation gate](pe-relocation.md)
now stages and executes a bounded DIR64 subset at chosen addresses. The current aperture is 2 MiB including reserved pages.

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
halt the kernel. The separate opt-in recovery build below now contains these page faults; core builds without the recovery gate retain terminal diagnostics.

The hosted inspector's `--plan` option validates and prints mappings as data;
it does not execute the input. Repeated fixture builds must be byte-identical.

## Remaining gates

Broaden supported exception classes and process services; extend the bounded
relocation gate and add import binding, process/thread environment and a deliberately small documented
API subset. PEB/TEB, DLL loading, registry, installers, Direct3D and anti-cheat
compatibility are not implemented by this milestone. No proprietary Windows
payload is included and no arbitrary downloaded EXE is executed by these tests.

## Experimental application fault containment

`pe-fault-recovery-self-test` enables the shared `user-fault-recovery` gate
(the older `user-page-fault-recovery` feature name remains an alias). It recovers
divide errors, invalid instructions and page faults whose
saved code selector is the exact ring-3 user selector and which have an active
scheduler context. The exception bridge records vector, error bits, instruction
pointer and CR2 (zero for non-page faults), abandons the failed user context, and restores the suspended
kernel stack and floating-point state. Dispatch disarms the slice timer, restores
the boot page-table root, marks the task faulted and invokes task-handle cleanup.
Kernel faults, missing active contexts and other exception vectors remain fatal.
Desktop session builds now enable the gate; see [desktop recovery](desktop-crash-recovery.md).

Each of the NX, code-write, guard, invalid-instruction and divide-by-zero probes
is paired with a healthy PE task. The test verifies vectors/error codes and
page-fault addresses, checks the actual UD2/DIV instruction bytes, runs the healthy peer to status 42,
drops both page owners and checks frame reuse before repeating. The following
native ELF tasks must also finish. Run the recovery build with
`--expect-pe-recovery`. `pe-kernel-fault-self-test` adds a deliberate kernel UD2
after all recovery checks; `--expect-pe-kernel-fault` requires the fatal diagnostic.

The PE gate uses the unavailable file service. A separate native [file crash
recovery gate](file-crash-recovery.md) now checks real open-file/orphan cleanup.
A basic desktop recovery notice is implemented. Other exception classes, SMP and individual frame reclamation
while long-lived peers remain active are not yet qualified. Paired allocations
are reclaimed only after both tasks finish.

The non-page probes run after page faults, so stale CR2 values must be cleared
rather than reported as fault addresses. Both #UD and #DE lack a CPU-pushed
error code; these tests also cover the normalized software error-code slot.
