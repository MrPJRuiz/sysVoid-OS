"""Qualify original PE32+ inspection/staging; never executes Windows code."""
from pathlib import Path
import hashlib
import subprocess
import sys
import tempfile
ROOT = Path(__file__).resolve().parents[1]

def run(*args, ok=0):
    r = subprocess.run(args, cwd=ROOT, capture_output=True, text=True)
    if r.returncode != ok:
        raise RuntimeError(f'{args}: {r.returncode}\n{r.stdout}\n{r.stderr}')
    return r.stdout + r.stderr

def main():
    run(sys.executable, 'scripts/build_pe_fixture.py')
    fixtures = sorted(f for f in (ROOT / 'assets/pe').iterdir() if f.suffix in ('.exe','.dll'))
    paired = ROOT / 'target/pe-fixture/paired'
    fixtures += [paired / 'imports.exe', paired / 'SysVoidFixture.dll', paired / 'fault/SysVoidFixture.dll']
    win32 = ROOT / 'target/pe-fixture/win32'
    fixtures += [win32 / 'process.exe', win32 / 'Kernel32.dll', win32 / 'memory.exe', win32 / 'env.exe', win32 / 'multi.exe', win32 / 'ntdll.dll', win32 / 'files.exe', win32 / 'write.exe', win32 / 'registry.exe', win32 / 'registry-restore.exe', win32 / 'Advapi32.dll', win32 / 'spawn-parent.exe', win32 / 'spawn-child.exe', win32 / 'dynamic.exe', win32 / 'user32.exe', win32 / 'User32.dll', win32 / 'gdi32.exe', win32 / 'Gdi32.dll', win32 / 'present.exe', win32 / 'interactive.exe', win32 / 'mouse.exe', win32 / 'compositor.exe', win32 / 'desktop-demo.exe', win32 / 'dxgi.exe', win32 / 'dxgi.dll', win32 / 'd3d12.exe', win32 / 'd3d12.dll', win32 / 'svrender.exe', win32 / 'SysVoidRender.dll', win32 / 'svdepth.exe', win32 / 'svtexture.exe', win32 / 'svperspective.exe', win32 / 'svclip.exe', win32 / 'd3dobjects.exe', win32 / 'd3dqueue.exe', win32 / 'd3dresource.exe', win32 / 'd3dcopy.exe', win32 / 'd3dview.exe', win32 / 'd3droot.exe', win32 / 'd3ddraw.exe', win32 / 'd3dframes.exe', win32 / 'd3dindexed.exe', win32 / 'd3drtv.exe', win32 / 'd3dviewport.exe', win32 / 'd3ddepth.exe', win32 / 'd3dstencil.exe', win32 / 'd3dblend.exe', win32 / 'd3dtexturecopy.exe', win32 / 'd3dfootprint.exe', win32 / 'd3dlayout.exe', win32 / 'd3dmap.exe', win32 / 'd3dshader.exe']
    snapshots = {f: f.read_bytes() for f in fixtures}
    fixture = ROOT / 'assets/pe/return42.exe'
    original = fixture.read_bytes()
    run(sys.executable, 'scripts/build_pe_fixture.py')
    assert all(f.read_bytes() == data for f, data in snapshots.items()), 'Fixture build changed across repeated builds'
    target = ROOT / 'target/pe-host'
    cargo = ['cargo', '--manifest-path', 'tools/pe-check/Cargo.toml', '--target', 'x86_64-unknown-linux-gnu', '--target-dir', str(target), '--locked', '--offline']
    # Cargo's subcommand precedes the common options.
    run(cargo[0], 'test', *cargo[1:])
    run(cargo[0], 'build', '--release', *cargo[1:])
    binary = target / 'x86_64-unknown-linux-gnu/release/sysvoid-pe-check'
    result = run(str(binary), str(fixture))
    assert 'PE32+ x64 Console' in result and 'Windows execution is unavailable' in result
    assert 'mapping' in run(str(binary), '--plan', str(ROOT / 'assets/pe/return42-user.exe')).lower()
    run(str(binary), '--plan', str(fixture), ok=1)
    relocated = ROOT / 'assets/pe/relocated.exe'
    result = run(str(binary), '--relocate', '0x7f8000010000', str(relocated))
    assert 'load_base=0x7f8000010000' in result and 'mapping=0x7f8000011000' in result
    run(str(binary), '--plan', str(relocated), ok=1)
    run(str(binary), '--relocate', '0x7f8000010001', str(relocated), ok=1)
    run(str(binary), '--relocate', '0x7f8000010000', str(fixture), ok=1)
    imports = ROOT / 'assets/pe/imports.exe'
    result = run(str(binary), str(imports))
    assert 'SysVoidFixture.dll' in result and 'name="AddOne"' in result and 'Ordinal(7)' in result and 'DLL binding is unavailable' in result
    run(str(binary), '--plan', str(imports), ok=1)
    run(str(binary), '--relocate', '0x7f8000010000', str(imports), ok=1)
    dll = ROOT / 'assets/pe/exports.dll'
    result = run(str(binary), '--dll', str(dll))
    assert 'name="AddOne" ordinal=1' in result and 'target=Data(12288)' in result and 'Forwarder' in result
    assert 'no binding or initialization' in result
    run(str(binary), str(dll), ok=1)
    run(str(binary), '--plan', str(dll), ok=1)
    run(str(binary), '--relocate', '0x7f8000010000', str(dll), ok=1)
    run(str(binary), '--dll', str(fixture), ok=1)
    pe = int.from_bytes(original[0x3c:0x40], 'little')
    opt = pe + 24
    with tempfile.TemporaryDirectory(prefix='sysvoid-pe-') as directory:
        path = Path(directory) / 'candidate.exe'
        cases = [original[:128], b'not a PE image']
        for offset, value in [(pe+4, 0xaa64), (opt, 0x10b), (opt+68, 10), (pe+22, 0x2022)]:
            b = bytearray(original); b[offset:offset+2] = value.to_bytes(2, 'little'); cases.append(b)
        for data in cases:
            path.write_bytes(data); before = path.read_bytes()
            run(str(binary), str(path), ok=1)
            assert path.read_bytes() == before
    efi = ROOT / 'target/pe-self-test/x86_64-unknown-uefi/release/sysvoid.efi'
    if efi.exists():
        assert 'Subsystem' in run(str(binary), str(efi), ok=1)
    assert fixture.read_bytes() == original
    print('PASS: reproducible linker-produced PE fixture, shared parser tests, staging and unsupported-format refusal')
    print('Fixture SHA256:', hashlib.sha256(original).hexdigest())

if __name__ == '__main__': main()
