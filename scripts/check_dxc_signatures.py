#!/usr/bin/env python3
"""Qualify real DXC-generated SM6 containers against the restricted signature reader.

Requires an explicitly selected local DXC build and a built shader-inspect.
No downloading, driver execution, or claim of executable shader validation.
"""
import argparse
from pathlib import Path
import subprocess
import tempfile

VERTEX = """float4 main(float4 pos : POSITION) : SV_Position {
    return pos;
}
"""
PIXEL = """float4 main(float4 pos : SV_Position) : SV_Target {
    return float4(pos.x, pos.y, 0.25f, 1.0f);
}
"""
INCOMPATIBLE_PIXEL = """float4 main(float4 color : COLOR0) : SV_Target {
    return color;
}
"""

def invoke(command, *, success=True, marker=None):
    result = subprocess.run(command, capture_output=True, text=True, timeout=60)
    if (result.returncode == 0) != success or (marker and marker not in result.stdout.splitlines()):
        raise RuntimeError(f"unexpected result for {command}: {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dxc", required=True, type=Path, help="path to a selected DXC executable")
    parser.add_argument("--inspector", required=True, type=Path, help="path to built shader-inspect")
    args = parser.parse_args()
    dxc, inspector = str(args.dxc.resolve()), str(args.inspector.resolve())
    print(invoke([dxc, "--version"]).strip())
    with tempfile.TemporaryDirectory(prefix="sysvoid-dxc-") as temporary:
        root = Path(temporary)
        binaries = {}
        for name, profile, source in (
            ("vertex", "vs_6_0", VERTEX),
            ("pixel", "ps_6_0", PIXEL),
            ("incompatible", "ps_6_0", INCOMPATIBLE_PIXEL),
        ):
            hlsl, binary = root / f"{name}.hlsl", root / f"{name}.dxil"
            hlsl.write_text(source, encoding="ascii")
            invoke([dxc, "-T", profile, "-E", "main", "-Fo", str(binary), str(hlsl)])
            binaries[name] = str(binary)
            print(invoke([inspector, "--signatures", str(binary)]).strip())
        v, p, bad = (binaries[name] for name in ("vertex", "pixel", "incompatible"))
        invoke([inspector, "--link-signatures", v, p], marker="simple_float4_link=true")
        invoke([inspector, "--link-signatures", p, v], success=False)
        invoke([inspector, "--link-signatures", v, bad], success=False)
    print("DXC structural signature/linkage qualification passed; execution not tested.")

if __name__ == "__main__":
    main()
