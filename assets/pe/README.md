# Original Windows-format parser fixture

`return42.exe` is a 1024-byte x86-64 PE32+ console image built from
`apps/pe-fixture/main.rs` using the pinned Rust 1.100.1 toolchain's COFF object
emission and bundled LLVM linker. It has no imported DLLs or Microsoft runtime
payload. Its original source follows this repository's Apache-2.0 license.

Rebuild with `uv run --no-project python scripts/build_pe_fixture.py` after
loading `.test-tools/env.sh` (or preparing the pinned toolchain yourself).
The linker uses a zero timestamp. The qualified build SHA256 is:

`be94bc08faad7a273aabe5f46bd4829f2f9645addbc69850fc336ee301b6ca69`

The entry function's code returns 42 when called with the appropriate ABI.
This milestone only inspects/stages its bytes. It does not execute the fixture
or demonstrate Windows API, installer, DirectX or anti-cheat compatibility.
