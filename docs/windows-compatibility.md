# Windows applications and DirectX

Research checkpoint: December 5, 2026. This is a development plan, not a claim
that Windows applications or DirectX currently run on sysVoid OS.

## Product priority

The [Windows-first architecture decision](windows-first-architecture.md) takes
priority over this earlier component survey: Windows x64 execution and native
Windows-facing Direct3D 12 interfaces are the goal on our own kernel. Linux
binary compatibility is deferred. The translation projects below are references
and evaluated alternatives, not a chosen Wine-on-Linux architecture. Anti-cheat
requires separate technical and vendor qualification.

## Current target

Microsoft's [Agility SDK release page](https://devblogs.microsoft.com/directx/directx12agility/)
lists DirectX 12 Agility SDK **1.621.0**, SDK version 621, released December 2,
2026, as the latest stable release. It separately lists **1.722.1-preview**.
Use the newest stable release verified at integration time; evaluate previews
separately. SDK version numbers are not DirectX major-version numbers.

The SDK's [getting-started guide](https://devblogs.microsoft.com/directx/gettingstarted-dx12agility/)
describes supported Windows systems. Copying its DLLs into sysVoid does not
provide Windows system services or a graphics driver. We have no implemented
Windows ABI, PE application loader or accelerated Vulkan driver today; native
applications currently use sysVoid's bounded ELF loader and development calls.

## Components to evaluate

| Layer | Candidate and scope | sysVoid status |
| --- | --- | --- |
| Windows user-mode APIs | [Wine](https://www.winehq.org/about), a Windows compatibility layer on POSIX platforms | Port investigation; sysVoid does not provide its required platform interfaces. |
| Direct3D 8/9/10/11 | [DXVK](https://github.com/doitsujin/dxvk) translates these graphics APIs to Vulkan | Not ported or included. |
| Direct3D 12 | [vkd3d-proton](https://github.com/HansKristian-Work/vkd3d-proton) implements Direct3D 12 over Vulkan | Not ported or included; not a promise of every newest SDK feature. |
| Game integration | [Proton](https://github.com/ValveSoftware/Proton), built around Wine and graphics compatibility components | Its existing Linux integration is not a sysVoid port. |
| GPU execution | Native sysVoid device interfaces plus an evaluated Vulkan implementation | Firmware framebuffer only; acceleration is a prerequisite. |

The current [DXVK 3.x driver requirements](https://github.com/doitsujin/dxvk/wiki/Driver-support)
call for Vulkan 1.4, additional listed features, and Wine 10.1 or newer. Do not
pin an old minimum as the planned production version: recheck current release
and driver requirements together when a sysVoid port becomes feasible.

## Dependency order and acceptance gates

1. **Application/process foundations.** Define a versioned userspace service ABI,
   longer-lived processes, threads, virtual-memory operations, synchronization,
   timers, dynamic linking, filesystem handles, and recoverable application
   faults. Keep the existing private-account access gate and W^X protections.
2. **Executable investigation.** Specify bounded PE32+ x86-64 parsing, mapped
   sections, imports/relocations, TLS and exception handling. Recognition of an
   MZ/PE header is identification only, never evidence that an application runs.
   Test malformed files before executing any untrusted image. Investigate
   32-bit application needs separately from the 64-bit CPU/OS requirement.
3. **Windows API/platform port.** Inventory Wine's actual host dependencies and
   decide which sysVoid services and compatibility interfaces to implement.
   Qualify a small harmless console application before GUI applications.
4. **Accelerated graphics.** Implement and qualify device memory, DMA/IOMMU,
   command submission, synchronization, display presentation and firmware
   handling. Validate Intel integrated, AMD integrated/discrete and NVIDIA
   devices separately; existing Linux drivers cannot be loaded into our kernel.
5. **Vulkan and Direct3D.** Qualify Vulkan features/conformance on reference
   hardware before integrating evaluated DXVK/vkd3d-proton ports. Establish
   reproducible rendering tests; record API features and limitations per GPU.
6. **Applications and games.** Test installation, launch, file permissions,
   graphics, input, audio, save data, exit/crash cleanup and offline operation
   for specific application versions. Publish a tested matrix, not an
   unconditional '.exe supported' switch.

These are engineering gates, not a schedule or a commitment to a particular
porting strategy. The original-kernel requirement is retained. User-launched
Windows applications must run with that local user's permissions, without
implicit administrator rights or access to other private homes.

## Limits that remain explicit

DirectX compatibility is broader than Direct3D rendering: audio, input, media,
networking, launchers and other Windows APIs can be independent blockers.
Feature availability depends on the GPU and driver as well as the API version.
Windows kernel drivers require a different kernel interface and are not enabled
by a user-mode executable loader.

Valve's [Proton guidance](https://partner.steamgames.com/doc/steamhardware/proton)
explains that supported anti-cheat middleware can require developer enablement
and that kernel-space anti-cheat is not supported in its documented path.
DRM, launchers and services also need individual qualification. We will not
claim universal game support or bypass these controls.

No Microsoft runtime redistribution, platform changes or compatibility payloads
are added by this planning milestone. Evaluate upstream licenses, firmware and
runtime distribution terms before packaging actual components.
