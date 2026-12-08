# Chromium on sysVoid OS — initial platform audit

Target: an open-source Chromium build running locally on bare-metal sysVoid
x86-64, with a working browser sandbox. Do not treat a host browser, remote
rendering, or a VM as completion. The Windows-compatible PE platform is the
first investigation because it is already the project's priority; an
upstream native platform port remains an alternative if that ABI cannot
support Chromium securely. No proprietary Windows components are bundled.

## Offline inspection

Build the audit using the same source parsers as the current kernel:

    rustc --edition=2024 --target x86_64-unknown-linux-gnu scripts/audit_chromium.rs -o target/audit-chromium
    target/audit-chromium /path/to/chromium/chrome.exe /path/to/chromium/chrome.dll

Select an official upstream x64 build and record its exact revision and
SHA-256 hashes before inspection. The tool does not execute any binary or
contact the network. Current PE image admission is capped at 64 MiB of
mapped image, 96 sections; import admission is capped at 32 modules and
256 symbols and refuses nonempty bound/delay import directories. A rejection
is an actual current loader limitation, not evidence of a broken Chromium
binary. Passing structural admission does not imply that the runtime
can resolve the imports or run the program.

## Release gates in order

1. Qualify the exact binary layout, dynamic dependency loading, exception
   unwinding, thread-local storage, process/thread creation and synchronization,
   virtual memory, heap, file and registry compatibility.
2. Implement required GUI, compositor, input, fonts, shared memory, IPC and
   timer APIs. Verify offline renderer output and independent screenshot
   evidence without disabling Chromium sandboxing.
3. Enforce process and resource separation, sandbox policy, entropy and
   certificate trust. Verify denial cases independently. No default flags
   that disable the sandbox, TLS verification or other protections.
4. After native networking is available, verify DNS, TCP/UDP, IPv6-first
   routing and fallback, HTTPS and certificate rejection, and test an
   ordinary web page and chatgpt.com through regular browser login.

No Chromium binary has been installed or tested by this change. No external
network browsing is available yet. Ordinary ChatGPT website sign-in does
not by itself grant this conversation remote access to the computer.

Upstream references:
https://chromium.googlesource.com/chromium/src/+/HEAD/docs/windows_build_instructions.md
https://chromium.googlesource.com/chromium/src/+/HEAD/docs/design/sandbox.md

## Actual upstream audit results

Run 48095168448 initially failed because the full bootstrap expected uv.
The hosted-only compiler correction passed run 48096604231, which audited
actual upstream Chromium Win_x64 EXE and DLL without executing them.
chrome.exe has a 3,170,304-byte mapped image, 12 sections, delay imports
(384 bytes), TLS (40 bytes), unwind data (72,048 bytes) and load config
(320 bytes). Runtime import admission rejected it with Unsupported.
chrome.dll failed ImageSize (current runtime cap 64 MiB).
The next audit adds hosted-only metadata parsing up to 512 MiB and bounded
RVA-based delayed DLL names. Runtime limits and binding refusal remain
unchanged. No browser execution, larger runtime mapping or delayed binding
is claimed. See https://learn.microsoft.com/en-us/windows/win32/debug/pe-format
for the delay directory layout. The actual snapshot is recorded with hashes
in the audit artifact; no upstream binary is redistributed in this change.

## Address space prerequisite

Run 48097147715 measured chrome.dll at 357,572,608 mapped bytes and found
11 delayed module names in chrome.exe. Delay module inspection on the DLL
still rejected its metadata (Name); ordinary runtime admission remains
unchanged. The current kernel also uses a single 2 MiB user leaf table,
which is a stricter runtime constraint than the PE image size limit.
The new opt-in wide-user-self-test uses sparse 4 KiB leaf tables within a
512 MiB aperture, and replaces per-page stack bitmaps with page-rounded
interval checks. A boot oracle tests cross-leaf copy, a mapping at 400 MiB,
read-only protection and guard holes, then runs the ordinary two ring-3
ELF tasks with their stacks in the last leaf. Legacy Win32 memory fixture
combinations are refused in this feature. This is not yet a Chromium
loader or a general virtual memory allocator. Runtime PE image admission,
TLS, delay binding, unwind, sandbox and browser execution remain open.
