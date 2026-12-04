# Development file-call ABI

The prototype now executes file calls from the external ring-3 ELF through the credential-bound mount service. This is an experimental sysVoid ABI, not the Linux or POSIX syscall ABI. Normal preview builds have no mounted file service and return `Unavailable` for these calls. Storage writes remain gated to the named, explicitly marked disposable QEMU fixture in the file-call self-test builds.

## Registers and results

Invoke `int 0x80` with the operation number in RAX. The four argument registers are RDI, RSI, RDX, and R10. The return value is in RAX, with a separate status in RDX; callers must check status before interpreting the value. This preserves the complete unsigned 64-bit token/offset space without confusing a valid high-bit token with an error. Ignore RAX when status is nonzero. Calls 1–3 retain their existing exit/arithmetic/yield probe behavior.

| Status | Meaning |
| --- | --- |
| 0 | Success |
| 1 | Unsupported operation/mode/origin or invalid transfer size |
| 2 | Invalid, inaccessible, or non-writable user buffer |
| 3 | File operation failed: access, token, namespace, capacity, or I/O error |
| 4 | No file service is available |

These coarse statuses do not provide a full errno interface. Invalid handles, denied access, missing paths, and storage errors currently share status 3. Unknown calls fail without inspecting pointers. Unsupported open modes and seek origins are rejected before performing their operation. Path syntax is validated by the credential layer after copying the byte string.

| RAX | Operation | RDI | RSI | RDX input | R10 | Successful RAX |
| --- | --- | --- | --- | --- | --- | --- |
| 10 | Open existing file | Path pointer | Path byte count | Mode | Unused | Opaque mount token |
| 11 | Read | Token | Writable buffer | Byte count | Unused | Bytes copied |
| 12 | Write | Token | Readable buffer | Byte count | Unused | Bytes committed |
| 13 | Seek | Token | Absolute offset or signed delta | Origin | Unused | New offset |
| 14 | Close | Token | Unused | Unused | Unused | 0 |
| 15 | Truncate | Token | New length | Unused | Unused | 0 |
| 16 | Remove name | Path pointer | Path byte count | Unused | Unused | 0 |
| 17 | Rename name | Old path pointer | Old byte count | New path pointer | New byte count | 0 |
| 18 | Metadata | Token | Writable output | Exactly 32 | Unused | 32 |
| 19 | Synchronize | Token | Unused | Unused | Unused | 0 |

Open modes are 0 read, 1 write, 2 read/write, 3 append, and 4 read/append. Open does not create or truncate a file. Seek origins are 0 absolute, 1 current, and 2 EOF; deltas for current/EOF are signed two's-complement 64-bit values. Invalid underflow, overflow, or offsets above the supported logical file limit leave the offset unchanged. Truncate does not move the offset. Close invalidates the token even if deferred reclamation reports an I/O error; do not retry it as though it still identified the old file. Unused argument registers are ignored.

## Buffer and metadata layout

Pathnames contain 1–1,024 explicit bytes and need no NUL terminator. Existing path rules reject absolute paths, empty components, dot/dotdot, embedded NUL, excessive depth, and oversized components. File transfers accept at most 4 KiB; zero-byte transfers do not dereference the pointer but still validate the handle and access mode.

The dispatcher copies path/write inputs into initialized kernel buffers. For reads and metadata it preflights the complete writable destination before reading storage or advancing an offset, then copies only the successfully returned bytes. EOF leaves the rest of the user's buffer unchanged. User page tables and frames remain pinned between validation and copy. No submitted pointer reaches the filesystem backend directly.

The metadata record uses little-endian integers and explicit byte encoding; it does not expose Rust struct padding.

| Byte offset | Size | Field |
| --- | --- | --- |
| 0 | 4 | User ID |
| 4 | 4 | Group ID |
| 8 | 2 | Permission mode |
| 10 | 2 | Link count |
| 12 | 4 | Zero, reserved |
| 16 | 8 | Logical size |
| 24 | 4 | Type: 1 regular, 2 directory |
| 28 | 4 | Record version, currently 1 |

Only regular-file handles are currently exposed. Creation, directory handles/enumeration, duplicate/shared descriptions, inheritance, descriptor passing, asynchronous I/O, libc integration, and a stable application SDK remain pending.

## Execution and lifetime

The ring-0 interrupt handler validates call origin and returns a file-request scheduler action without running filesystem code. The scheduler restores its kernel page-table root and performs the request on the owned kernel stack, not the 16 KiB interrupt transition stack. It updates the saved result registers and resumes the task through the ordinary context-switch path.

The service receives trusted task IDs and a bounded kernel-owned credential registry. User argument registers cannot select an identity. The native tests use distinct fixture user IDs; this is not a persistent account database or authenticated login. The service also receives its mutation timestamp from trusted setup. The reproducible tests use a fixed epoch; an RTC/time service is not implemented yet.

The native controller queues, DMA frames, filesystem, mount, handle table, and registry stay alive through the userspace scheduler call using ordinary Rust borrows. Controller allocations precede the task allocator checkpoint. The scheduler closes each task's handles before its pages can be reclaimed or its identity reused. On a guest/service error it returns through mount cleanup and controller shutdown; retained DMA pages are not reclaimed. Fatal CPU exceptions still halt with pages retained.

The file-call self-test starts a live service after the boot timer probe, verifies successful task teardown, checks that no handles remain, removes its test directory, remounts the resulting filesystem read-only, and quiesces the controller. It verifies the kernel-stack boundary canary afterward. The default boot continues to use the unavailable service and leaves physical disks untouched.

## Verification

```sh
uv run --no-project python scripts/check_file_calls.py
uv run --no-project python scripts/check_storage.py "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" \
  --qemu "$SYSVOID_QEMU" --case file-syscalls --case file-syscalls-groups \
  --case file-syscalls-preemption --case file-syscalls-preemption-groups \
  --case file-syscalls-abort
```

The latest complete native storage run passes 50 cases, including the file-call matrix and abort path. All ten hosted suites pass their quick checks; separate normal boot, supervisor isolation, and timer-preemption checks also pass.

The host runs the real dispatcher with a permission-aware memory model. It checks whole-range preflight, invalid lengths/flags/tasks, no offset advance after a bad buffer, EOF copies, initialized metadata padding, unchanged neighboring files, and orphan reclamation after task teardown.

The external guest ELF checks successful operations, private user files, another task's token, closed tokens, code-page destinations, supervisor aliases, guard/out-of-range buffers, integer overflow, append/seek, rename/unlink lifetime, metadata, synchronization, and exit with an intentionally open unlinked file. The matrix uses one and eight allocation groups under cooperative and timer-preempted scheduling. A negative variant aborts after unlink and proves mount cleanup and controller quiescence without reporting task completion. The host runs e2fsck and verifies every byte outside the root partition after each case.

Physical NVMe qualification, controller timeout recovery, installed-account authentication, and a production mount service remain prerequisites for enabling this on real installations.
