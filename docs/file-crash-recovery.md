# Native file crash recovery qualification

The shared opt-in `user-fault-recovery` exception gate is now qualified with
real task-owned file handles on the disposable native NVMe/ext4 fixture, in
addition to the import-free PE memory probes. Desktop session builds now enable this gate and provide a
[recovery notice](desktop-crash-recovery.md). This work does not add Windows file APIs.

## Test sequence

The original native ELF probe accepts a development-only patched byte after its
unique `SYSVOID FILE ABORT AFTER UNLINK` marker. Value zero keeps the normal
probe, one keeps the older unexpected-exit test, and two makes task 1 read its
supervisor-only alias immediately after renaming and unlinking an open file.
Values three and four inject UD2 and divide-by-zero instead. Task 2 continues
the complete normal file-call sequence with its own identity.
The byte is patched only in the disposable boot volume, never in the source or
normal compiled program. No arbitrary application is launched by this gate.

The scheduler verifies a ring-3 protection page fault (vector 14, error 5) at
the expected supervisor alias. Its fault exit restores the boot address space,
disarms the slice timer, marks the context finished and calls the same trusted
`Service::close_task` hook used by normal exit. The real service releases that
task's handles, including its last reference to the unlinked inode. The healthy
peer continues its file operations and exits with status 7. The service must
report two task cleanups, no remaining handles, and an idle maintenance pass.
The kernel checks that the file namespace is gone, syncs and reopens ext4 for
read-only validation, then quiesces the NVMe controller. Paired user frames must
also be reusable. This is application termination, not instruction retry or
Windows structured exception handling.

## Reproduce

```sh
source .test-tools/env.sh
uv run --no-project python scripts/check_storage.py \
  "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" --qemu "$SYSVOID_QEMU" \
  --case file-syscalls-recovery --case file-syscalls-recovery-groups \
  --case file-syscalls-recovery-preemption \
  --case file-syscalls-invalid-recovery-preemption \
  --case file-syscalls-divide-recovery-preemption
```

The first two cases use ordinary and multi-group ext4 layouts. The preemption
cases additionally require the timer to interrupt task 1 before its fault.
Each case needs explicit recovery/cleanup markers and the healthy peer's actual
exit event, then the host runs `e2fsck -fn` and verifies the disk guards through
the existing storage smoke harness. Existing normal and unexpected-exit probes
remain separate regressions. The hosted file dispatcher test also checks that
closing task 1 invalidates its token while task 2's token remains usable.

## Remaining scope

Page faults, invalid instructions and divide errors from active ring-3 contexts
are recoverable by this gate. Non-page fault records require a zero address slot.
Other exceptions and kernel faults remain fatal. The desktop has a basic recovery
notice; automatic restart, persistent crash records, a general Windows runtime, SMP fault
recovery or independent frame reclamation with long-lived peers is qualified.
Filesystem or cleanup failures still propagate as errors; they are not reported
as successful recovery. This gate does not roll back completed user file writes
or undo a user's completed unlink operation.
