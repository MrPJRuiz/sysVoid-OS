#!/usr/bin/env python3
"""Qualify real DXC-generated SM6 containers against the restricted signature reader.

Requires an explicitly selected local DXC build and a built shader-inspect.
No downloading, driver execution, or claim of executable shader validation.
"""
import argparse
from pathlib import Path
import subprocess
import struct
import tempfile
import unittest
from unittest.mock import patch

VERTEX = """float4 main(float4 pos : POSITION) : SV_Position {
    return pos;
}
"""
PIXEL = """float4 main(float4 pos : SV_Position) : SV_Target {
    return float4(pos.y, pos.x, pos.z, pos.w);
}
"""
INCOMPATIBLE_PIXEL = """float4 main(float4 color : COLOR0) : SV_Target {
    return color;
}
"""

def invoke(command, *, marker=None, expected_error=None):
    """Only a deliberate inspector rejection counts as a negative pass."""
    result = subprocess.run(command, capture_output=True, text=True, timeout=60)
    expected_code = 1 if expected_error else 0
    if (result.returncode != expected_code
            or (marker and marker not in result.stdout.splitlines())
            or (expected_error and (
                result.stdout.strip()
                or result.stderr.strip() not in {f"Shader inspection refused: {e}" for e in (expected_error if isinstance(expected_error, tuple) else (expected_error,))}
            ))):
        raise RuntimeError(f"unexpected result for {command}: {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout


class HarnessTests(unittest.TestCase):
    def check_result(self, code, stdout="", stderr="", **kwargs):
        result = subprocess.CompletedProcess(["inspector"], code, stdout, stderr)
        with patch("subprocess.run", return_value=result):
            return invoke(["inspector"], **kwargs)

    def test_success_requires_exact_marker(self):
        self.assertEqual(self.check_result(0, "accepted\n", marker="accepted"), "accepted\n")
        with self.assertRaises(RuntimeError):
            self.check_result(0, "not accepted\n", marker="accepted")

    def test_only_expected_rejection_passes(self):
        error = "restricted signature linkage: Stage"
        diagnostic = f"Shader inspection refused: {error}\n"
        self.assertEqual(self.check_result(1, stderr=diagnostic, expected_error=error), "")
        for code, stdout, stderr in [
            (-11, "", diagnostic), (101, "", diagnostic), (2, "", diagnostic),
            (0, "", diagnostic), (1, "", "unrelated failure"),
            (1, "partial success\n", diagnostic), (1, "", diagnostic + "panic\n"),
        ]:
            with self.subTest(code=code, stdout=stdout, stderr=stderr):
                with self.assertRaises(RuntimeError):
                    self.check_result(code, stdout, stderr, expected_error=error)

    def test_timeout_is_not_rejection(self):
        with patch("subprocess.run", side_effect=subprocess.TimeoutExpired(["inspector"], 60)):
            with self.assertRaises(subprocess.TimeoutExpired):
                invoke(["inspector"], expected_error="restricted signature linkage: Stage")


def check_structural(inspector, root):
    """Exercise the actual inspector with known non-executable containers."""
    v, p, bad = (str(root / f"signature-{name}.dxil") for name in ("vs", "ps", "bad"))
    for binary, stage in ((v, 1), (p, 0)):
        report = invoke([inspector, "--signatures", binary], marker=f"signature stage={stage}")
        if "simple_float4=true" not in report.splitlines():
            raise RuntimeError(f"expected supported structural signature: {binary}")
    link = [inspector, "--link-signatures"]
    invoke(link + [v, p], marker="simple_float4_link=true")
    invoke(link + [p, v], expected_error="restricted signature linkage: Stage")
    invoke(link + [bad, p], expected_error="vertex signature: Name")
    invoke(link + [v], expected_error="missing pixel container")
    invoke(link + [v, p, "extra"], expected_error="usage: shader-inspect --link-signatures VERTEX PIXEL")
    invoke([inspector, "--signatures", bad], expected_error="signature: Name")
    invoke([inspector, "--dxil-entry", v], expected_error="DXIL entry metadata: Bitstream(Block)")
    print("Structural signature/linkage gate passed; compiler output and execution not tested.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true", help="test the qualification harness without DXC")
    parser.add_argument("--structural-fixtures", type=Path, help="directory of generated structural containers")
    parser.add_argument("--metadata", action="store_true", help="also inventory actual compiler-generated DXIL metadata records")
    parser.add_argument("--dxc", type=Path, help="path to a selected DXC executable")
    parser.add_argument("--inspector", type=Path, help="path to built shader-inspect")
    args = parser.parse_args()
    if args.self_test:
        if args.dxc or args.inspector or args.structural_fixtures or args.metadata:
            parser.error("--self-test cannot be combined with tool or fixture paths")
        suite = unittest.defaultTestLoader.loadTestsFromTestCase(HarnessTests)
        return 0 if unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful() else 1
    if args.structural_fixtures:
        if args.dxc or not args.inspector or args.metadata:
            parser.error("--structural-fixtures requires --inspector and excludes --dxc")
        check_structural(str(args.inspector.resolve()), args.structural_fixtures.resolve())
        return 0
    if not args.dxc or not args.inspector:
        parser.error("--dxc and --inspector are required for compiler qualification")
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
            stage = 1 if profile.startswith("vs_") else 0
            report = invoke([inspector, "--signatures", str(binary)], marker=f"signature stage={stage}")
            if "simple_float4=true" not in report.splitlines():
                raise RuntimeError(f"{name}: expected restricted float4 signature\n{report}")
            print(report.strip())
            if args.metadata:
                inventory = invoke([inspector, "--dxil-metadata", str(binary)])
                if not inventory.startswith("module_metadata_records="):
                    raise RuntimeError(f"{name}: missing DXIL metadata inventory")
                print(f"{name} metadata records:")
                print(inventory.strip())
                print(invoke([inspector, "--dxil-entry", str(binary)], marker=f"entry_stage={stage} entry_name=main").strip())
                print(invoke([inspector, "--dxil-binding", str(binary)], marker=f"bound_entry=main shader_model=6.0 stage={stage}").strip())
                print(invoke([inspector, "--dxil-io", str(binary)], marker="stage_io_load=1 stage_io_store=2").strip())
                evaluation = [inspector, "--dxil-eval-io", str(binary)]
                expected = "result=0.5,0.25,0.75,1" if name == "pixel" else "result=0.25,0.5,0.75,1"
                print(invoke(evaluation + ["0.25", "0.5", "0.75", "1"], marker=expected).strip())
                invoke(evaluation + ["0", "nan", "0", "1"], expected_error="DXIL stage I/O evaluation: Unsupported")
                invoke(evaluation + ["0", "1"], expected_error="four float32 input components required")
                # Change only the ISG1 semantic name. This remains a legal
                # container signature but must not bind to the DXIL metadata.
                if name == "vertex":
                    changed = bytearray(binary.read_bytes())
                    parts = struct.unpack_from("<I", changed, 28)[0]
                    offsets = struct.unpack_from(f"<{parts}I", changed, 32)
                    isg, = (offset for offset in offsets if changed[offset:offset+4] == b"ISG1")
                    data = isg + 8
                    row = data + struct.unpack_from("<I", changed, data + 4)[0]
                    semantic = data + struct.unpack_from("<I", changed, row + 4)[0]
                    if changed[semantic:semantic+9] != b"POSITION\0":
                        raise RuntimeError("unexpected vertex signature fixture")
                    changed[semantic:semantic+8] = b"POSIDION"
                    altered_signature = root / "vertex-signature-mismatch.dxil"
                    altered_signature.write_bytes(changed)
                    invoke([inspector, "--signatures", str(altered_signature)], marker="simple_float4=true")
                    invoke([inspector, "--dxil-eval-io", str(altered_signature), "1", "2", "3", "4"],
                           expected_error="DXIL stage I/O body: Entry")

                # Change only the advertised shader-model minor version in the
                # container program header. Metadata and LLVM values stay intact.
                altered = bytearray(binary.read_bytes())
                count = struct.unpack_from("<I", altered, 28)[0]
                offsets = struct.unpack_from(f"<{count}I", altered, 32)
                dxil, = (offset for offset in offsets if altered[offset:offset+4] == b"DXIL")
                version = struct.unpack_from("<I", altered, dxil + 8)[0]
                if version & 15:
                    raise RuntimeError("fixture is not SM6.0")
                struct.pack_into("<I", altered, dxil + 8, version | 1)
                mismatch = root / f"{name}-version-mismatch.dxil"
                mismatch.write_bytes(altered)
                invoke([inspector, "--dxil-binding", str(mismatch)], expected_error="DXIL module binding: Version")
        if args.metadata:
            hlsl, binary = root / "arithmetic.hlsl", root / "arithmetic.dxil"
            hlsl.write_text("""float4 main(float4 p : SV_Position) : SV_Target {
    precise float a = p.x + p.y;
    precise float b = a * p.z;
    precise float c = b - p.w;
    precise float d = p.w + 0.5f;
    return float4(a, b, c, d);
}
""", encoding="ascii")
            invoke([dxc, "-Gis", "-T", "ps_6_0", "-E", "main", "-Fo", str(binary), str(hlsl)])
            print(invoke([inspector, "--dxil-metadata", str(binary)]).strip())
            evaluation = [inspector, "--dxil-eval-io", str(binary)]
            print(invoke(evaluation + ["2", "3", "4", "1"], marker="result=5,20,19,1.5").strip())
            invoke(evaluation + ["3e38", "3e38", "4", "1"], expected_error="DXIL stage I/O evaluation: Unsupported")
        if args.metadata:
            # Exercise actual SM6.0 resource metadata rather than fabricated
            # bitcode. Keep ordinary resource-free execution isolated.
            for name, source, accepted in (
                ("cbuffer", "cbuffer C : register(b0) { float4 tint; }; float4 main(float4 p : SV_Position) : SV_Target { return p * tint; }", True),
                ("two-cbuffers", "cbuffer C : register(b0) { float4 tint; }; cbuffer D : register(b1) { float4 bias; }; float4 main(float4 p : SV_Position) : SV_Target { return p * tint + bias; }", False),
                ("texture-resource", "Texture2D<float4> T : register(t0); float4 main(float4 p : SV_Position) : SV_Target { return T.Load(int3(0,0,0)) + p; }", False),
            ):
                hlsl, binary = root / f"{name}.hlsl", root / f"{name}.dxil"
                hlsl.write_text(source, encoding="ascii")
                invoke([dxc, "-T", "ps_6_0", "-E", "main", "-Fo", str(binary), str(hlsl)])
                if accepted:
                    print(invoke([inspector, "--dxil-metadata", str(binary)]).strip())
                    print(invoke([inspector, "--dxil-cbuffer", str(binary)], marker="single_cbuffer_metadata=true").strip())
                    invoke([inspector, "--dxil-eval-io", str(binary), "1", "2", "3", "4"],
                           expected_error="DXIL stage I/O body: Entry")
                    # Unflagged arithmetic only: compile a second real shader
                    # with strict precision and evaluate explicit CBV lanes.
                    strict = root / "strict-cbuffer.dxil"
                    invoke([dxc, "-Gis", "-T", "ps_6_0", "-E", "main", "-Fo", str(strict), str(hlsl)])
                    cmd = [inspector, "--dxil-eval-cbv", str(strict)]
                    print(invoke(cmd + ["2", "3", "4", "1", "0.5", "2", "3", "1"], marker="result=1,6,12,1").strip())
                    invoke(cmd + ["2", "3", "4", "1", "nan", "2", "3", "1"], expected_error="DXIL stage I/O evaluation: Unsupported")
                    invoke(cmd + ["2", "3", "4", "1"], expected_error="eight float32 input and CBV components required")
                else:
                    invoke([inspector, "--dxil-cbuffer", str(binary)], expected_error=("DXIL constant-buffer metadata: Structure", "DXIL constant-buffer metadata: Reference", "DXIL constant-buffer metadata: Missing"))
            invoke([inspector, "--dxil-cbuffer", binaries["pixel"]], expected_error=("DXIL constant-buffer metadata: Structure", "DXIL constant-buffer metadata: Reference", "DXIL constant-buffer metadata: Missing"))
        if args.metadata:
            # Qualify a single texture SRV independently of CBV execution.
            # Keep the real load instruction inventory for the next stage.
            texture_errors = tuple(
                f"DXIL texture {part}: {kind}"
                for part, kinds in (
                    ("metadata", ("Structure", "Reference", "Missing")),
                    ("binding", ("Entry", "Unsupported", "Type")),
                )
                for kind in kinds
            )
            for name, source, accepted in (
                ("texture-t0", "Texture2D<float4> T : register(t0); float4 main(float4 p : SV_Position) : SV_Target { return T.Load(int3(1,2,0)) + p; }", True),
                ("texture-t1", "Texture2D<float4> T : register(t1); float4 main(float4 p : SV_Position) : SV_Target { return T.Load(int3(1,2,0)) + p; }", False),
                ("texture-space1", "Texture2D<float4> T : register(t0, space1); float4 main(float4 p : SV_Position) : SV_Target { return T.Load(int3(1,2,0)) + p; }", False),
                ("texture-3d", "Texture3D<float4> T : register(t0); float4 main(float4 p : SV_Position) : SV_Target { return T.Load(int4(1,2,0,0)) + p; }", False),
                ("texture-uint", "Texture2D<uint4> T : register(t0); float4 main(float4 p : SV_Position) : SV_Target { return float4(T.Load(int3(1,2,0))) + p; }", False),
                ("texture-pair", "Texture2D<float4> T : register(t0); Texture2D<float4> U : register(t1); float4 main(float4 p : SV_Position) : SV_Target { return T.Load(int3(1,2,0)) + U.Load(int3(0,0,0)) + p; }", False),
                ("texture-sampler", "Texture2D<float4> T : register(t0); SamplerState S : register(s0); float4 main(float4 p : SV_Position) : SV_Target { return T.SampleLevel(S,p.xy,0) + p; }", False),
            ):
                hlsl, binary = root / f"{name}.hlsl", root / f"{name}.dxil"
                hlsl.write_text(source, encoding="ascii")
                invoke([dxc, "-Gis", "-T", "ps_6_0", "-E", "main", "-Fo", str(binary), str(hlsl)])
                cmd = [inspector, "--dxil-texture", str(binary)]
                if accepted:
                    print(invoke([inspector, "--dxil-metadata", str(binary)]).strip())
                    print(invoke(cmd, marker="single_texture2d_f32_binding=true").strip())
                    texels = ["0"] * 20 + ["0.5","1","2","4"]
                    texcmd = [inspector, "--dxil-eval-texture", str(binary), "1","2","3","4"]
                    invoke(texcmd + texels, marker="result=1.5,3,5,8")
                    invoke(texcmd + texels[:-1], expected_error="28 float32 input and texture components required")
                    invoke(texcmd + texels[:-1] + ["NaN"], expected_error="DXIL texture evaluation: Unsupported")
                    for mode, values in (("--dxil-eval-io", ["1","2","3","4"]), ("--dxil-eval-cbv", ["1","2","3","4","1","1","1","1"])):
                        invoke([inspector, mode, str(binary)] + values,
                               expected_error=("DXIL stage I/O body: Entry", "DXIL stage I/O body: Unsupported"))
                else:
                    # Inventory genuine SampleLevel declarations for the next compiler slice.
                    # Sampling is still rejected by the current single-SRV gate.
                    if name == "texture-sampler":
                        print("SampleLevel metadata inventory (not executable):")
                        print(invoke([inspector, "--dxil-metadata", str(binary)]).strip())
                        pixels = ["0"] * 12 + ["1"] * 4 + ["0"] * 8
                        # At the center of a 2x3 image, point selects the right middle texel; linear averages both.
                        for mode, expected in (("--dxil-eval-point", "result=1.5,1.5,1,2"), ("--dxil-eval-linear", "result=1,1,0.5,1.5")):
                            invoke([inspector, mode, str(binary), "0.5","0.5","0","1"] + pixels, marker=expected)
                    invoke(cmd, expected_error=texture_errors)
            invoke([inspector, "--dxil-texture", binaries["pixel"]], expected_error=texture_errors)
        # Actual serialized root tables, not hand-encoded substitutes.
        for version, profile, flags in (
            (1, "rootsig_1_0", ""),
            (2, "rootsig_1_1", ", flags=DESCRIPTORS_VOLATILE|DATA_VOLATILE"),
        ):
            for label, register, visibility, accepted in (
                ("single", "t0", "SHADER_VISIBILITY_PIXEL", True),
                ("all", "t0", "SHADER_VISIBILITY_ALL", True),
                ("wrong-register", "t1", "SHADER_VISIBILITY_PIXEL", False),
                ("vertex-only", "t0", "SHADER_VISIBILITY_VERTEX", False),
            ):
                hlsl = root / f"root-srv-{version}-{label}.hlsl"
                binary = hlsl.with_suffix(".bin")
                signature = f"RootFlags(ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT), DescriptorTable(SRV({register}{flags}), visibility={visibility})"
                hlsl.write_text(f'#define ROOT_SIGNATURE "{signature}"\n', encoding="ascii")
                invoke([dxc, "-T", profile, "-E", "ROOT_SIGNATURE", "-Fo", str(binary), str(hlsl)])
                cmd = [inspector, "--srv-root-table", str(binary)]
                if accepted:
                    marker = f"single_srv_root_table=true version={version} pixel_only={str(label == 'single').lower()}"
                    print(invoke(cmd, marker=marker).strip())
                    broken = root / "truncated-root.bin"
                    broken.write_bytes(binary.read_bytes()[:-1])
                    invoke([inspector, "--srv-root-table", str(broken)], expected_error="restricted SRV root table: unsupported layout")
                else:
                    invoke(cmd, expected_error="restricted SRV root table: unsupported layout")
        invoke([inspector, "--srv-root-table", binaries["pixel"]], expected_error="restricted SRV root table: unsupported layout")
        # Dynamic sampler table layout: separate heaps and no static sampler.
        for version, profile, flags, sampler_flags in (
            (1, "rootsig_1_0", "", ""),
            (2, "rootsig_1_1", ", flags=DESCRIPTORS_VOLATILE|DATA_VOLATILE", ", flags=DESCRIPTORS_VOLATILE"),
        ):
            for label, register, accepted in (("valid", "s0", True), ("wrong-register", "s1", False)):
                hlsl = root / f"dynamic-sampler-{version}-{label}.hlsl"
                binary = hlsl.with_suffix(".bin")
                signature = (
                    f"RootFlags(ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT), DescriptorTable(SRV(t0{flags}), visibility=SHADER_VISIBILITY_PIXEL), "
                    f"DescriptorTable(Sampler({register}{sampler_flags}), visibility=SHADER_VISIBILITY_PIXEL)"
                )
                hlsl.write_text(f'#define ROOT_SIGNATURE "{signature}"\n', encoding="ascii")
                invoke([dxc, "-T", profile, "-E", "ROOT_SIGNATURE", "-Fo", str(binary), str(hlsl)])
                cmd = [inspector, "--srv-dynamic-sampler", str(binary)]
                if accepted:
                    print(invoke(cmd, marker=f"srv_dynamic_sampler_tables=true version={version}").strip())
                    invoke([inspector, "--srv-root-table", str(binary)], expected_error="restricted SRV root table: unsupported layout")
                    broken = root / "truncated-dynamic-sampler.bin"
                    broken.write_bytes(binary.read_bytes()[:-1])
                    invoke([inspector, "--srv-dynamic-sampler", str(broken)], expected_error="restricted dynamic sampler: unsupported layout")
                else:
                    invoke(cmd, expected_error="restricted dynamic sampler: unsupported layout")
        # Genuine DXC immutable sampler signatures: exact mip-zero clamp policy.
        for version, profile, flags in (
            (1, "rootsig_1_0", ""),
            (2, "rootsig_1_1", ", flags=DESCRIPTORS_VOLATILE|DATA_VOLATILE"),
        ):
            for name, register, filter_mode, address, expected in (
                ("point", "s0", "FILTER_MIN_MAG_MIP_POINT", "TEXTURE_ADDRESS_CLAMP", "Point"),
                ("linear", "s0", "FILTER_MIN_MAG_MIP_LINEAR", "TEXTURE_ADDRESS_CLAMP", "Linear"),
                ("wrap", "s0", "FILTER_MIN_MAG_MIP_POINT", "TEXTURE_ADDRESS_WRAP", None),
                ("wrong-register", "s1", "FILTER_MIN_MAG_MIP_POINT", "TEXTURE_ADDRESS_CLAMP", None),
            ):
                hlsl = root / f"static-sampler-{version}-{name}.hlsl"
                binary = hlsl.with_suffix(".bin")
                signature = (
                    f"RootFlags(ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT), DescriptorTable(SRV(t0{flags}), visibility=SHADER_VISIBILITY_PIXEL), "
                    f"StaticSampler({register}, filter={filter_mode}, addressU={address}, addressV=TEXTURE_ADDRESS_CLAMP, "
                    "addressW=TEXTURE_ADDRESS_CLAMP, mipLODBias=0, maxAnisotropy=1, comparisonFunc=COMPARISON_ALWAYS, "
                    "borderColor=STATIC_BORDER_COLOR_TRANSPARENT_BLACK, minLOD=0, maxLOD=0, visibility=SHADER_VISIBILITY_PIXEL)"
                )
                hlsl.write_text(f'#define ROOT_SIGNATURE "{signature}"\n', encoding="ascii")
                invoke([dxc, "-T", profile, "-E", "ROOT_SIGNATURE", "-Fo", str(binary), str(hlsl)])
                cmd = [inspector, "--srv-static-sampler", str(binary)]
                if expected:
                    print(invoke(cmd, marker=f"single_srv_static_sampler=true version={version} filter={expected}").strip())
                    invoke([inspector, "--srv-root-table", str(binary)], expected_error="restricted SRV root table: unsupported layout")
                    broken = root / "truncated-static-sampler.bin"
                    broken.write_bytes(binary.read_bytes()[:-1])
                    invoke([inspector, "--srv-static-sampler", str(broken)], expected_error="restricted static sampler: unsupported layout")
                else:
                    invoke(cmd, expected_error="restricted static sampler: unsupported layout")
        # Resource-free DXIL lowering: genuine DXC shaders, not handcrafted IR.
        for name, profile, source, marker in (
            ("tgsi-vs", "vs_6_0", "float4 main(float4 p : POSITION) : SV_Position { return p; }", "DCL OUT[0], POSITION"),
            ("tgsi-ps", "ps_6_0", "float4 main(float4 p : SV_Position) : SV_Target { precise float a = p.x * 0.0625f; return float4(a,p.y,p.z,p.w); }", "1: MUL TEMP[1].x, IN[0].xxxx, TEMP[0].xxxx"),
        ):
            hlsl = root / f"{name}.hlsl"
            binary = hlsl.with_suffix(".dxil")
            hlsl.write_text(source, encoding="ascii")
            invoke([dxc, "-Gis", "-T", profile, "-E", "main", "-Fo", str(binary), str(hlsl)])
            output = invoke([inspector, "--dxil-tgsi", str(binary)], marker=marker)
            assert output.rstrip().endswith("END")
        # Genuine DXC dynamic LOD uses the explicit offline mip-chain path.
        mip_hlsl = root / "mipped-pixel.hlsl"
        mip_binary = mip_hlsl.with_suffix(".dxil")
        mip_hlsl.write_text("Texture2D<float4> T : register(t0); SamplerState S : register(s0); float4 main(float4 p : SV_Position) : SV_Target { return T.SampleLevel(S,p.xy,p.z) + p; }\n", encoding="ascii")
        invoke([dxc, "-Gis", "-T", "ps_6_0", "-E", "main", "-Fo", str(mip_binary), str(mip_hlsl)])
        mip_bytes = ["0"] * 24 + ["255"] * 4
        invoke([inspector, "--dxil-eval-mip-point", str(mip_binary), "0.5", "0.5", "0.5", "1"] + mip_bytes, marker="result=1.5,1.5,1.5,2")
        invoke([inspector, "--dxil-eval-mip-linear", str(mip_binary), "0.5", "0.5", "0.5", "1"] + mip_bytes, marker="result=1,1,1,1.5")
        invoke([inspector, "--dxil-eval-point", str(mip_binary)] + ["0"] * 28, expected_error="DXIL texture body: Unsupported")
        # Independently qualify expanded static sampler parsing without
        # weakening the previous clamp-only executable path.
        for version, profile, flags in (
            (1, "rootsig_1_0", ""),
            (2, "rootsig_1_1", ", flags=DESCRIPTORS_VOLATILE|DATA_VOLATILE"),
        ):
            for mode, address, border, border_id, valid in (
                ("WRAP", 1, "TRANSPARENT_BLACK", 0, True),
                ("MIRROR", 2, "OPAQUE_BLACK", 1, True),
                ("CLAMP", 3, "TRANSPARENT_BLACK", 0, True),
                ("BORDER", 4, "OPAQUE_WHITE", 2, True),
                ("MIRROR_ONCE", 5, "TRANSPARENT_BLACK", 0, False),
            ):
                hlsl = root / f"addressed-static-{version}-{mode}.hlsl"
                binary = hlsl.with_suffix(".bin")
                signature = (
                    f"RootFlags(ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT), DescriptorTable(SRV(t0{flags}), visibility=SHADER_VISIBILITY_PIXEL), "
                    f"StaticSampler(s0, filter=FILTER_MIN_MAG_MIP_LINEAR, addressU=TEXTURE_ADDRESS_{mode}, "
                    "addressV=TEXTURE_ADDRESS_BORDER, addressW=TEXTURE_ADDRESS_CLAMP, mipLODBias=0, maxAnisotropy=1, "
                    f"comparisonFunc=COMPARISON_ALWAYS, borderColor=STATIC_BORDER_COLOR_{border}, minLOD=0, maxLOD=0, visibility=SHADER_VISIBILITY_PIXEL)"
                )
                hlsl.write_text(f'#define ROOT_SIGNATURE "{signature}"\n', encoding="ascii")
                invoke([dxc, "-T", profile, "-E", "ROOT_SIGNATURE", "-Fo", str(binary), str(hlsl)])
                cmd = [inspector, "--srv-addressed-sampler", str(binary)]
                if valid:
                    invoke(cmd, marker=f"srv_addressed_sampler=true version={version} filter=Linear address=[{address}, 4, 3] border={border_id}")
                else:
                    invoke(cmd, expected_error="restricted addressed sampler: unsupported layout")
                invoke([inspector, "--srv-static-sampler", str(binary)], expected_error="restricted static sampler: unsupported layout")
        v, p, bad = (binaries[name] for name in ("vertex", "pixel", "incompatible"))
        invoke([inspector, "--link-signatures", v, p], marker="simple_float4_link=true")
        invoke([inspector, "--link-signatures", p, v], expected_error="restricted signature linkage: Stage")
        invoke([inspector, "--link-signatures", v, bad], expected_error="restricted signature linkage: Unsupported")
    print("DXC structural signature/linkage qualification passed; native GPU execution not tested.")

if __name__ == "__main__":
    raise SystemExit(main())
