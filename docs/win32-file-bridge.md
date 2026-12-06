# Initial Win32 file-service bridge

The original dual-DLL runtime passed native CI run 47656441991. This separate win32-files-self-test gate adds CreateFileW, ReadFile and CloseHandle to the original Kernel32 library. Interfaces follow the public descriptions of [CreateFileW](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfilew), [ReadFile](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-readfile) and [CloseHandle](https://learn.microsoft.com/en-us/windows/win32/api/handleapi/nf-handleapi-closehandle), with an intentionally restricted subset.

CreateFileW accepts absolute C-drive UTF-16 paths with conservative ASCII components, lowercases them and maps them beneath the native relative win32/ namespace. It rejects traversal, relative/UNC/device paths, alternate streams, unsupported characters and reserved device names. This is not full Windows path normalization or case-insensitive ext4 lookup: the future backing tree must use canonical lowercase names. Only GENERIC_READ, FILE_SHARE_READ, OPEN_EXISTING, null security/template and zero or FILE_ATTRIBUTE_NORMAL are accepted. No create/write, sharing arbitration, Unicode beyond the ASCII subset or real mount provisioning.

ReadFile accepts synchronous reads of at most 4096 bytes, a checked writable data buffer and a distinct writable byte-count output, with null OVERLAPPED. Entire ranges are checked before native cursor advancement; EOF is a successful zero-byte read. CloseHandle accepts only handles previously opened by the same task through this adapter. Four simultaneous handles are supported per task. Native open/read/close use the existing Service ABI, and native service teardown closes leaked descriptors. Failure sets the private last-error value; the native backend currently collapses some I/O/access failures to generic errors.

The opt-in VM test deliberately uses a deterministic in-memory, read-only Service backend implementing the same native file-call interface as the ext4 service, not an actual disk. It exposes only win32/readme.txt. Two interleaved PE guests verify traversal rejection, case normalization, independent cursors, cross-task handle rejection, invalid buffer handling without cursor advancement, EOF, close/double-close and exit cleanup. Hosted tests check path rules. Native tests also verify GS restoration and frame reclamation and retain previous PE/ELF gates.

The adapter is designed to call the existing native Service contract, but connecting it to an authenticated ext4 session, provisioning and confining its backing namespace (including restricting direct native file calls), validating real disk I/O, and implementing write/create semantics remain explicit prerequisites. No general Windows application launch or disk C-drive mount is enabled.

```sh
source .test-tools/env.sh
uv run --no-project python scripts/check_pe.py
cargo build --release --locked --offline --features win32-files-self-test --target-dir target/win32-files-native
cargo build --release --locked --offline --manifest-path apps/boot-check/Cargo.toml --target x86_64-unknown-none --target-dir target
uv run --no-project python scripts/smoke_boot.py "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" --qemu "$SYSVOID_QEMU" --image target/win32-files-native/x86_64-unknown-uefi/release/sysvoid.efi --expect-win32-files
```

Supplemental hosted-runner qualification is configured. Wait for completed results before claiming validation. Pinned emulator and broader regressions remain merge prerequisites.
