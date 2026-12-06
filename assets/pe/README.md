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
The data-staging test only inspects this fixture. The separate restricted execution
test uses `return42-user.exe`, built from original `apps/pe-fixture/user.rs` source
at the supported high preferred base. It checks user privilege, Win64 stack setup
and private writable data before returning 42.

`probe-nx.exe`, `probe-write.exe` and `probe-guard.exe` are generated from that
source with deliberate invalid accesses. `probe-invalid.exe` executes UD2 and
`probe-divide.exe` divides by zero. The recovery gate pairs all five faulty
images with healthy peers. Separate terminal diagnostic builds remain available
for page protections. The additional `relocated.exe` is built from original `apps/pe-fixture/reloc.rs`
with an ordinary preferred base and two DIR64 fixups. See [relocation proof](../../docs/pe-relocation.md).
The additional `imports.exe` is linked against an original scratch test DLL/import
library to request AddOne by name and ordinal 7. Its sources and definition file
are in `apps/pe-fixture/`. The original `exports.dll` is also checked in for
[export inspection](../../docs/pe-exports.md); it is not installed as an OS component. See
[import inspection](../../docs/pe-imports.md).
All ten fixtures are rebuilt by the same script without a
Windows SDK, imported DLLs or proprietary payload. See [execution scope](../../docs/pe-execution.md).
These tests do not demonstrate Windows API, installer, DirectX or anti-cheat compatibility.

## Additional fixture SHA256

- `probe-divide.exe`: `1c144f757cbd307661a78c9e4aa12c2b26e047f132233cd4d20127e7557b8958`
- `probe-guard.exe`: `682492c5852300d8145b22a49252be05de888132d5cc338cb2da112e5435dd06`
- `probe-invalid.exe`: `9a4ced36f6fb1d40e49066f832ae836666d40ab230b1a952f9ac1cc68b468dbd`
- `probe-nx.exe`: `7ba15568da163d22b09f6bd064b7c82154fce1c5097f741406cd0c9fc6c1e9b4`
- `probe-write.exe`: `185aa9a41f6251b30a4c56905ca0bf1ad1ee096a75d06f292e39f909ece60fbc`
- `return42-user.exe`: `5d77624a21ba11e763f76a3f20239e22c07e6e740535b71c21a90a405665799c`

- `relocated.exe`: `1a5a54b8d52037d3c8a8269b5cd6d8de1efbc5866700c8c486d753c0ec30be21`

- `imports.exe`: `bc87276ff5d39d7144fd7d0a3b9d5166534236327350d532bc4600041d5aee6c`

- `exports.dll`: `b321ee5d254cd71cc90a3385e72784ff248b8d231e5ed776d726f26254381277`
