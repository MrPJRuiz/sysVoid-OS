#!/usr/bin/env bash
# Reproducible hosted and native DXIL qualification; no tool installation or real disk access.
# Use the checksum-pinned DXC release identified in .github/workflows/real-dxc-signatures.yml.
set -euo pipefail
phase=preflight
trap 'printf "FAIL: DXIL qualification phase=%s line=%s exit=%s\n" "$phase" "$LINENO" "$?" >&2' ERR
usage() { printf '%s\n' 'usage: bash scripts/qualify_dxil.sh DXC_ROOT [--host-only]' >&2; }
if (( $# < 1 || $# > 2 )); then usage; exit 2; fi
if [[ $# == 2 && $2 != --host-only ]]; then usage; exit 2; fi
host_only=${2:-}
compiler=$(realpath -e -- "$1") || { echo 'DXC_ROOT does not exist' >&2; exit 2; }
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)
cd "$root"
for tool in rustc python3; do
    command -v "$tool" >/dev/null || { echo "Missing prerequisite: $tool" >&2; exit 2; }
done
[[ -x "$compiler/bin/dxc" && -d "$compiler/lib" ]] || { echo 'DXC_ROOT must contain bin/dxc and lib/' >&2; exit 2; }
export LD_LIBRARY_PATH="$compiler/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
if [[ $host_only != --host-only ]]; then
    for tool in cargo qemu-system-x86_64; do
        command -v "$tool" >/dev/null || { echo "Missing prerequisite: $tool" >&2; exit 2; }
    done
    code=${OVMF_CODE:-/usr/share/OVMF/OVMF_CODE_4M.fd}
    vars=${OVMF_VARS:-/usr/share/OVMF/OVMF_VARS_4M.fd}
    [[ -f $code && -f $vars ]] || { echo 'Set OVMF_CODE and OVMF_VARS to matching firmware files' >&2; exit 2; }
fi
work=$(mktemp -d "${TMPDIR:-/tmp}/sysvoid-dxil.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
mkdir -p "$work/fixtures"
fixtures=$work/fixtures
phase=toolchain
rustc --version
"$compiler/bin/dxc" --version
phase=rust-tests
rustc --edition=2024 --test --target x86_64-unknown-linux-gnu scripts/shader_inspect.rs -o "$work/shader-tests"
RUST_MIN_STACK=8388608 "$work/shader-tests"
rustc --edition=2024 --target x86_64-unknown-linux-gnu scripts/shader_inspect.rs -o "$work/shader-inspect"
phase=signature-qualification
python3 scripts/check_dxc_signatures.py --self-test
python3 scripts/fixtures/shader_signature_fixture.py "$work"
python3 scripts/check_dxc_signatures.py --structural-fixtures "$work" --inspector "$work/shader-inspect"
python3 scripts/check_dxc_signatures.py --dxc "$compiler/bin/dxc" --inspector "$work/shader-inspect" --metadata
phase=compiler-fixtures
printf '%s\n' 'float4 main(float4 p : POSITION) : SV_Position { return p; }' > "$fixtures/vertex.hlsl"
printf '%s\n' 'float4 main(float4 p : SV_Position) : SV_Target { return float4(p.y,p.x,p.z,p.w); }' > "$fixtures/pixel.hlsl"
printf '%s\n' 'float4 main(float4 p : SV_Position) : SV_Target { precise float a = p.x * 3.0e38f; return float4(a,p.y,p.z,p.w); }' > "$fixtures/overflow.hlsl"
"$compiler/bin/dxc" -T vs_6_0 -E main -Fo "$fixtures/vertex.dxil" "$fixtures/vertex.hlsl"
"$compiler/bin/dxc" -T ps_6_0 -E main -Fo "$fixtures/pixel.dxil" "$fixtures/pixel.hlsl"
"$compiler/bin/dxc" -Gis -T ps_6_0 -E main -Fo "$fixtures/overflow.dxil" "$fixtures/overflow.hlsl"
printf '%s\n' '#define ROOT_SIGNATURE "RootFlags(ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT)"' > "$fixtures/root.hlsl"
"$compiler/bin/dxc" -T rootsig_1_0 -E ROOT_SIGNATURE -Fo "$fixtures/root10.bin" "$fixtures/root.hlsl"
"$compiler/bin/dxc" -T rootsig_1_1 -E ROOT_SIGNATURE -Fo "$fixtures/root11.bin" "$fixtures/root.hlsl"
printf '%s\n' '#define ROOT_SIGNATURE "RootFlags(ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT), CBV(b0)"' > "$fixtures/cbv10.hlsl"
printf '%s\n' '#define ROOT_SIGNATURE "RootFlags(ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT), CBV(b0, flags=DATA_VOLATILE)"' > "$fixtures/cbv11.hlsl"
"$compiler/bin/dxc" -T rootsig_1_0 -E ROOT_SIGNATURE -Fo "$fixtures/cbv10.bin" "$fixtures/cbv10.hlsl"
"$compiler/bin/dxc" -T rootsig_1_1 -E ROOT_SIGNATURE -Fo "$fixtures/cbv11.bin" "$fixtures/cbv11.hlsl"
printf '%s\n' 'cbuffer C : register(b0) { float4 tint; }; float4 main(float4 p : SV_Position) : SV_Target { return p * tint; }' > "$fixtures/cbv_pixel.hlsl"
"$compiler/bin/dxc" -Gis -T ps_6_0 -E main -Fo "$fixtures/cbv_pixel.dxil" "$fixtures/cbv_pixel.hlsl"
printf '%s\n' '#define ROOT_SIGNATURE "RootFlags(ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT), DescriptorTable(SRV(t0, flags=DESCRIPTORS_VOLATILE|DATA_VOLATILE), visibility=SHADER_VISIBILITY_PIXEL)"' > "$fixtures/srv.hlsl"
"$compiler/bin/dxc" -T rootsig_1_1 -E ROOT_SIGNATURE -Fo "$fixtures/srv.bin" "$fixtures/srv.hlsl"
printf '%s\n' 'Texture2D<float4> T : register(t0); float4 main(float4 p : SV_Position) : SV_Target { return T.Load(int3(1,2,0)) + p; }' > "$fixtures/srv_pixel.hlsl"
"$compiler/bin/dxc" -Gis -T ps_6_0 -E main -Fo "$fixtures/srv_pixel.dxil" "$fixtures/srv_pixel.hlsl"
printf '%s\n' '#define ROOT_SIGNATURE "RootFlags(ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT), DescriptorTable(SRV(t0), visibility=SHADER_VISIBILITY_PIXEL)"' > "$fixtures/srv10.hlsl"
"$compiler/bin/dxc" -T rootsig_1_0 -E ROOT_SIGNATURE -Fo "$fixtures/srv10.bin" "$fixtures/srv10.hlsl"
for filter in POINT LINEAR; do
    if [[ $filter == POINT ]]; then mode=FILTER_MIN_MAG_MIP_POINT; else mode=FILTER_MIN_MAG_MIP_LINEAR; fi
    printf '%s\n' "#define ROOT_SIGNATURE \"RootFlags(ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT), DescriptorTable(SRV(t0, flags=DESCRIPTORS_VOLATILE|DATA_VOLATILE), visibility=SHADER_VISIBILITY_PIXEL), StaticSampler(s0, filter=$mode, addressU=TEXTURE_ADDRESS_CLAMP, addressV=TEXTURE_ADDRESS_CLAMP, addressW=TEXTURE_ADDRESS_CLAMP, mipLODBias=0, maxAnisotropy=1, comparisonFunc=COMPARISON_ALWAYS, borderColor=STATIC_BORDER_COLOR_TRANSPARENT_BLACK, minLOD=0, maxLOD=0, visibility=SHADER_VISIBILITY_PIXEL)\"" > "$fixtures/sample-$filter.hlsl"
    "$compiler/bin/dxc" -T rootsig_1_1 -E ROOT_SIGNATURE -Fo "$fixtures/sample-$filter.bin" "$fixtures/sample-$filter.hlsl"
done
printf '%s\n' 'Texture2D<float4> T : register(t0); SamplerState S : register(s0); float4 main(float4 p : SV_Position) : SV_Target { return T.SampleLevel(S,p.xy,0) + p; }' > "$fixtures/sampled.hlsl"
"$compiler/bin/dxc" -Gis -T ps_6_0 -E main -Fo "$fixtures/sampled.dxil" "$fixtures/sampled.hlsl"
sed 's/, flags=DESCRIPTORS_VOLATILE|DATA_VOLATILE//' "$fixtures/sample-POINT.hlsl" > "$fixtures/sample-POINT10.hlsl"
"$compiler/bin/dxc" -T rootsig_1_0 -E ROOT_SIGNATURE -Fo "$fixtures/sample-POINT10.bin" "$fixtures/sample-POINT10.hlsl"
printf '%s\n' '#define ROOT_SIGNATURE "RootFlags(ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT), DescriptorTable(SRV(t0, flags=DESCRIPTORS_VOLATILE|DATA_VOLATILE), visibility=SHADER_VISIBILITY_PIXEL), DescriptorTable(Sampler(s0, flags=DESCRIPTORS_VOLATILE), visibility=SHADER_VISIBILITY_PIXEL)"' > "$fixtures/dynamic.hlsl"
"$compiler/bin/dxc" -T rootsig_1_1 -E ROOT_SIGNATURE -Fo "$fixtures/dynamic.bin" "$fixtures/dynamic.hlsl"
for address in WRAP MIRROR BORDER; do
    sed "s/TEXTURE_ADDRESS_CLAMP/TEXTURE_ADDRESS_$address/g" "$fixtures/sample-POINT.hlsl" > "$fixtures/static-$address.hlsl"
    "$compiler/bin/dxc" -T rootsig_1_1 -E ROOT_SIGNATURE -Fo "$fixtures/static-$address.bin" "$fixtures/static-$address.hlsl"
done
printf '%s\n' 'Texture2D<float4> T : register(t0); SamplerState S : register(s0); float4 main(float4 p : SV_Position) : SV_Target { return T.SampleLevel(S,p.xy,1) + p; }' > "$fixtures/mip.hlsl"
"$compiler/bin/dxc" -Gis -T ps_6_0 -E main -Fo "$fixtures/mip.dxil" "$fixtures/mip.hlsl"
phase=hosted-draw
rustc --edition=2024 --target x86_64-unknown-linux-gnu --cfg dxil_stage_host scripts/check_dxil_draw.rs -o "$work/check-dxil-draw"
"$work/check-dxil-draw" "$fixtures/vertex.dxil" "$fixtures/pixel.dxil" "$fixtures/overflow.dxil" "$fixtures/root10.bin" "$fixtures/root11.bin" "$fixtures/cbv10.bin" "$fixtures/cbv11.bin" "$fixtures/cbv_pixel.dxil" "$fixtures/srv.bin" "$fixtures/srv_pixel.dxil" "$fixtures/sample-POINT.bin" "$fixtures/sample-LINEAR.bin" "$fixtures/sampled.dxil" "$fixtures/dynamic.bin" "$fixtures/static-WRAP.bin" "$fixtures/static-MIRROR.bin" "$fixtures/static-BORDER.bin" "$fixtures/mip.dxil"
echo 'PASS: hosted DXIL qualification'
if [[ $host_only == --host-only ]]; then exit 0; fi
export SYSVOID_DXIL_VERTEX_FIXTURE="$fixtures/vertex.dxil"
export SYSVOID_DXIL_PIXEL_FIXTURE="$fixtures/pixel.dxil"
export SYSVOID_DXIL_OVERFLOW_FIXTURE="$fixtures/overflow.dxil"
export SYSVOID_DXIL_ROOT10_FIXTURE="$fixtures/root10.bin"
export SYSVOID_DXIL_ROOT11_FIXTURE="$fixtures/root11.bin"
export SYSVOID_DXIL_SRV_PIXEL_FIXTURE="$fixtures/srv_pixel.dxil"
export SYSVOID_DXIL_SRV10_FIXTURE="$fixtures/srv10.bin"
export SYSVOID_DXIL_SRV11_FIXTURE="$fixtures/srv.bin"
export SYSVOID_DXIL_SAMPLED_PIXEL_FIXTURE="$fixtures/sampled.dxil"
export SYSVOID_DXIL_POINT10_FIXTURE="$fixtures/sample-POINT10.bin"
export SYSVOID_DXIL_LINEAR11_FIXTURE="$fixtures/sample-LINEAR.bin"
export SYSVOID_DXIL_DYNAMIC_ROOT_FIXTURE="$fixtures/dynamic.bin"
export SYSVOID_DXIL_MIP_PIXEL_FIXTURE="$fixtures/mip.dxil"
export SYSVOID_DXIL_CBV_PIXEL_FIXTURE="$fixtures/cbv_pixel.dxil"
export SYSVOID_DXIL_CBV10_FIXTURE="$fixtures/cbv10.bin"
export SYSVOID_DXIL_CBV11_FIXTURE="$fixtures/cbv11.bin"
phase=native-build
python3 scripts/build_pe_fixture.py
cargo build --release --locked --offline --features dxil-pe-self-test --target-dir "$work/native"
cargo build --release --locked --offline --manifest-path apps/boot-check/Cargo.toml --target x86_64-unknown-none --target-dir "$work/boot"
phase=native-qemu
python3 scripts/smoke_boot.py "$code" "$vars" --image "$work/native/x86_64-unknown-uefi/release/sysvoid.efi" --program "$work/boot/x86_64-unknown-none/release/boot-check" --expect-dxil-pe
echo 'PASS: native DXIL QEMU qualification'
