# Current development handoff

Main remains at `fae8afd` (fully qualified run 213). Continue on `dev/win32-d3d12-variable-backing-staging` based on `97ad551`.

## Variable-sized graphics backing and transaction bank (staging)

The owned backing branch passed focused native QEMU run 215 (47826090257).
The complete OS regression suite is still required.

Each D3D12 context now owns two supervisor-only 48 KiB banks: committed
resource storage and transactional scratch. A resource reserves only its
page-rounded logical size (one through four 4 KiB pages), not a dedicated
16 KiB inline array. Slot identity and generation-tagged synthetic addresses
remain independent of backing offsets. Final release scrubs the span and
compacts the remaining live spans without changing guest mappings or data.
The bounded three-slot allocation budget is unchanged. No physical GPU
memory is exposed or allocated.

Submission stages only leased spans in the supervisor scratch bank. On
success, committed storage is updated; on failure, committed bytes and
resource state remain unchanged. Scratch is scrubbed in either case.
Depth and stencil snapshots are still small stack arrays. Hosted regressions
exercise sizing, relocation, zeroed reuse, generation checks and scratch
retirement; the existing native PE probes continue checking mapped uploads,
readbacks and independent process lifetime. Full qualification pending.

Next: expand resource limits only after native validation; then standard shader and pipeline work.
