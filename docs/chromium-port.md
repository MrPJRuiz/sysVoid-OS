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
