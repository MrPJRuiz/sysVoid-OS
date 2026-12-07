# Current development handoff

Main is `eb117cb` (fully qualified run 216). The corrected 128-texel branch
at `5b8ca48` passed all ten focused steps in run 220 (47829209009);
full regression qualification remains required. Continue shader work on
`dev/win32-d3d12-dxil-container-staging`.

## DirectX shader container inspection (staging)

An independent, allocation-free Rust parser recognizes DXBC envelopes,
DXIL shader model 6 headers, and legacy shader-model 4/5 token containers.
It rejects malformed lengths, offset tables, overlapping/duplicate parts,
and out-of-range DXIL bitcode. The inspection budget is 1 MiB and 32 parts;
unknown ancillary parts are reported rather than interpreted. The parser
neither authenticates container hashes nor validates LLVM instructions,
metadata, signatures, or GPU executable semantics. Synthetic structural
fixtures are not compiler-generated executable shaders. Standard shader
execution and public pipeline creation remain unsupported.

Reference format: https://github.com/microsoft/DirectXShaderCompiler/blob/main/include/dxc/DxilContainer/DxilContainer.h
and https://github.com/microsoft/DirectXShaderCompiler/blob/main/docs/DXIL.rst .
Build the offline inspector with `rustc --edition=2024 scripts/shader_inspect.rs -o shader-inspect`,
then run `./shader-inspect FILE`. Native graphics gates require a successful
structural probe and malformed-range refusal; hosted tests include truncation,
corruption, legacy token recognition and part ordering. Qualification pending.

Next: compiler-produced shader fixtures, bounded LLVM bitstream decoding,
semantic and signature validation, then a qualified execution subset.
