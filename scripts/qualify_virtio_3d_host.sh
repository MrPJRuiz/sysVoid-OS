#!/usr/bin/env bash
# Opt-in local virtual GPU qualification. No host installation or system changes.
# Run from the repository root with an active graphical session.
set -euo pipefail
cd "$(dirname "$0")/.."
mode=${1:-hardware}
case "$mode" in
  hardware|software) ;;
  *) echo "usage: bash scripts/qualify_virtio_3d_host.sh [hardware|software]" >&2; exit 2 ;;
esac
for command in cargo rustc python3 qemu-system-x86_64 glxinfo; do
  command -v "$command" >/dev/null || { echo "Missing prerequisite: $command" >&2; exit 2; }
done
code=${SYSVOID_OVMF_CODE:-/usr/share/OVMF/OVMF_CODE_4M.fd}
vars=${SYSVOID_OVMF_VARS:-/usr/share/OVMF/OVMF_VARS_4M.fd}
[[ -r "$code" && -r "$vars" ]] || { echo "Missing readable OVMF firmware files" >&2; exit 2; }
if [[ "$mode" == software ]]; then
  export LIBGL_ALWAYS_SOFTWARE=1
else
  unset LIBGL_ALWAYS_SOFTWARE
fi
renderer=$(glxinfo -B)
printf '%s\n' "$renderer"
if [[ "$mode" == hardware ]]; then
  grep -qi 'direct rendering: yes' <<<"$renderer" || { echo "Direct GL unavailable" >&2; exit 3; }
  if grep -Eqi 'llvmpipe|softpipe|swrast|lavapipe|software rasterizer|accelerated: no' <<<"$renderer"; then
    echo "Refusing hardware classification: software GL renderer detected" >&2; exit 3
  fi
  grep -Eqi '^OpenGL renderer string: .*(NVIDIA|AMD|Radeon|Intel|Arc)' <<<"$renderer" || {
    echo "Unrecognized renderer; inspect the host GPU manually" >&2; exit 3;
  }
fi
export SYSVOID_VIRTIO_GL_DISPLAY=${SYSVOID_VIRTIO_GL_DISPLAY:-sdl}
python3 scripts/build_pe_fixture.py
cargo build --release --locked --features virtio-3d-render-self-test --target-dir target/virtio-3d
cargo build --release --locked --manifest-path apps/boot-check/Cargo.toml --target x86_64-unknown-none --target-dir target
python3 scripts/smoke_boot.py "$code" "$vars" --image target/virtio-3d/x86_64-unknown-uefi/release/sysvoid.efi --expect-virtio-3d
if [[ "$mode" == hardware ]]; then
  echo "PASS: virtual GPU oracle with a hardware-capable host GL session."
  echo "Host GLX identity alone does not prove the QEMU context used that GPU."
  echo "Capture GPU engine activity for the QEMU process separately; this is not a native sysVoid driver qualification."
else
  echo "PASS: software-host virtual GPU protocol oracle only."
fi
