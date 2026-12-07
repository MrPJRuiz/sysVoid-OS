# Current development handoff

Continue on `dev/win32-d3d12-graphics-page-pool-staging`, based on texture-format commit `0541e5b`.
Variable-size textures passed CI run 207 (47818421222). Additional-format
qualification run 208 (47820865930) was still running at the last check.
Main remains unchanged.

## Shared graphics mapping frame pool (staging)

A task reserves eight physical mapping frames at preparation (32 KiB total).
Each resource can lease one through four frames (up to 16 KiB), selected
independently of physical contiguity, and receives a contiguous virtual
mapping inside its existing guarded 64 KiB slot. Leases are exclusive;
exhaustion fails without changing existing leases or publishing a pointer.
Unmap/release validates all entries before revocation, zeroes leased frames,
and returns them to the pool. No kernel frame allocation occurs at syscall
time. Two maximum-size resources can be mapped simultaneously; a third
mapping must fit the remaining page budget. Kernel transactional backing
arrays remain bounded and inline; this is not a general-purpose GPU heap.
Synthetic GPU addresses reserve 16 KiB per resource, 64 KiB per generation.
Existing 32x32 render-target and copy-only format limits are unchanged.

Hosted regressions cover fragmentation, exhaustion, failed-map retry,
16 KiB buffer copies, range boundaries, zeroed reuse and peer isolation.
Native footprint probes use four-page uploads/readbacks at offset 8192;
the first case also exhausts the pool, releases a lease and verifies a
fresh zeroed mapping without changing the other resource's readback.
Qualification pending on the new branch.

Next after qualification: extend the bounded kernel backing allocator and
texture dimensions; continue standard shader and device work. Native hardware
GPU support and general Direct3D feature levels remain unavailable.
