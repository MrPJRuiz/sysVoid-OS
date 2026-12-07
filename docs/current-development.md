# Current development handoff

Main at `85cf6e9` is fully qualified. Continue on `dev/win32-d3d12-eight-page-staging` based on `eb117cb`.

## Eight-page graphics resources (staging)

The 64x64 texture implementation at `85cf6e9` passed both jobs in run 214
(74 steps) and was fast-forwarded to main. The variable-backing implementation
passed focused native QEMU qualification in run 216 (47826890355); full
regression qualification is still required.

This milestone doubles the experimental per-resource limit from 16 KiB to
32 KiB. Each context has 24-page committed and scratch banks (96 KiB each)
and a 16-page CPU mapping pool. Resource backing ownership masks are 32 bits;
the synthetic address stride reserves 32 KiB per slot and 128 KiB per
generation. Three logical resource slots and the 64 KiB guarded user virtual
mapping stride remain unchanged. Texture dimensions remain 64x64 copy-only
and 32x32 render-target. This remains a bounded software implementation.

Hosted tests verify eight-page mapping, allocation exhaustion, full 32 KiB
copy and zeroed reuse. Native PE tests transfer textures into the upper
16 KiB of 32 KiB mapped buffers, verify every byte including padding, and
exercise pool exhaustion and protected peer retention. Qualification pending.

Next: qualify the larger buffer contract before increasing texture dimensions or beginning standard shader execution.
