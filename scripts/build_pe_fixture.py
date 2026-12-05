"""Build the original import-free x64 PE console fixture using pinned Rust/LLVM."""
from pathlib import Path
import subprocess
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
if __name__=='__main__':main()
