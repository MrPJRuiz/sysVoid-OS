# Current development handoff

Continue on `dev/win32-d3d12-dxil-bitstream-staging` based on `527734d`. Prior corrected graphics run 220 is still in full regression.

## Bounded LLVM bitstream decoder (staging)

Shader-container focused native run 223 (47829868961) passed all eleven steps;
full regression remains pending. This branch adds a separate bitstream layer
for LLVM records, not an LLVM IR interpreter or shader runtime.

The decoder reads nested blocks, bounded fixed and VBR integers, literal
operands, local and BLOCKINFO-inherited abbreviations, arrays, Char6 fields
and aligned blobs. It exposes record code, enclosing block ID, decoded
operands and optional blob to a visitor. Output is provisional until the
entire stream passes structural checks. Limits include 1 MiB input, 12 nested
levels, 32 local abbreviations, 96 inherited definitions, 24 abbreviation
operands, 4096 values per record, and bounded aggregate counts. Exactly one
top-level module is required. Malformed widths, overflowing VBR fields,
truncation, invalid IDs and out-of-range blocks are rejected.

Reference: https://llvm.org/docs/BitCodeFormat.html . The offline inspector
now decodes DXIL payloads or raw LLVM bitcode with `--bitcode`. CI compiles
a small original HLSL function with Clang's DXIL-targeted frontend and
inspects its LLVM bitcode. This input is not a DXC-validated executable
shader. Native tests decode a minimal synthetic module and reject an
oversized block. Hosted tests exercise abbreviation inheritance, arrays,
Char6, blobs, truncations, mutation, nesting and operand budgets. No standard
shader semantics, authentication, or hardware execution is claimed.

Next: qualify this decoder, add compiler-produced DXIL containers, interpret
module/type/function/metadata records and validate a limited shader IR.
