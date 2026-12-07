# Current development handoff

Main remains at `57ddeba` (orientation/culling). The last recorded completed
local qualification is `a1d1b3c` (57 hosted tests and native QEMU gate).
Mapped-texture CI run 201 passed the hosted suite and earlier graphics gates,
but the final QEMU gate stopped at `DXGI plan refused` before the expanded
footprint client ran. The likely cause is its larger PE image. The latest
branch permits a fourth 4 KiB image page only for that trusted fixture;
all other executable and DLL size restrictions remain unchanged. Run 202
for the three-resource pool was still in progress at the last inspection.

Continue on `dev/win32-d3d12-large-buffers-staging`, based on
`dev/win32-d3d12-three-resources-staging` at `fc2f957`.

Implemented a bounded 8192-byte graphics buffer capacity (previously 4096),
two independently reserved physical frames per resource, and contiguous
task-local virtual mappings of only the required pages. Full-span PTE
preflight precedes mapping or revocation. Both pages are zeroed on release.
Graphics synchronization prevalidates each 4096-byte chunk without changing
the generic user-copy limit. Synthetic GPU address spacing is widened to
avoid overlapping resource generations and slots. Rendering still uses the
logical 4096-byte 32x32 target, not the larger backing array.

The native footprint client now uploads and reads a complete 32x32 RGBA8
texture with 256-byte row pitch, three simultaneously live resources and
both CPU mappings spanning two pages. All 8192 readback bytes, including
row padding, are checked. A hosted test exercises the exact 8064-byte
footprint, 8193-byte rejection, page bounds and zeroing on teardown.

Qualification pending: compile, hosted tests, PE staging correction, QEMU and kernel
stack/frame budget. No new test pass is claimed. The pool remains three
resources plus dedicated depth; the device remains private and software-only.
Next after qualification: generalize bounded texture dimensions and formats,
then increase capacity with scalable backing allocation and further shader work.
