"""Build the original import-free x64 PE console fixture using pinned Rust/LLVM."""
from pathlib import Path
import subprocess
import os
ROOT = Path(__file__).resolve().parents[1]
def main():
    output = ROOT / 'target/pe-fixture'
    output.mkdir(parents=True, exist_ok=True)
    obj = output / 'return42.obj'
    subprocess.run(['rustc', '--edition=2024', '--crate-type=lib', '--emit=obj', '--target=x86_64-unknown-uefi', '-Cpanic=abort', '-Copt-level=2', '-Cdebuginfo=0', str(ROOT/'apps/pe-fixture/main.rs'), '-o',str(obj)],check=True,cwd=ROOT)
    sysroot=Path(subprocess.check_output(['rustc','--print','sysroot'],text=True).strip())
    linker=sysroot/'lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld'
    exe=ROOT/'assets/pe/return42.exe'
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_pe_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0',f'/out:{exe}',str(obj)],check=True,cwd=ROOT)
    print(exe,exe.stat().st_size)
    user_obj=output/'return42-user.obj'
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/user.rs'),'-o',str(user_obj)],check=True,cwd=ROOT)
    user_exe=ROOT/'assets/pe/return42-user.exe'
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_pe_user_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{user_exe}',str(user_obj)],check=True,cwd=ROOT)
    print(user_exe,user_exe.stat().st_size)
    reloc_obj=output/'relocated.obj'
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/reloc.rs'),'-o',str(reloc_obj)],check=True,cwd=ROOT)
    reloc_exe=ROOT/'assets/pe/relocated.exe'
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_pe_reloc_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed:no','/dynamicbase','/nxcompat','/timestamp:0','/base:0x140000000',f'/out:{reloc_exe}',str(reloc_obj)],check=True,cwd=ROOT)
    print(reloc_exe,reloc_exe.stat().st_size)
    for name in ('imports','exports'):
        subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/f'apps/pe-fixture/{name}.rs'),'-o',str(output/f'{name}.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/dll','/noentry','/nodefaultlib','/machine:x64','/timestamp:0',f'/def:{ROOT/"apps/pe-fixture/imports.def"}',f'/implib:{output/"SysVoidFixture.lib"}',f'/out:{output/"SysVoidFixture.dll"}',str(output/'exports.obj')],check=True,cwd=ROOT)
    (ROOT/'assets/pe/exports.dll').write_bytes((output/'SysVoidFixture.dll').read_bytes())
    import_exe=ROOT/'assets/pe/imports.exe'
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_pe_import_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0',f'/out:{import_exe}',str(output/'imports.obj'),str(output/'SysVoidFixture.lib')],check=True,cwd=ROOT)
    print(import_exe,import_exe.stat().st_size)
    # Separate fixed-address pair for the hosted process-layout experiment.
    # Keep the ordinary inspection fixtures and their existing contracts unchanged.
    paired = output / 'paired'
    paired.mkdir(exist_ok=True)
    subprocess.run([str(linker),'-flavor','link','/dll','/noentry','/nodefaultlib','/machine:x64','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000020000',f'/def:{ROOT/"apps/pe-fixture/imports.def"}',f'/implib:{paired/"SysVoidFixture.lib"}',f'/out:{paired/"SysVoidFixture.dll"}',str(output/'exports.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_pe_import_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{paired/"imports.exe"}',str(output/'imports.obj'),str(paired/"SysVoidFixture.lib")],check=True,cwd=ROOT)
    # An independently built faulting DLL with the same export contract.
    fault = paired / 'fault'
    fault.mkdir(exist_ok=True)
    fault_source = fault / 'exports.rs'
    source = (ROOT/'apps/pe-fixture/exports.rs').read_text()
    assert source.count('    lea eax, [rcx + 1]') == 1
    fault_source.write_text(source.replace('    lea eax, [rcx + 1]', '    ud2'))
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(fault_source),'-o',str(fault/'exports.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/dll','/noentry','/nodefaultlib','/machine:x64','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000020000',f'/def:{ROOT/"apps/pe-fixture/imports.def"}',f'/implib:{fault/"SysVoidFixture.lib"}',f'/out:{fault/"SysVoidFixture.dll"}',str(fault/'exports.obj')],check=True,cwd=ROOT)
    # Independently authored Windows-compatible process API subset.
    win32 = output / 'win32'
    win32.mkdir(exist_ok=True)
    for source, obj in [(ROOT/'runtime/win32/kernel32.rs', win32/'kernel32.obj'), (ROOT/'apps/pe-fixture/win32_process.rs', win32/'process.obj')]:
        subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(source),'-o',str(obj)],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/dll','/noentry','/nodefaultlib','/machine:x64','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000020000',f'/def:{ROOT/"runtime/win32/kernel32.def"}',f'/implib:{win32/"Kernel32.lib"}',f'/out:{win32/"Kernel32.dll"}',str(win32/'kernel32.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_win32_process_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"process.exe"}',str(win32/'process.obj'),str(win32/'Kernel32.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_memory.rs'),'-o',str(win32/'memory.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_win32_memory_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"memory.exe"}',str(win32/'memory.obj'),str(win32/'Kernel32.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_env.rs'),'-o',str(win32/'env.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_win32_env_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"env.exe"}',str(win32/'env.obj'),str(win32/'Kernel32.lib')],check=True,cwd=ROOT)
    for source, obj in [(ROOT/'runtime/win32/ntdll.rs',win32/'ntdll.obj'),(ROOT/'apps/pe-fixture/win32_multi.rs',win32/'multi.obj')]:
        subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(source),'-o',str(obj)],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/dll','/noentry','/nodefaultlib','/machine:x64','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000030000',f'/def:{ROOT/"runtime/win32/ntdll.def"}',f'/implib:{win32/"ntdll.lib"}',f'/out:{win32/"ntdll.dll"}',str(win32/'ntdll.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_win32_multi_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"multi.exe"}',str(win32/'multi.obj'),str(win32/'Kernel32.lib'),str(win32/'ntdll.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_files.rs'),'-o',str(win32/'files.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_win32_files_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"files.exe"}',str(win32/'files.obj'),str(win32/'Kernel32.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_write.rs'),'-o',str(win32/'write.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_win32_write_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"write.exe"}',str(win32/'write.obj'),str(win32/'Kernel32.lib')],check=True,cwd=ROOT)
    for source, obj in [(ROOT/'runtime/win32/advapi32.rs',win32/'advapi32.obj'),(ROOT/'apps/pe-fixture/win32_registry.rs',win32/'registry.obj')]:
        subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(source),'-o',str(obj)],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/dll','/noentry','/nodefaultlib','/machine:x64','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000040000',f'/def:{ROOT/"runtime/win32/advapi32.def"}',f'/implib:{win32/"Advapi32.lib"}',f'/out:{win32/"Advapi32.dll"}',str(win32/'advapi32.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_win32_registry_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"registry.exe"}',str(win32/'registry.obj'),str(win32/'Kernel32.lib'),str(win32/'Advapi32.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_registry_restore.rs'),'-o',str(win32/'registry-restore.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_win32_registry_restore_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"registry-restore.exe"}',str(win32/'registry-restore.obj'),str(win32/'Kernel32.lib'),str(win32/'Advapi32.lib')],check=True,cwd=ROOT)
    for name, entry in [('parent','sysvoid_spawn_parent_entry'),('child','sysvoid_spawn_child_entry')]:
        obj=win32/f'spawn-{name}.obj'
        subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/f'apps/pe-fixture/spawn_{name}.rs'),'-o',str(obj)],check=True,cwd=ROOT)
        subprocess.run([str(linker),'-flavor','link',f'/entry:{entry}','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/f"spawn-{name}.exe"}',str(obj),str(win32/'Kernel32.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_dynamic.rs'),'-o',str(win32/'dynamic.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_dynamic_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"dynamic.exe"}',str(win32/'dynamic.obj'),str(win32/'Kernel32.lib')],check=True,cwd=ROOT)
    for source,obj in [(ROOT/'runtime/win32/user32.rs',win32/'user32.obj'),(ROOT/'apps/pe-fixture/win32_user32.rs',win32/'user32-probe.obj')]:
        subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(source),'-o',str(obj)],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/dll','/noentry','/nodefaultlib','/machine:x64','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000050000',f'/def:{ROOT/"runtime/win32/user32.def"}',f'/implib:{win32/"User32.lib"}',f'/out:{win32/"User32.dll"}',str(win32/'user32.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_user32_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"user32.exe"}',str(win32/'user32-probe.obj'),str(win32/'Kernel32.lib'),str(win32/'User32.lib')],check=True,cwd=ROOT)
    for source,obj in [(ROOT/'runtime/win32/gdi32.rs',win32/'gdi32.obj'),(ROOT/'apps/pe-fixture/win32_gdi32.rs',win32/'gdi32-probe.obj')]:
        subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(source),'-o',str(obj)],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/dll','/noentry','/nodefaultlib','/machine:x64','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000060000',f'/def:{ROOT/"runtime/win32/gdi32.def"}',f'/implib:{win32/"Gdi32.lib"}',f'/out:{win32/"Gdi32.dll"}',str(win32/'gdi32.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_gdi32_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"gdi32.exe"}',str(win32/'gdi32-probe.obj'),str(win32/'Kernel32.lib'),str(win32/'Gdi32.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_present.rs'),'-o',str(win32/'present.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_present_entry','/subsystem:windows','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"present.exe"}',str(win32/'present.obj'),str(win32/'Kernel32.lib'),str(win32/'User32.lib'),str(win32/'Gdi32.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_interactive.rs'),'-o',str(win32/'interactive.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_present_entry','/subsystem:windows','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"interactive.exe"}',str(win32/'interactive.obj'),str(win32/'Kernel32.lib'),str(win32/'User32.lib'),str(win32/'Gdi32.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_mouse.rs'),'-o',str(win32/'mouse.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_present_entry','/subsystem:windows','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"mouse.exe"}',str(win32/'mouse.obj'),str(win32/'Kernel32.lib'),str(win32/'User32.lib'),str(win32/'Gdi32.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_compositor.rs'),'-o',str(win32/'compositor.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_compositor_entry','/subsystem:windows','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"compositor.exe"}',str(win32/'compositor.obj'),str(win32/'Kernel32.lib'),str(win32/'User32.lib'),str(win32/'Gdi32.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_desktop.rs'),'-o',str(win32/'desktop-demo.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_desktop_entry','/subsystem:windows','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"desktop-demo.exe"}',str(win32/'desktop-demo.obj'),str(win32/'Kernel32.lib'),str(win32/'User32.lib'),str(win32/'Gdi32.lib')],check=True,cwd=ROOT)
    for name,base in [('dxgi','0x7f8000070000'),('d3d12','0x7f8000090000')]:
        for source,obj in [(ROOT/f'runtime/win32/{name}.rs',win32/f'{name}.obj'),(ROOT/f'apps/pe-fixture/win32_{name}.rs',win32/f'{name}-probe.obj')]:
            subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(source),'-o',str(obj)],check=True,cwd=ROOT)
        subprocess.run([str(linker),'-flavor','link','/dll','/noentry','/nodefaultlib','/machine:x64','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0',f'/base:{base}',f'/def:{ROOT/f"runtime/win32/{name}.def"}',f'/implib:{win32/f"{name}.lib"}',f'/out:{win32/f"{name}.dll"}',str(win32/f'{name}.obj')],check=True,cwd=ROOT)
        subprocess.run([str(linker),'-flavor','link',f'/entry:sysvoid_{name}_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/f"{name}.exe"}',str(win32/f'{name}-probe.obj'),str(win32/'Kernel32.lib'),str(win32/f'{name}.lib')],check=True,cwd=ROOT)
    for source,obj in [(ROOT/'runtime/win32/svrender.rs',win32/'svrender.obj'),(ROOT/'apps/pe-fixture/win32_svrender.rs',win32/'svrender-probe.obj')]:
        subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(source),'-o',str(obj)],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/dll','/noentry','/nodefaultlib','/machine:x64','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f80000a0000',f'/def:{ROOT/"runtime/win32/svrender.def"}',f'/implib:{win32/"SysVoidRender.lib"}',f'/out:{win32/"SysVoidRender.dll"}',str(win32/'svrender.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_svrender_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"svrender.exe"}',str(win32/'svrender-probe.obj'),str(win32/'Kernel32.lib'),str(win32/'SysVoidRender.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_svdepth.rs'),'-o',str(win32/'svdepth.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_svdepth_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"svdepth.exe"}',str(win32/'svdepth.obj'),str(win32/'Kernel32.lib'),str(win32/'SysVoidRender.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_svtexture.rs'),'-o',str(win32/'svtexture.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_svtexture_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"svtexture.exe"}',str(win32/'svtexture.obj'),str(win32/'Kernel32.lib'),str(win32/'SysVoidRender.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_svperspective.rs'),'-o',str(win32/'svperspective.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_svperspective_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"svperspective.exe"}',str(win32/'svperspective.obj'),str(win32/'Kernel32.lib'),str(win32/'SysVoidRender.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_svclip.rs'),'-o',str(win32/'svclip.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_svclip_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"svclip.exe"}',str(win32/'svclip.obj'),str(win32/'Kernel32.lib'),str(win32/'SysVoidRender.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_d3dobjects.rs'),'-o',str(win32/'d3dobjects.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_d3dobjects_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"d3dobjects.exe"}',str(win32/'d3dobjects.obj'),str(win32/'Kernel32.lib'),str(win32/'d3d12.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_d3dqueue.rs'),'-o',str(win32/'d3dqueue.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_d3dqueue_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"d3dqueue.exe"}',str(win32/'d3dqueue.obj'),str(win32/'Kernel32.lib'),str(win32/'d3d12.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_d3dresource.rs'),'-o',str(win32/'d3dresource.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_d3dresource_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"d3dresource.exe"}',str(win32/'d3dresource.obj'),str(win32/'Kernel32.lib'),str(win32/'d3d12.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_d3dcopy.rs'),'-o',str(win32/'d3dcopy.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_d3dcopy_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"d3dcopy.exe"}',str(win32/'d3dcopy.obj'),str(win32/'Kernel32.lib'),str(win32/'d3d12.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_d3dview.rs'),'-o',str(win32/'d3dview.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_d3dview_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"d3dview.exe"}',str(win32/'d3dview.obj'),str(win32/'Kernel32.lib'),str(win32/'d3d12.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_d3droot.rs'),'-o',str(win32/'d3droot.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_d3droot_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"d3droot.exe"}',str(win32/'d3droot.obj'),str(win32/'Kernel32.lib'),str(win32/'d3d12.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_d3ddraw.rs'),'-o',str(win32/'d3ddraw.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_d3ddraw_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"d3ddraw.exe"}',str(win32/'d3ddraw.obj'),str(win32/'Kernel32.lib'),str(win32/'d3d12.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_d3dframes.rs'),'-o',str(win32/'d3dframes.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_d3dframes_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"d3dframes.exe"}',str(win32/'d3dframes.obj'),str(win32/'Kernel32.lib'),str(win32/'d3d12.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_d3dindexed.rs'),'-o',str(win32/'d3dindexed.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_d3dindexed_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"d3dindexed.exe"}',str(win32/'d3dindexed.obj'),str(win32/'Kernel32.lib'),str(win32/'d3d12.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_d3drtv.rs'),'-o',str(win32/'d3drtv.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_d3drtv_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"d3drtv.exe"}',str(win32/'d3drtv.obj'),str(win32/'Kernel32.lib'),str(win32/'d3d12.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_d3dviewport.rs'),'-o',str(win32/'d3dviewport.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_d3dviewport_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"d3dviewport.exe"}',str(win32/'d3dviewport.obj'),str(win32/'Kernel32.lib'),str(win32/'d3d12.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_d3ddepth.rs'),'-o',str(win32/'d3ddepth.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_d3ddepth_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"d3ddepth.exe"}',str(win32/'d3ddepth.obj'),str(win32/'Kernel32.lib'),str(win32/'d3d12.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_d3dstencil.rs'),'-o',str(win32/'d3dstencil.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_d3dstencil_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"d3dstencil.exe"}',str(win32/'d3dstencil.obj'),str(win32/'Kernel32.lib'),str(win32/'d3d12.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_d3dblend.rs'),'-o',str(win32/'d3dblend.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_d3dblend_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"d3dblend.exe"}',str(win32/'d3dblend.obj'),str(win32/'Kernel32.lib'),str(win32/'d3d12.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_d3dtexturecopy.rs'),'-o',str(win32/'d3dtexturecopy.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_d3dtexturecopy_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"d3dtexturecopy.exe"}',str(win32/'d3dtexturecopy.obj'),str(win32/'Kernel32.lib'),str(win32/'d3d12.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_d3dfootprint.rs'),'-o',str(win32/'d3dfootprint.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_d3dfootprint_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"d3dfootprint.exe"}',str(win32/'d3dfootprint.obj'),str(win32/'Kernel32.lib'),str(win32/'d3d12.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_d3dlayout.rs'),'-o',str(win32/'d3dlayout.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_d3dlayout_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"d3dlayout.exe"}',str(win32/'d3dlayout.obj'),str(win32/'Kernel32.lib'),str(win32/'d3d12.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_d3dmap.rs'),'-o',str(win32/'d3dmap.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_d3dmap_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"d3dmap.exe"}',str(win32/'d3dmap.obj'),str(win32/'Kernel32.lib'),str(win32/'d3d12.lib')],check=True,cwd=ROOT)
    subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_d3dshader.rs'),'-o',str(win32/'d3dshader.obj')],check=True,cwd=ROOT)
    subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_d3dshader_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/"d3dshader.exe"}',str(win32/'d3dshader.obj'),str(win32/'Kernel32.lib'),str(win32/'d3d12.lib')],check=True,cwd=ROOT)
    # Optional original standard DXIL PE fixture. The compiler output is
    # generated by the pinned DXC gate; ordinary fixture builds do not need DXC.
    shader_keys = ("SYSVOID_DXIL_VERTEX_FIXTURE", "SYSVOID_DXIL_PIXEL_FIXTURE",
                   "SYSVOID_DXIL_ROOT10_FIXTURE", "SYSVOID_DXIL_ROOT11_FIXTURE",
                   "SYSVOID_DXIL_CBV_PIXEL_FIXTURE", "SYSVOID_DXIL_CBV10_FIXTURE",
                   "SYSVOID_DXIL_CBV11_FIXTURE", "SYSVOID_DXIL_SRV_PIXEL_FIXTURE",
                   "SYSVOID_DXIL_SRV10_FIXTURE", "SYSVOID_DXIL_SRV11_FIXTURE",
                   "SYSVOID_DXIL_SAMPLED_PIXEL_FIXTURE", "SYSVOID_DXIL_POINT10_FIXTURE",
                   "SYSVOID_DXIL_LINEAR11_FIXTURE", "SYSVOID_DXIL_DYNAMIC_ROOT_FIXTURE", "SYSVOID_DXIL_MIP_PIXEL_FIXTURE")
    shader_paths = [os.environ.get(key) for key in shader_keys]
    if any(shader_paths):
        if not all(shader_paths):
            raise ValueError("all standard DXIL shader and root signature fixture paths required")
        for shader in shader_paths:
            path = Path(shader)
            if not path.is_absolute() or not path.is_file() or not 1 <= path.stat().st_size <= 8192:
                raise ValueError("absolute bounded DXIL fixture path required")
        # Compile the same original source in six modes. Each executable contains
        # only its own shader/root blobs, preserving the native image limit.
        for name, mode in (("d3ddxil", "0"), ("d3dcbv", "1"), ("d3dsrv", "2"), ("d3dsampled", "3"), ("d3ddynamic", "4"), ("d3dmip", "5")):
            env = dict(os.environ, SYSVOID_DXIL_CBV_MODE=mode)
            if mode == "1":
                env.update(SYSVOID_DXIL_PIXEL_FIXTURE=env["SYSVOID_DXIL_CBV_PIXEL_FIXTURE"],
                           SYSVOID_DXIL_ROOT10_FIXTURE=env["SYSVOID_DXIL_CBV10_FIXTURE"],
                           SYSVOID_DXIL_ROOT11_FIXTURE=env["SYSVOID_DXIL_CBV11_FIXTURE"])
            if mode == "2":
                env.update(SYSVOID_DXIL_PIXEL_FIXTURE=env["SYSVOID_DXIL_SRV_PIXEL_FIXTURE"],
                           SYSVOID_DXIL_ROOT10_FIXTURE=env["SYSVOID_DXIL_SRV10_FIXTURE"],
                           SYSVOID_DXIL_ROOT11_FIXTURE=env["SYSVOID_DXIL_SRV11_FIXTURE"])
            if mode == "3":
                env.update(SYSVOID_DXIL_PIXEL_FIXTURE=env["SYSVOID_DXIL_SAMPLED_PIXEL_FIXTURE"],
                           SYSVOID_DXIL_ROOT10_FIXTURE=env["SYSVOID_DXIL_POINT10_FIXTURE"],
                           SYSVOID_DXIL_ROOT11_FIXTURE=env["SYSVOID_DXIL_LINEAR11_FIXTURE"])
            if mode in ("4", "5"):
                env.update(SYSVOID_DXIL_PIXEL_FIXTURE=env["SYSVOID_DXIL_MIP_PIXEL_FIXTURE" if mode == "5" else "SYSVOID_DXIL_SAMPLED_PIXEL_FIXTURE"],
                           SYSVOID_DXIL_ROOT10_FIXTURE=env["SYSVOID_DXIL_DYNAMIC_ROOT_FIXTURE"],
                           SYSVOID_DXIL_ROOT11_FIXTURE=env["SYSVOID_DXIL_DYNAMIC_ROOT_FIXTURE"])
            obj=win32/f'{name}.obj'
            subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(ROOT/'apps/pe-fixture/win32_d3ddxil.rs'),'-o',str(obj)],check=True,cwd=ROOT,env=env)
            subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_d3ddxil_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{win32/(name+".exe")}',str(obj),str(win32/'Kernel32.lib'),str(win32/'d3d12.lib')],check=True,cwd=ROOT)
    probes = {
        'invalid': '    ud2',
        'divide': '    xor edx, edx\n    mov eax, 1\n    xor ecx, ecx\n    div ecx\n    ud2',
        'nx': '    lea rax, [rip + sysvoid_pe_state]\n    jmp rax',
        'write': '    mov byte ptr [rip + sysvoid_pe_user_entry], 144\n    ret',
        'guard': '    mov eax, dword ptr [rsp - 4096]\n    ret',
    }
    for name, instruction in probes.items():
        source=output/f'probe_{name}.rs'
        source.write_text((ROOT/'apps/pe-fixture/user.rs').read_text().replace('    ret\n2:',instruction+'\n2:',1))
        obj=output/f'probe_{name}.obj'
        subprocess.run(['rustc','--edition=2024','--crate-type=lib','--emit=obj','--target=x86_64-unknown-uefi','-Cpanic=abort','-Copt-level=2','-Cdebuginfo=0',str(source),'-o',str(obj)],check=True,cwd=ROOT)
        exe=ROOT/f'assets/pe/probe-{name}.exe'
        subprocess.run([str(linker),'-flavor','link','/entry:sysvoid_pe_user_entry','/subsystem:console','/machine:x64','/nodefaultlib','/fixed','/dynamicbase:no','/nxcompat','/timestamp:0','/base:0x7f8000010000',f'/out:{exe}',str(obj)],check=True,cwd=ROOT)
        print(exe,exe.stat().st_size)


if __name__=='__main__':main()
