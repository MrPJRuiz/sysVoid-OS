# Current development handoff

Main remains at fully qualified `fae8afd`. Continue on `dev/win32-d3d12-owned-backing-staging`, based on `85cf6e9`.

## Supervisor-owned graphics context storage (staging)

The larger texture branch at `85cf6e9` passed focused native QEMU
qualification (run 214, 47825474343). The full suite must still pass.

The new branch places each experimental D3D12 context in a dedicated,
page-aligned span of writable conventional physical memory rather than
embedding its large resource arrays in every Task stack record. Frame
selection uses a private allocator cursor, skips the framebuffer and
commits the cursor only on success. The typed owner is unique, remains
supervisor-only, and scrubs the whole span on drop. The native scheduler
checks peer spans do not overlap, neither is readable via guest pointers,
and every word is zero after retirement before rewinding its checkpoint.
Hosted tests verify span alignment, exclusion, overflow and drop scrubbing.

The 16 KiB per-resource bound and three slots remain. This milestone
moves committed resource storage off the task stack but does not yet
implement independent variable-size resource allocations or replace the
inline transactional submission snapshot. Normal kernel stack sizing is
unchanged. Qualification pending.

Next: variable-size resource backing and off-stack transactional scratch storage.
