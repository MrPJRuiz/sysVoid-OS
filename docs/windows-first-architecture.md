# Windows-first architecture direction

Decision recorded December 5, 2026, at the user's request.

## Product priorities

sysVoid remains an independent, open-source, x86-64 operating system with its
own Rust kernel. The primary application compatibility target is Windows x64
PE32+ executables and Windows-style application services, with Direct3D 12 as
the modern gaming graphics target. Linux binary compatibility is deferred.
ELF remains the format of current native diagnostic programs; keeping that
existing loader does not make Linux compatibility the product priority.

The intended user experience is to open an installer or application directly
from Files and launch installed applications from Applications. Supplying the
interfaces inside the OS should remove manual compatibility setup for users.
It does not remove the engineering work of implementing those interfaces.
Nothing in this decision makes the current preview execute Windows programs.

## Compatibility architecture

| Area | Direction | First evidence required |
| --- | --- | --- |
| Executable loading | Checked x64 PE32+ application loading, imports, relocations, TLS and exception handling | Bounded parsing tests, then an isolated minimal console application |
| Application services | Documented Windows-compatible user-mode interfaces over sysVoid process, memory, threading and object services | API behavior tests and process/fault isolation |
| Windows environment | Working drive/path mappings, per-user registry, application directories and installed-app records | Install/uninstall and per-user access tests |
| Service management | Implement necessary compatible service behavior; start essential services only | Correct lifecycle, permissions, dependency and failure handling |
| Graphics | Native Windows-facing Direct3D 12/DXGI API compatibility integrated with qualified GPU services | Real GPU execution, presentation and feature/conformance tests |
| Drivers | sysVoid drivers first; any Windows driver ABI compatibility is a separate major investigation | Explicit device/kernel-interface support and code-integrity policy |
| Linux applications | Deferred secondary goal | No Linux ABI project or Linux compatibility payload is added now |

Publicly documented NT/Win32 concepts are references for application behavior,
not a replacement of our kernel with Microsoft code. Determine which mechanisms
belong in the kernel and which services/libraries run in user space through
specific designs and tests. Do not give every application kernel privilege.

A native Windows-facing graphics API is the product target. Wine, ReactOS,
DXVK and vkd3d-proton remain useful interoperability references or evaluated
open-source port candidates, not an assumed mandatory Wine-on-Linux shipping
architecture. Native API integration does not imply a direct hardware path for
every operation; backend implementation and performance need measurement.
Do not label Vulkan translation as native Microsoft DirectX execution.
Reimplementing Direct3D 12 and its necessary driver behavior is substantial
work; the existing firmware framebuffer is not an accelerated graphics stack.

## Minimal default system

- Keep local accounts, private homes, offline setup and the existing desktop.
- Include only services needed for boot, devices, accounts, applications,
  graphics/audio/input, storage, updates and recovery as those features exist.
- Keep optional application services on demand with documented dependencies.
- Add no mandatory cloud account, telemetry, advertising or bundled promotions.
- Separate base OS services from services installed by applications. Define
  installation permissions and uninstall behavior before enabling service
  installation. A lightweight OS cannot omit a service that an application
  genuinely needs and still claim that application is compatible.
- Measure boot time, idle memory/CPU, storage footprint and game performance on
  qualified hardware. No unmeasured performance advantage over Windows is claimed.

## Anti-cheat is a separate qualification gate

Compatibility with a Windows executable or a Windows-like kernel API does not
establish trust with a game publisher. Anti-cheat can depend on kernel drivers,
code integrity, trusted boot measurements, TPM behavior, OS support policies
and vendor-side acceptance. These are separate from an EXE loader or Direct3D.

Activision's [published requirements](https://support.activision.com/articles/trusted-platform-module-and-secure-boot/)
list specific Windows versions, TPM 2.0 and Secure Boot for applicable Call of
Duty titles. This is an example, not a claim that every game uses those checks.
Microsoft's [driver signing documentation](https://learn.microsoft.com/en-us/windows-hardware/drivers/install/kernel-mode-code-signing-requirements--windows-vista-and-later-)
also describes a Windows-specific kernel driver trust policy. A driver signed
for Windows is not thereby qualified for sysVoid.

Plan for genuine Secure Boot, measured-boot/TPM integration, integrity and
vendor-supported compatibility testing. Record each game's version, supported
OS policy, driver dependencies, technical results and vendor approval status.
A successful offline render test is not an anti-cheat compatibility result.
No attestation spoofing, forged signatures or anti-cheat bypass is part of this
project. Vendor communication is future work requiring an explicit request.

## Original implementation and provenance

Use independently authored code and appropriately licensed open-source
components. Record source, version, license and notices for each dependency.
Use public technical specifications and independently written behavior tests;
do not copy leaked Windows source, proprietary drivers, DLLs, certificates,
activation material, assets or trademarks into the OS.

Microsoft's [Open Specifications overview](https://learn.microsoft.com/en-us/openspecs)
explains that publication of documentation does not make every applicable
patent permission unconditional. Track the terms of each specification and
component, and obtain appropriate licensing/legal review before distributing
compatibility implementations or proprietary redistributables. An independent
implementation strategy is not a blanket legal guarantee.

## Immediate engineering order

1. Strengthen isolated, longer-lived native processes and their service ABI.
2. Design and test PE32+ application inspection/loading, then run a minimal
   Windows-format console fixture using an explicitly defined small API subset.
3. Add registry, filesystem/path and runtime/API services with lifecycle tests.
4. Qualify GPU device services before implementing and advertising Direct3D 12.
5. Expand to GUI applications, installers, audio/input and selected games.
6. Qualify anti-cheat only through supported technical and vendor acceptance.

This changes priorities and acceptance criteria, not the current kernel ABI,
filesystem format, hardware support claims or running application compatibility.
See [Windows compatibility research](windows-compatibility.md) for the current
DirectX SDK checkpoint and [cryptography direction](cryptography-direction.md)
for the post-quantum plan.

The first [implemented PE32+ inspection/staging foundation](pe-foundation.md) is now qualified on host and in an opt-in kernel build. A separate [restricted execution proof](pe-execution.md) now runs original import-free console probes at user privilege. Qualified application-fault containment and a [bounded DIR64 relocation proof](pe-relocation.md) now extend that execution work. Windows runtime services remain subsequent gates.

A [read-only import inspection gate](pe-imports.md) now checks actual linker-produced
named and ordinal requests. The [DLL export reader](pe-exports.md) now supports read-only named/ordinal lookup.
DLL loading and binding remain subsequent work; importing images are still refused by execution plans.
