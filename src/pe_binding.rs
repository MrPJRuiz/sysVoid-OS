//! Hosted-only experiment: bind a single explicitly selected fixture DLL into
//! a fresh EXE data buffer. Addresses are hypothetical, never executable mappings.
use crate::{load_layout, pe, pe_exports, pe_imports};

const MAX_IMPORTS: usize = 256;
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Library {
    Fixture,
    Kernel32,
    Ntdll,
    Advapi32,
    User32,
    Gdi32,
    Dxgi,
    D3d12,
    SvRender,
}
impl Library {
    pub(crate) fn name(self) -> &'static [u8] {
        match self {
            Self::Fixture => b"SysVoidFixture.dll",
            Self::Kernel32 => b"Kernel32.dll",
            Self::Ntdll => b"ntdll.dll",
            Self::Advapi32 => b"Advapi32.dll",
            Self::User32 => b"User32.dll",
            Self::Gdi32 => b"Gdi32.dll",
            Self::Dxgi => b"dxgi.dll",
            Self::D3d12 => b"d3d12.dll",
            Self::SvRender => b"SysVoidRender.dll",
        }
    }
    pub(crate) fn permits(self, symbol: pe_imports::Symbol<'_>) -> bool {
        match self {
            Self::Fixture => true,
            Self::Dxgi => matches!(symbol,pe_imports::Symbol::Name{name,..} if matches!(name,b"CreateDXGIFactory"|b"CreateDXGIFactory1")),
            Self::SvRender => matches!(symbol,pe_imports::Symbol::Name{name,..} if [b"SvCreateImage".as_slice(),b"SvSubmit",b"SvReadPresent",b"SvReleaseImage",b"SvCompletedFence",b"SvUploadImage",b"SvCreateSwapChain",b"SvBackBuffer",b"SvFlip",b"SvFrontBuffer",b"SvDestroySwapChain"].contains(&name)),
            Self::D3d12 => matches!(symbol,pe_imports::Symbol::Name{name,..} if matches!(name,b"D3D12CreateDevice"|b"SvCreateExperimentalD3D12Device"|b"SvWriteExperimentalBuffer"|b"SvReadExperimentalBuffer"|b"SvExperimentalDescriptorCount"|b"SvExperimentalCpuDescriptorStart"|b"SvReadExperimentalView"|b"SvCreateExperimentalRootSignature"|b"SvRecordExperimentalBindings"|b"SvCreateExperimentalPipeline"|b"SvCreateExperimentalPipelineV2"|b"SvSetExperimentalDrawTarget")),
            Self::Gdi32 => match symbol {
                pe_imports::Symbol::Name {name,..} => [b"CreateCompatibleDC".as_slice(), b"CreateCompatibleBitmap", b"SelectObject", b"SetPixel", b"GetPixel", b"BitBlt", b"DeleteObject", b"DeleteDC"].contains(&name),
                _=>false,
            },
            Self::User32 => match symbol {
                pe_imports::Symbol::Name {name,..} => [b"CreateWindowExW".as_slice(), b"DestroyWindow", b"IsWindow", b"SetWindowTextW", b"GetWindowTextW", b"GetClientRect", b"ShowWindow", b"IsWindowVisible", b"PostMessageW", b"PeekMessageW", b"PostQuitMessage", b"GetDC", b"ReleaseDC", b"RegisterClassW", b"DispatchMessageW", b"DefWindowProcW"].contains(&name),
                _=>false,
            },
            Self::Advapi32 => match symbol {
                pe_imports::Symbol::Name { name, .. } =>
                    [b"RegCreateKeyExW".as_slice(), b"RegOpenKeyExW", b"RegSetValueExW", b"RegQueryValueExW", b"RegCloseKey", b"RegDeleteValueW", b"RegEnumValueW", b"RegEnumKeyExW", b"RegDeleteKeyW"].contains(&name),
                _ => false,
            },
            Self::Ntdll => match symbol {
                pe_imports::Symbol::Name { name, .. } =>
                    [b"RtlGetLastWin32Error".as_slice(), b"RtlSetLastWin32Error", b"RtlGetCurrentPeb"].contains(&name),
                _ => false,
            },
            Self::Kernel32 => match symbol {
                pe_imports::Symbol::Name { name, .. } =>
                    [b"GetCurrentProcessId".as_slice(), b"GetCurrentProcess", b"ExitProcess", b"VirtualAlloc", b"VirtualFree", b"VirtualProtect", b"GetLastError", b"SetLastError", b"CreateFileW", b"ReadFile", b"CloseHandle", b"WriteFile", b"CreateDirectoryW", b"SetFilePointerEx", b"FlushFileBuffers", b"DeleteFileW", b"MoveFileW", b"GetCommandLineW", b"GetEnvironmentVariableW", b"SetEnvironmentVariableW", b"GetModuleFileNameW", b"GetCurrentDirectoryW", b"SetCurrentDirectoryW", b"GetFullPathNameW", b"CreateProcessW", b"GetExitCodeProcess", b"WaitForSingleObject", b"GetExitCodeThread", b"LoadLibraryW", b"FreeLibrary", b"GetModuleHandleW", b"GetProcAddress"].contains(&name),
                _ => false,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Image(pe::Error),
    Imports(pe_imports::Error),
    Exports(pe_exports::Error),
    Unsupported,
    Identity,
    Address,
    Symbol,
    Target,
    Limit,
}

#[derive(Clone, Copy)]
struct Patch {
    offset: usize,
    value: u64,
}

pub(crate) fn image_end(image: &pe::Image<'_>, base: usize) -> Result<usize, Error> {
    if base % 65536 != 0 || base < load_layout::BASE
        || image.sections().any(|s| !s.readable() || (s.writable() && s.executable()))
    {
        return Err(Error::Address);
    }
    base.checked_add(image.image_size())
        .filter(|&end| end <= load_layout::IMAGE_END - load_layout::PAGE_SIZE)
        .ok_or(Error::Address)
}

/// Both destination slices must match their parsed image sizes. All fallible
/// validation precedes staging; neither destination is modified on rejection.
/// The pair uses hypothetical bases, not validated relocation or execution addresses.
/// The caller explicitly selects the supported module and its bytes;
/// the embedded DLL name is not a trust credential. No mapping, relocation,
/// DLL initialization, filesystem search, or execution is performed.
pub fn stage_pair(
    exe_bytes: &[u8],
    dll_bytes: &[u8],
    exe_base: usize,
    dll_base: usize,
    output: &mut [u8],
    dll_output: &mut [u8],
) -> Result<usize, Error> {
    stage_selected(Library::Fixture, exe_bytes, dll_bytes, exe_base, dll_base, output, dll_output)
}

pub fn stage_selected(
    library: Library,
    exe_bytes: &[u8],
    dll_bytes: &[u8],
    exe_base: usize,
    dll_base: usize,
    output: &mut [u8],
    dll_output: &mut [u8],
) -> Result<usize, Error> {
    let exe = pe::Image::parse(exe_bytes).map_err(Error::Image)?;
    let dll = pe::Image::inspect_dll(dll_bytes).map_err(Error::Image)?;
    if exe.subsystem() != pe::Subsystem::Console
        || (0..16).any(|i| ![1, 12].contains(&i)
            && exe.directory(i).is_some_and(|d| d.size != 0))
        || dll.entry_rva() != 0
        || (0..16).any(|i| i != 0
            && dll.directory(i).is_some_and(|d| d.size != 0))
    {
        return Err(Error::Unsupported);
    }
    let exe_end = image_end(&exe, exe_base)?;
    let dll_end = image_end(&dll, dll_base)?;
    if exe_base < dll_end && dll_base < exe_end {
        return Err(Error::Address);
    }
    if output.len() != exe.image_size() || dll_output.len() != dll.image_size() {
        return Err(Error::Address);
    }

    let imports = pe_imports::Plan::parse(&exe).map_err(Error::Imports)?;
    let exports = pe_exports::Plan::parse(&dll).map_err(Error::Exports)?;
    let mut modules = imports.modules();
    let module = modules.next().ok_or(Error::Unsupported)?;
    if modules.next().is_some() {
        return Err(Error::Unsupported);
    }
    if !module.name.eq_ignore_ascii_case(library.name())
        || !exports.dll_name().eq_ignore_ascii_case(library.name())
    {
        return Err(Error::Identity);
    }

    let mut patches = [Patch { offset: 0, value: 0 }; MAX_IMPORTS];
    let mut count = 0;
    for import in imports.imports() {
        if count == MAX_IMPORTS {
            return Err(Error::Limit);
        }
        if !library.permits(import.symbol) {
            return Err(Error::Symbol);
        }
        let export = match import.symbol {
            pe_imports::Symbol::Name { name, .. } => exports.by_name(name),
            pe_imports::Symbol::Ordinal(n) => exports.by_ordinal(u32::from(n)),
        }.ok_or(Error::Symbol)?;
        let pe_exports::Target::Code(rva) = export.target else {
            return Err(Error::Target);
        };
        let address = dll_base.checked_add(rva as usize)
            .filter(|&addr| addr < dll_end).ok_or(Error::Address)?;
        let offset = import.iat_rva as usize;
        let end = offset.checked_add(8).filter(|&end| end <= output.len())
            .ok_or(Error::Address)?;
        if patches[..count].iter().any(|p| offset < p.offset + 8 && p.offset < end) {
            return Err(Error::Address);
        }
        patches[count] = Patch { offset, value: address as u64 };
        count += 1;
    }
    if count == 0 {
        return Err(Error::Unsupported);
    }
    // Stage only after all checks succeed. stage_into checks destination size
    // and W^X before touching output. No mapping is produced by this module.
    exe.stage_into(output).map_err(Error::Image)?;
    dll.stage_into(dll_output).map_err(Error::Image)?;
    for patch in &patches[..count] {
        output[patch.offset..patch.offset + 8].copy_from_slice(&patch.value.to_le_bytes());
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    const EXE: &[u8] = include_bytes!("../assets/pe/imports.exe");
    const DLL: &[u8] = include_bytes!("../assets/pe/exports.dll");
    const EXE_BASE: usize = load_layout::BASE + 0x10000;
    const DLL_BASE: usize = load_layout::BASE + 0x20000;

    fn offset(image: &pe::Image<'_>, rva: u32) -> usize {
        let s = image.sections()
            .find(|s| rva >= s.rva && rva < s.rva + s.raw_size)
            .unwrap();
        (s.raw_offset + rva - s.rva) as usize
    }

    fn read32(b: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
    }

    fn buffers() -> (Vec<u8>, Vec<u8>) {
        (vec![0xa5; pe::Image::parse(EXE).unwrap().image_size()],
         vec![0x5a; pe::Image::inspect_dll(DLL).unwrap().image_size()])
    }

    fn rejected(exe: &[u8], dll: &[u8], exe_base: usize, dll_base: usize, expected: Error) {
        let (mut out, mut library) = buffers();
        let before = (out.clone(), library.clone());
        assert_eq!(stage_pair(exe, dll, exe_base, dll_base, &mut out, &mut library), Err(expected));
        assert_eq!((out, library), before);
    }

    #[test]
    fn stages_both_images_and_changes_only_iat_slots() {
        let image = pe::Image::parse(EXE).unwrap();
        let imports = pe_imports::Plan::parse(&image).unwrap();
        let (mut output, mut library) = buffers();
        let (mut expected_exe, mut expected_dll) = buffers();
        image.stage_into(&mut expected_exe).unwrap();
        pe::Image::inspect_dll(DLL).unwrap().stage_into(&mut expected_dll).unwrap();
        for import in imports.imports() {
            let offset = import.iat_rva as usize;
            expected_exe[offset..offset + 8].copy_from_slice(&((DLL_BASE + 0x1000) as u64).to_le_bytes());
        }
        assert_eq!(stage_pair(EXE, DLL, EXE_BASE, DLL_BASE, &mut output, &mut library), Ok(2));
        assert_eq!(output, expected_exe);
        assert_eq!(library, expected_dll);
        assert!(crate::pe_process::Plan::parse(EXE).is_err());
    }

    #[test]
    fn rejects_invalid_ranges_and_buffer_sizes_without_writes() {
        rejected(EXE, DLL, EXE_BASE, EXE_BASE, Error::Address);
        rejected(EXE, DLL, EXE_BASE, DLL_BASE + 1, Error::Address);
        rejected(EXE, DLL, EXE_BASE, usize::MAX & !0xffff, Error::Address);
        rejected(EXE, DLL, EXE_BASE, load_layout::BASE + 0x200000, Error::Address);
        for short_library in [false, true] {
            let (mut out, mut library) = buffers();
            if short_library { library.pop(); } else { out.pop(); }
            let before = (out.clone(), library.clone());
            assert_eq!(stage_pair(EXE, DLL, EXE_BASE, DLL_BASE, &mut out, &mut library), Err(Error::Address));
            assert_eq!((out, library), before);
        }
        let (mut out, mut library) = buffers();
        let before = (out.clone(), library.clone());
        assert!(stage_pair(EXE, EXE, EXE_BASE, DLL_BASE, &mut out, &mut library).is_err());
        assert_eq!((out, library), before);
    }

    #[test]
    fn rejects_wrong_identity_missing_code_data_and_forwarder() {
        let image = pe::Image::parse(EXE).unwrap();
        let descriptor = offset(&image, image.directory(1).unwrap().address);
        let name = offset(&image, read32(EXE, descriptor + 12));
        let mut wrong = EXE.to_vec();
        wrong[name] = b'X';
        rejected(&wrong, DLL, EXE_BASE, DLL_BASE, Error::Identity);
        let dll = pe::Image::inspect_dll(DLL).unwrap();
        let exports = pe_exports::Plan::parse(&dll).unwrap();
        let forwarder = exports.by_name(b"Forwarded").unwrap().ordinal;
        let data = exports.by_name(b"FixtureValue").unwrap().ordinal;
        let lookup = offset(&image, read32(EXE, descriptor));
        let iat = offset(&image, read32(EXE, descriptor + 16));
        for (ordinal, error) in [(65535, Error::Symbol), (forwarder, Error::Target), (data, Error::Target)] {
            let mut bad = EXE.to_vec();
            let value = (0x8000000000000000u64 | u64::from(ordinal)).to_le_bytes();
            // Alter the second request, after the first successful resolution.
            bad[lookup + 8..lookup + 16].copy_from_slice(&value);
            bad[iat + 8..iat + 16].copy_from_slice(&value);
            rejected(&bad, DLL, EXE_BASE, DLL_BASE, error);
        }
        let mut wrong_dll = DLL.to_vec();
        let header = offset(&dll, dll.directory(0).unwrap().address);
        let dll_name = offset(&dll, read32(DLL, header + 12));
        wrong_dll[dll_name] = b'X';
        rejected(EXE, &wrong_dll, EXE_BASE, DLL_BASE, Error::Identity);
    }
}
