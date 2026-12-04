# Next integration: file calls from ring 3

This is an implementation handoff, not an exposed or stable ABI. The current ring-3 handler accepts exit, the arithmetic probe, and yield. File operations are implemented only through the tested kernel-facing `access::Mount` and task sessions.

## Ownership and execution

Keep the filesystem, native controller queues, DMA frames, mount, and handle table alive for the entire userspace run. The current native storage probe returns after its test and quiesces its controller; its temporary `BlockIo` cannot simply be stored as a dangling global pointer. Introduce a service parameter whose Rust lifetime spans the scheduler instead. Keep controller allocation below the task allocator checkpoint, and quiesce it before any DMA frame can be reclaimed.

File requests must execute on the owned kernel stack. The ring-0 interrupt transition stack is only 16 KiB; the filesystem's journal/extent operations need substantially more. The interrupt handler should validate call origin and return a distinct scheduler action for a file request. After restoring the kernel page-table root, the scheduler services the saved request, updates the saved return registers, and resumes the task. Do not invoke the filesystem directly on the transition stack.

Obtain the task ID and credentials from the running kernel task, never from argument registers. The scheduler must call `close_task` before releasing that task's pages, changing its authenticated identity, or reusing its ID. The existing mount tokens are opaque 64-bit values local to that mount; they are not small POSIX descriptors and do not implement inheritance or descriptor passing.

## Copy and authorization order

For a pathname request, validate its byte count, copy at most 1,024 bytes through `UserPages::copy_from_user`, then pass the resulting kernel slice to the credential session. No user pointer should reach a filesystem routine. Existing path validation rejects absolute paths, empty components, dot/dotdot, NUL, excessive depth, and oversized components.

For writes, copy at most 4 KiB into an initialized kernel buffer before calling `write_file`. For reads, preflight the entire destination as writable before reading the file or advancing its offset. Read into an initialized kernel buffer and copy only the successfully returned byte count. Add a public preflight helper around the existing private buffer plan; task mappings must remain pinned between preflight and copy. Failed pointer checks must not allocate a handle, change an offset, mutate storage, or partially fill a destination.

Handle lookup verifies the token generation, task ID, and user ID. Rights come from open; subsequent pathname permission changes do not revoke the open description. Append selects EOF inside the exclusive mount borrow. A truncate request leaves the current offset unchanged. Close invalidates its token even if deferred orphan cleanup reports an I/O error; callers must not retry it as though it still identified the old file.

## Development call set

Assign numbers and freeze their encoding only with the implementation and guest tests. Keep the existing three probe calls intact. The first file-call set should expose:

| Operation | Inputs | Successful result |
| --- | --- | --- |
| Open existing file | Path bytes, read/write/append mode | Opaque mount token |
| Read | Token, writable buffer, count | Bytes copied |
| Write | Token, readable buffer, count | Bytes committed |
| Seek | Token, origin, signed delta or absolute offset | New offset |
| Truncate | Token, new length | Completion |
| Metadata | Token, fixed-layout output buffer | Initialized metadata record |
| Synchronize | Token | Completion |
| Close | Token | Completion |
| Remove name | Path bytes | Completion |
| Rename name | Two path byte strings | Completion |

Use an explicit error encoding with no collision with valid tokens or offsets. Unknown calls and unsupported flags must fail without interpreting pointers. Every metadata record must have a documented layout and zero-initialized padding. Creation and directory enumeration can follow once their atomicity, output encoding, and error behavior are defined; the existing path API must not be presented as a finished userspace interface.

## Required guest checks

Extend a separate filesystem test ELF or an explicitly gated branch of the boot-check ELF. Use the named disposable QEMU write fixture and precreated per-user files; normal preview builds must continue to leave physical disks untouched. Test two tasks under distinct trusted test credentials and a shared mount. These credentials are fixtures, not authenticated local accounts.

The guest must exercise valid reads/writes, independent offsets, append, rename/unlink lifetime, last-close reclamation, task-exit cleanup, and rejection of another task's token. Submit supervisor aliases, code-page destinations, guard-page crossings, overflowing ranges, invalid lengths, stale tokens, and unsupported flags. Check that rejected calls preserve output buffers, offsets, and the disk. Run both cooperative and timer-preempted scheduling, then independently inspect the image with e2fsprogs and verify that all bytes outside the root partition remain unchanged.

Physical NVMe qualification, controller timeout recovery, installed-account authentication, and a production mount service remain separate prerequisites for enabling this on real installations.
