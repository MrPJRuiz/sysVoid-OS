# Native storage read performance

The large-folder USB workflow exposed excessive repeated metadata I/O. The old
MountedNvme adapter inherited the Device default page read, issuing eight
512-byte commands for a 4096-byte page. Repeated pathname and directory lookups
also re-read the same pages during each streamed chunk.

MountedNvme now issues one native page read, with checked namespace and partition
bounds, through the existing aligned DMA page. Cached wraps the mounted device
with sixteen fixed read slots (64 KiB of page payload plus tags). Sector misses
prefetch a full page only when that complete page fits the device. A partial
final page retains per-sector validity and reads only the requested sector.
The same wrapper runs in the hosted filesystem driver.

## Coherency and limits

- Cache lookup checks page tags and per-sector validity. FIFO replacement is
  bounded and requires no allocation or growing manifest.
- Every write, flush and discard invalidates all read slots before forwarding,
  including operations that later fail. There is no writeback cache, deferred
  write or change to journal ordering, durability barriers or TRIM policy.
- Failed reads invalidate all slots and never publish partial data as valid.
  Cache page bytes are zeroized when the wrapper is dropped.
- The wrapper borrows the device exclusively. External simultaneous writes are
  outside this single-authority mount model. Authentication and permissions still
  run above the device layer for every file operation.
- Integration remains opt-in under the mutation self-test backend. Normal boot
  preview images retain their existing read-only behavior and physical-device
  mutation guards.

## Reproducing the large native workflow

After preparing the pinned development tools:

```sh
source .test-tools/env.sh
uv run --no-project python scripts/check_account_ui.py "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" --qemu "$SYSVOID_QEMU" --large-folder
```

This executes graphical first-user setup, reboot/login, actual USB input, file
and folder transfers and cancellation. The full copied tree contains 4,202,667
file bytes, including a nested 4 MiB + 123 byte binary and empty nodes. Independent
debugfs reads compare all resulting file bytes, then e2fsck checks consistency.
The harness also checks that bytes outside the disposable root partition did not
change. Default transfer completion deadline: 60 seconds.

December 5, 2026 development measurements under QEMU TCG:

| Implementation | Large folder copy observation |
| --- | --- |
| Uncached sector reads | 2,101,265 bytes after 165.204 seconds; failed 180-second diagnostic deadline |
| One-page prefetch cache | Completed in 49.314 seconds wall time |
| Sixteen-page read cache | Completed in 8.939 seconds wall time; 8.634 seconds kernel transfer interval |

The final kernel interval recorded 22,787 successful read commands carrying
182,296 sectors. Opt-in account UI serial diagnostics report only byte counts,
elapsed milliseconds and command/sector counts; they do not log file contents,
passwords or filenames. Hexadecimal serial values are diagnostic output, while
the harness prints wall seconds directly. The wall interval includes input and
completion polling, and is not identical to the kernel interval.

These are individual emulator observations, not stable benchmark guarantees or
physical NVMe performance claims. The original timeout is resolved for this
fixture; general workloads and physical hardware still require qualification.

## Regression coverage

The final implementation passes 43 shared Rust tests, including page/sector
reuse, tail bounds, overflow rejection, FIFO replacement, failed fills and
invalidation on successful and partially failed mutations. All 19 quick hosted
storage suites exercise the wrapper, including interruption/recovery, read-only
preservation, 100 MB streaming copies and folder transfer cleanup.

Native cases ext4-mutation, ext4-mutation-groups and file-syscalls-groups verify
NVMe integration, multiple block groups, access checks, handles, remounts and
filesystem consistency. Default, all-feature, desktop preview and account preview
build checks and formatting checks also pass. Re-run these checks after changing
the cache or adapter; passing the standalone cache tests is insufficient.
