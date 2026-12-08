# Installation, local accounts, and drivers

The bootable ISO is a live developer preview. It boots the kernel and the two-task ELF smoke program without an installed system. The boot path opens its executable read-only and leaves host disks untouched. The ISO has an x86-64 UEFI boot entry and an embedded GPT EFI System Partition. Secure Boot signing and physical hardware qualification are pending.

## Installed disk layout

The first installed-system target is GPT with a FAT32 EFI System Partition and an ext4 root partition. The FAT32 partition holds the UEFI boot files. The ext4 partition will hold the installed system and local user data.

The development ext4 backend supports 4 KiB blocks, 256-byte inodes, 64-byte group descriptors, CRC32C metadata checksums, multiple allocation groups, and relative paths through up to 16 components. It validates metadata and linear directory checksums, reads inline or one-level external extents, and supports sparse regular files. The opt-in writer journals mutations and resumes orphan cleanup before exposing the filesystem. Deeper trees, indexed directories, unwritten extents, alternate access controls, and foreign journal revocation remain unsupported. The detailed implementation and test limits below apply; the normal ISO keeps these write-test paths disabled.

The [account-storage readiness gate](storage-readiness.md) defines the completed development storage prerequisite and the remaining deployment/compatibility boundaries.

## Installer and local sign-in

The [local account authority](local-accounts.md) now implements the persistent account store, first-administrator setup API, private homes, Argon2id verification, account administration and bounded authentication sessions. Opt-in native tests derive scheduler identities from successful login and exercise file isolation.

Remaining installation/session integration:

1. Add a graphical installer that identifies disks, proposes partition changes and requires explicit confirmation before writing to the selected disk. Physical block-device qualification remains necessary.
2. Integrate the [completed graphical setup/sign-in prototype](graphical-sign-in.md) with installer provisioning and broader physical input qualification. Native USB typing and pointer clicks now work through the [QEMU xHCI prototype](native-usb-input.md). The QEMU flow already uses password confirmation and hardware entropy.
3. Extend the [authenticated desktop launcher](desktop-sessions.md) beyond its completed diagnostic-task lifecycle, and qualify the production platform clock. Add general application/window management and explicit cancellation/background-process policy.

## Credential-bound filesystem access

`src/access.rs` supplies an allocation-free mount and credential session over the shared backend. Trusted kernel code fixes a mount's read-only flag and constructs credentials from a user ID, primary group, at most sixteen supplementary groups, and a creation mask. A session holds the exclusive mount borrow across traversal checks and mutation. Untrusted programs must not construct credentials or access the underlying filesystem directly.

The layer checks search permission on every ancestor, selects owner/group/other permission bits without falling back to a more permissive class, and checks file read/write permissions separately from directory namespace permissions. New entries inherit the caller's IDs and creation mask. Sticky directories protect both removal and rename replacement. Hard links require source ownership or UID zero; group read/write alone cannot create a link to another owner's file. Only the owner or UID zero may change modes; a non-root owner can change group only to one of its own groups and cannot transfer ownership. Read-only mounts reject mutation and maintenance even for UID zero. `Filesystem::open_read_only` also preserves clean foreign journals without normalizing them, refuses volumes with pending journal/orphan recovery before writing, and blocks backend commits, discard, and flush. Mount sessions cannot weaken an underlying read-only filesystem. Opening a writable backend first can perform recovery before a later read-only session is created; callers needing an untouched device must use the read-only open path. UID zero is the prototype's privileged identity, not an implementation of administrator elevation or capabilities.

The gate refuses set-ID semantics and files or traversed directories carrying inline/external extended attributes, including ACLs and security labels. It does not silently interpret those objects using permission bits alone. Sticky directories are supported; set-ID execution, set-group inheritance, ACL evaluation, symlinks, mount namespaces, and execute authorization are not implemented. The backend exposes all permission bits and rejects unsupported mode requests rather than silently stripping them.

```sh
uv run --no-project python scripts/check_access.py
```

The hosted suite uses separate identities, primary/supplementary groups, high 32-bit IDs, read-only mounts, private and shared directories, imported attributes, and malformed paths. Hosted access denials must leave the complete disk image unchanged and issue no write/flush events. A denied native read must also leave its output buffer unchanged. Allowed mutations are checked with e2fsprogs and interrupted at each logical write/persistence/flush event. The native mutation self-test exercises the same Rust code through QEMU NVMe, including owner creation masks, denial of another user's access, read-only enforcement, namespace changes, and privileged maintenance.

The credential layer now backs an experimental ring-3 file-call ABI through checked user buffers. The native service maps trusted scheduler task IDs to distinct fixture credentials and closes handles before reclaiming task pages. Persistent account authentication and a production mount service remain pending. See the [development ABI and native verification](file-syscalls.md) for the exact operation set and limits.

## Task-bound file handles

The kernel-facing mount service now has thirty-two opaque handle slots shared by its tasks. `Mount::task_access` requires a trusted nonzero task ID and credentials. Open checks path search and read/write permissions, captures access rights, and leases the inode and its generation. Each handle records its task, user ID, independent offset, and access/append mode. The 64-bit token includes a slot generation; closed slots never wrap their generation and stale tokens cannot access reused slots. Tokens are local to their issuing mount and are not a POSIX descriptor ABI.

Reads, writes, seeks, truncation, metadata inspection, synchronization, close, and task teardown operate on the leased inode rather than resolving its former name. Renaming a file, replacing a filename with another inode, or removing its last link does not redirect an existing handle. Multiple opens have independent offsets. Append chooses the current EOF and commits the chunk while holding the exclusive mount borrow. Rights granted by open remain valid after a later mode change; a fresh open checks the new permissions. Directory handles, duplicate/shared open descriptions, inheritance, descriptor passing, and asynchronous I/O are not implemented.

Last-link removal of a leased file records its actual size and allocation in the standard orphan chain. Runtime cleanup skips live leased inodes, but can retire other entries behind them. Reads and writes continue after unlink; truncating that inode retains the orphan chain pointer while reclaiming its tail in bounded transactions. Free-space TRIM continues to treat the retained blocks as allocated. Last close drops the lease and completes reclamation; after a crash all volatile leases are gone and normal recovery reclaims the orphaned files.

`close_task` invalidates all handles for the supplied task/user identity and attempts every release even if one cleanup reports an error. Explicit close reports reclamation failures and invalidates its token even on I/O error. Mount destruction also attempts to release every handle; an uncertain failure poisons the filesystem. The scheduler must close task handles before reusing a task ID or changing its authenticated identity. The file-call service now wires these lifecycle calls into the ring-3 scheduler in the gated native test. The [development file-call ABI](file-syscalls.md) records service lifetimes, the stack boundary, copy/authorization order, and guest tests.

```sh
uv run --no-project python scripts/check_handles.py
```

The latest full handle run passes 1,458 cases; the hosted runner now also includes the file-call dispatcher suite. The suite verifies task and user isolation, closed/forged tokens, slot exhaustion/reuse, access modes, independent offsets, append, renaming/replacement, live unlinked reads/writes, large sparse truncation, external trees, orphan retirement across inode-table pages, mount/task cleanup, and TRIM preservation. It compares interrupted unlink/replacement/close against independent e2fsck recovery under writeback and write-through models. The host device treats injected loss as terminal so destructor cleanup cannot perform successful writes after simulated power failure. Native NVMe tests exercise the same handles, lifetime, rights, seek, append, and teardown paths before checking the filesystem independently.

## Driver design references

Firmware PCI enumeration records display, storage, and USB controller IDs over serial before the firmware handoff. Firmware GOP supplies the preview's boot framebuffer. Native drivers need their own device discovery, PCI resource handling, interrupts, and DMA.

| Device family | Current reference | First validation |
| --- | --- | --- |
| NVMe storage | [NVMe 2.4 specifications](https://nvmexpress.org/specifications/) | QEMU test reads a fragmented FAT32 file through native NVMe. A separate QEMU fixture exercises write and flush. Physical devices are pending. |
| USB keyboard and mouse | xHCI controller programming interface and USB HID | Enumerate USB devices and receive keyboard input after the firmware handoff. |
| Intel integrated graphics | [Intel Xe display and GPU documentation](https://docs.kernel.org/gpu/xe/) | Identify device IDs and qualify display output on a specific Intel platform. |
| AMD integrated and discrete Radeon | [AMDGPU and Radeon hardware documentation](https://docs.kernel.org/gpu/amdgpu/) | Validate an AMD APU and a discrete RDNA card separately. |
| NVIDIA discrete | [NVIDIA open GPU kernel modules 620.85.02](https://github.com/NVIDIA/open-gpu-kernel-modules/releases/tag/620.85.02) | Identify the device and its firmware requirements before implementing a native control path. |

The Intel and AMD references describe Linux drivers. NVIDIA's open modules also require a Linux kernel interface and compatible firmware. The preview ships firmware-based display support and PCI inventory. Native display modes, accelerators, and installation storage drivers require implementation and testing in sysVoid.

## Native storage development test

The opt-in NVMe test initializes the QEMU NVMe controller after UEFI boot services exit and polls for command completions. It identifies namespace 1, reads the primary GPT and validates both checksums, then follows a FAT32 root-directory and file cluster chain. It also reads an 8,193-byte file from a separate ext4 partition. The harness creates the ext4 image with [e2fsprogs](https://e2fsprogs.sourceforge.net/) 1.47.4 and verifies each clean fixture using `e2fsck -fn`. The FAT32 fixture contains a 1,024-byte file stored in noncontiguous clusters.

Build the boot-check ELF as described in the README and make `mke2fs` and `e2fsck` available on your path. Then run the test.

```sh
cargo build --release --locked --offline --features nvme-self-test --target-dir target/nvme-self-test
uv run --no-project python scripts/smoke_boot.py /path/to/OVMF_CODE_4M.fd /path/to/OVMF_VARS_4M.fd \
    --image target/nvme-self-test/x86_64-unknown-uefi/release/sysvoid.efi --expect-nvme
```

The smoke harness creates and attaches a disposable read-only NVMe image. Use `--expect-nvme-gpt-error` or `--expect-nvme-fat-error` in place of `--expect-nvme` to test rejection of a bad GPT checksum or a cyclic FAT32 file chain. Use `--expect-nvme-ext4-error --ext4-damage superblock` to test a bad ext4 superblock checksum. The other damage choices are `group`, `inode`, and `directory`.

The probe is limited to QEMU's emulated controller, with identity-mapped DMA, 4 KiB controller pages, and 512-byte namespace blocks. The FAT32 reader supports short names in the root directory, with bounded file and directory reads. The current live ISO still uses the firmware to load its boot files. Hardware NVMe qualification, recovery using the backup GPT, and filesystem writes are pending.


### Native write and flush development test

The opt-in write build requires the named emulated controller, a dedicated GPT test partition, and known contents in all three sectors of that partition. It writes only the middle sector, issues the NVMe Flush command, and reads back all three sectors. The harness closes QEMU and checks the entire backing image against the expected one-sector change. The guard test uses an invalid signature and checks that the entire image stays byte-for-byte identical.

```sh
cargo build --release --locked --offline --features nvme-write-self-test --target-dir target/nvme-write-self-test
uv run --no-project python scripts/smoke_boot.py /path/to/OVMF_CODE_4M.fd /path/to/OVMF_VARS_4M.fd \
    --image target/nvme-write-self-test/x86_64-unknown-uefi/release/sysvoid.efi --expect-nvme-write
```

Use `--expect-nvme-write-guard` with the same build for the guard test. These checks use disposable emulated storage and do not qualify physical SSDs or power-loss behavior.

### Existing ext4 file overwrite

The separate `ext4-write-self-test` build uses the same guarded QEMU fixture. It validates the ext4 metadata and the file's original contents, resolves one already-initialized file sector through the inode's extent map, writes that sector, flushes the NVMe namespace, and reads the complete file back. The write leaves file length, allocation, directory entries, and timestamps alone.

After QEMU exits, the harness uses `debugfs` to independently locate the expected sector, verifies the entire disk image with just that sector replaced, runs `e2fsck -fn` on the resulting partition, and compares the file extracted by `debugfs`.

```sh
cargo build --release --locked --offline --features ext4-write-self-test --target-dir target/ext4-write-self-test
uv run --no-project python scripts/smoke_boot.py /path/to/OVMF_CODE_4M.fd /path/to/OVMF_VARS_4M.fd \
    --image target/ext4-write-self-test/x86_64-unknown-uefi/release/sysvoid.efi --expect-ext4-write
```

Use `--expect-ext4-write-guard` to verify the entire disk stays unchanged when the fixture marker is invalid. This test covers an existing data extent. Creating, deleting, or resizing files still requires allocation metadata updates and journal recovery.

### Read-only ext4 journal recovery test

The `ext4-journal-self-test` build reads the internal JBD2 journal on an ext4 fixture marked for recovery. It checks the journal superblock, descriptor, commit, and journal data CRC32C before overlaying committed data for one file block in memory. A later uncommitted transaction leaves the earlier committed data in place. The normal ext4 reader still rejects volumes that need recovery. The reader processes a bounded log with one 64-bit checksum-v3 tag per transaction, all targeting the test file block. Revocations and fast commits are outside this subset.

The harness independently replays a copy using `e2fsck` and compares the recovered file contents. QEMU attaches the original fixture read-only, and a full-image digest verifies it stayed unchanged.

```sh
cargo build --release --locked --offline --features ext4-journal-self-test --target-dir target/ext4-journal-self-test
uv run --no-project python scripts/smoke_boot.py /path/to/OVMF_CODE_4M.fd /path/to/OVMF_VARS_4M.fd \
    --image target/ext4-journal-self-test/x86_64-unknown-uefi/release/sysvoid.efi --expect-ext4-journal
```

Use `--expect-ext4-journal-uncommitted` to confirm that data without a commit record is ignored, or `--expect-ext4-journal-corrupt` to confirm that data with a bad checksum is rejected. Use `--expect-ext4-journal-tail` to check that an uncommitted tail leaves earlier committed data intact. The write test below persists the recovered block. The retirement test covers clearing recovery state for the bounded fixture. Revocations and multiple target blocks remain pending.

### Persisting a journal checkpoint

The opt-in `ext4-journal-write-self-test` build adds one guarded NVMe write. It validates the same emulated-controller serial and scratch partition as the write tests, checks the complete journal transaction before copying its data to the original file block, and flushes before reporting success. It leaves the journal intact and the ext4 recovery flag set so replay can be repeated.

The harness kills QEMU after the flush marker and checks the complete backing image against an independently located one-block replacement. It then starts QEMU again with the same disk and verifies repeat replay leaves the full image identical to the first checkpoint.

```sh
cargo build --release --locked --offline --features ext4-journal-write-self-test --target-dir target/ext4-journal-write-self-test
uv run --no-project python scripts/smoke_boot.py /path/to/OVMF_CODE_4M.fd /path/to/OVMF_VARS_4M.fd \
    --image target/ext4-journal-write-self-test/x86_64-unknown-uefi/release/sysvoid.efi --expect-ext4-journal-write
```

The abrupt VM stop exercises the state after a completed flush. Torn writes and interruption before flush completion require separate tests.

### Retiring the journal after replay

The guarded retirement builds flush the recovered file block, then separately flush the updated JBD2 header. Only after that barrier does sysVoid clear the ext4 recovery bit, rewrite the superblock checksum, and flush again. The restart path validates the retired journal header and the already-checkpointed file contents before clearing the ext4 flag. Afterward, the clean-volume reader verifies the file again.

The first QEMU process stops after the journal header flush and before clearing the ext4 flag. The harness kills it, checks the full intermediate disk image, then reboots the same disk with the complete recovery build. It verifies the final disk byte-for-byte against independently derived block changes, runs `e2fsck -fn`, and extracts the file with `debugfs`. This exercises one bounded recovery path and a flush-boundary interruption.

```sh
cargo build --release --locked --offline --features ext4-journal-retire-interrupt-self-test --target-dir target/ext4-journal-retire-interrupt-self-test
cargo build --release --locked --offline --features ext4-journal-retire-self-test --target-dir target/ext4-journal-retire-self-test
uv run --no-project python scripts/smoke_boot.py /path/to/OVMF_CODE_4M.fd /path/to/OVMF_VARS_4M.fd \
    --expect-ext4-journal-retire \
    --interrupt-image target/ext4-journal-retire-interrupt-self-test/x86_64-unknown-uefi/release/sysvoid.efi \
    --image target/ext4-journal-retire-self-test/x86_64-unknown-uefi/release/sysvoid.efi
```

### Bounded journal writer and power-loss tests

The opt-in `ext4-journal-publish-self-test` writes a new checksummed transaction into an empty log on the marked QEMU disk. The encoder accepts up to twelve unique authorized block targets and handles checksum-v3 tags, shared UUID tags, and escaped data. The transport writes the descriptor and payload blocks, flushes them, then writes and flushes the commit record. It preserves the home blocks and recovery marker so replay can decide what became durable.

The regression command tests single-block and two-block publication. Each test forcibly kills QEMU at a flush boundary, boots a separate read-only recovery image, compares the entire disk against the expected durable records, and independently replays a copy with `e2fsck`. Interrupting before commit must preserve the old file; interrupting after commit must recover all new data. Additional guards reject a missing fixture signature and a nonempty log without changing the disk. Recovery also rejects checksum-valid descriptors containing unauthorized or duplicate targets.

These tests use a prevalidated filesystem with its recovery marker already set and a fixed, empty journal region. Mount-time journal initialization, live log-space management, metadata allocation transactions, and arbitrary device power failures remain outside this development subset.

## Shared journaled filesystem API

The opt-in `ext4-mutation` module provides synchronous file and directory creation, dense file growth and overwrite, shrinking/truncation, unlink/rmdir, hard links, rename with atomic regular-file replacement, ownership/mode updates, metadata queries, directory enumeration, file reads, explicit sync, and free-space TRIM. UID/GID fields support their full 32-bit values. It stores ordinary ext4 metadata with CRC32C checksums; the future VFS must authorize access before calling this kernel API.

The backend borrows its entire partition exclusively. It checks allocation bitmap checksums, counter consistency, reserved inode and metadata allocation, dense extent coverage, physical extent overlap, journal bounds, and transaction size before publishing writes. Each mutation journals its data and metadata together, flushes the commit before writing home blocks, flushes home blocks before retiring the log, and clears the ext4 recovery flag last. An uncertain write/flush/discard failure poisons the mounted instance; callers must quiesce the device and reopen for recovery before further operations. There is no background writeback or concurrent allocator in this version.

TRIM scans the current checksummed free-block bitmap while holding the same exclusive partition borrow as allocation. The NVMe adapter translates each range into partition-bounded sectors and uses the controller's Dataset Management limits. It refuses unsupported discard and never schedules discard before journal recovery. Periodic scheduling belongs to the future mounted-filesystem service; the current API implements an explicit synchronous trim operation.

### Validation

Run the shared Rust implementation against disposable ext4 images on a Linux development host:

```sh
uv run --no-project python scripts/check_mutations.py
```

This builds `tools/storage-check` without external Rust dependencies. It checks specified file contents and modes, runs `e2fsck`, injects failures before writes and persistence/flush events under both write-back and write-through models, then reopens and verifies an entirely old or entirely new namespace. It also interrupts recovery itself, expands directories, reuses freed inodes, checks 32-bit ownership, verifies that TRIM preserves all allocated blocks, and rejects damaged metadata without changing the image. The model persists whole 4 KiB pages; torn-sector and physical-controller tests remain separate requirements.

The `ext4-mutation-self-test` build runs the same no_std code through the native NVMe transport in QEMU. Its disposable, named disk and guard partition are required before writes. The test creates a private file and directory, changes ownership, grows and reads the file, renames and truncates it, removes the file and directory, then trims free ranges. The harness verifies all sectors outside the root partition and checks the resulting ext4 filesystem with `e2fsck`.

### Multi-group and stack validation

```sh
uv run --no-project python scripts/check_groups.py
```

This creates a 262 MiB image with 66 small groups, including a partial final group, sparse superblocks, lazy bitmaps, and a second descriptor-table block. It fills 4,083 empty files to force an inode into group 64, then grows that file across data groups, truncates and deletes it, and reuses the inode. Both write-back and write-through failure models verify every mutation boundary; e2fsck checks accounting and checksums after recovery. The native regression suite also exercises an eight-group root partition and allocation-aware NVMe TRIM.

After firmware exit the kernel now switches to a reserved 1 MiB bootstrap stack in its own image. It checks a 4 KiB boundary canary before entering the userspace tests. This keeps bounded journal buffers off the firmware's stack. The canary is a diagnostic boundary check; it is not a hardware guard page.

### Extent trees and large files

```sh
uv run --no-project python scripts/check_extents.py
```

This suite forces conversion from four inline extents into an external leaf, fills all 340 leaf entries, splits into a second leaf, and converts back to inline extents after shrinking. It checks atomic overwrite, replacement, deletion, and allocation under injected power loss, refuses corrupted or self-aliasing leaves without disk writes, and validates results with e2fsck. A sparse host image contains a dense ext4 file larger than 4 GiB; the test verifies 64-bit sizes, offset reads/writes, appending, and the actual physical block selected by debugfs. This suite tests initialized, densely allocated data independently of the separate sparse-file suite.

The native mutation test also creates fragmented files, reads them through their external leaves, atomically replaces another fragmented file, truncates back to inline extents, and releases both data and extent-node blocks.

### Bounded orphan cleanup

```sh
uv run --no-project python scripts/check_orphans.py
```

Large truncation, unlink, and replacement first publish the new file size or namespace together with the standard ext4 orphan-list record. Cleanup then reclaims one physical group's tail per committed transaction, updates extent nodes and accounting, and removes the orphan record last. This keeps large deletions within the twelve-block journal budget. A remount replays the journal, validates the orphan chain and referenced allocations, and finishes cleanup before exposing the filesystem or allowing TRIM. Cyclic, reserved, or unallocated orphan references are refused before reclamation.

The reference fixture is a dense 64 KiB file with blocks scattered across sixteen allocation groups. Its mapping is constructed by e2fsprogs and checked independently. The suite injects interruptions into mutation and resumed cleanup, compares sysVoid's namespace and data with e2fsck recovery, and verifies hard-link preservation. Separate large-file checks truncate and delete a dense file beyond 4 GiB. The latest full orphan suite passes 8,897 interruption, restart, hard-link, and malformed-chain cases; this covers logical writes, persistence, and flush boundaries, not torn-sector physical failures.

The backend serializes mutations and completes reclaimable cleanup before returning. Live inode leases defer reclamation of open unlinked files; cleanup skips those entries and can retire later orphans by updating their predecessor checksums. Last close reclaims the retained file. Crash-time remount has no surviving leases and reclaims the remaining orphan chain. The experimental ring-3 service exposes these handles through the documented sysVoid development ABI; it is not a POSIX descriptor ABI. The classic orphan list is compatible with the supported format; orphan-file feature volumes remain unsupported.

### Sparse files and weekly maintenance

Regular files support leading, interior, and trailing holes, writes past EOF, and growth by truncation. Reads return zero for unallocated regular-file ranges. Missing journal blocks remain errors, including a missing descriptor behind a valid inode checksum; a native regression verifies refusal without modifying the fixture. Extending a retained partial page clears bytes after the previous EOF before publishing a larger size, including files created by a foreign ext4 implementation. Extents are inserted in logical order and adjacent mappings are merged when possible. Unwritten extents remain unsupported and are refused. Files larger than 4 GiB are tested on a 32 MiB filesystem without allocating their gaps.

```sh
uv run --no-project python scripts/check_sparse.py
uv run --no-project python scripts/check_maintenance.py
```

`Filesystem::trim_if_due(utc_seconds)` provides a persistent seven-day policy, following the weekly baseline described by the [util-linux fstrim documentation](https://kernel.googlesource.com/pub/scm/utils/util-linux/util-linux/+/refs/tags/v2.41.1/sys-utils/fstrim.8.adoc). It skips unsupported devices, intervals shorter than a week, and backward clocks. It requires a private root-owned `.sysvoid` directory and validates ownership, modes, regular-file type, link count, and the checksummed timestamp. Discard must flush successfully before the new timestamp is published by a journaled staging-file rename. An interruption can repeat a safe discard but cannot record success before discard completes. Reopening an already configured clean journal avoids unnecessary writes.

The caller must be privileged and supply trusted UTC. The storage coordinator now throttles hourly idle checks, and the scheduler invokes it when no tasks remain runnable. A production clock and long-running desktop event loop are still broader kernel integration work. Userspace maintenance calls require UID zero. The NVMe development self-test exercises the policy and checks that an immediate second call is skipped. Failure tests cover metadata and timestamp events plus sampled interruptions during discard, under writeback and write-through device models. These do not qualify physical SSD power-loss behavior.

### Reproducible development tools

On an x86-64 Linux development host with curl, make, a C compiler, dpkg-deb, and uv:

```sh
python scripts/bootstrap_tests.py
source .test-tools/env.sh
uv run --no-project python scripts/check_storage.py "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" --qemu "$SYSVOID_QEMU"
```

The bootstrap keeps pinned Rust, Python, QEMU/OVMF, and e2fsprogs under the ignored `.test-tools` directory, without changing system packages. Versions follow the repository's Rust/Python pins and the bootstrap's explicit QEMU/e2fsprogs package pins. Reusing these tools keeps environment restarts from repeating downloads. Downloads and builds have separate logs in that directory.

### Current format limits

Mutations support multiple block groups, sparse-superblock backup layouts, multiple descriptor-table blocks, and lazy block/inode bitmap initialization. They require 4 KiB blocks, 256-byte Linux inodes, 64-byte descriptors, group-local metadata without flex_bg/meta_bg, linear directories, and extent trees with inline roots or one external index level. External trees can contain four checksummed leaves of 340 extents each; deeper trees remain unsupported. Writes accept at most 4 KiB per transaction; a caller can stream a larger file using successive committed chunks. Transactions have twelve home-block slots and fail before disk writes if they cannot fit. External attributes, unwritten extents, indexed directories, deeper extent trees, and replacement of an existing directory remain unsupported. The normal preview ISO does not enable this write-test feature.

## NVMe TRIM plan

1. Expose discard as a namespace capability only when Identify reports support for Dataset Management. Read the controller's advertised range limits, translate filesystem extents into namespace LBAs, and split batches to fit those limits. Use the [NVMe NVM Command Set specification](https://nvmexpress.org/specification/nvm-command-set-specification/) as the command reference.
2. Add explicit write-ordering and flush semantics to the block layer, then implement ext4 allocation updates and journal replay. Discard candidates must come from committed free space after journal recovery.
3. Start with an on-demand trim command, then add periodic batching. Revalidate candidate ranges against the allocator and hold them out of allocation while a request is in flight. If a command times out, hold those ranges until the outstanding operation is resolved or the controller has been quiesced.
4. Verify on disposable QEMU images that only committed, free partition ranges reach the device. Test unsupported drives, range splitting, races with allocation, journal recovery, and unchanged adjacent live files. Check the resulting filesystem with `e2fsck`.

### NVMe Deallocate transport test

The opt-in `nvme-trim-self-test` build checks Dataset Management support and reads the NVM command-set Identify limits. It sends Deallocate only for an aligned 4 KiB range in a separately marked QEMU test partition. It verifies the emulated controller identity, GPT partition bounds, test signature, and neighboring guard sectors. The harness enables QEMU discard passthrough and compares the whole backing image against the expected fixture. This comparison depends on the emulated backend's result for this fixture.

```sh
cargo build --release --locked --offline --features nvme-trim-self-test --target-dir target/nvme-trim-self-test
uv run --no-project python scripts/smoke_boot.py /path/to/OVMF_CODE_4M.fd /path/to/OVMF_VARS_4M.fd \
    --image target/nvme-trim-self-test/x86_64-unknown-uefi/release/sysvoid.efi --expect-nvme-trim
```

Use `--expect-nvme-trim-guard` to verify a missing signature blocks the command and preserves the entire image. The `nvme-trim-split-self-test` build, paired with `--expect-nvme-trim-split`, imposes a two-sector test limit and verifies that four commands cover the same range.

### ext4 allocation-aware discard test

The opt-in `ext4-trim-self-test` build takes a single candidate from a marked QEMU fixture. It requires a clean ext4 superblock, validates the group descriptor and block bitmap checksums, and checks the candidate's allocation bit before issuing NVMe Deallocate. The test harness independently confirms with `debugfs` that the positive candidate is free, then checks the entire disk image, runs `e2fsck -fn`, and extracts the live file to verify its contents.

```sh
cargo build --release --locked --offline --features ext4-trim-self-test --target-dir target/ext4-trim-self-test
uv run --no-project python scripts/smoke_boot.py /path/to/OVMF_CODE_4M.fd /path/to/OVMF_VARS_4M.fd \
    --image target/ext4-trim-self-test/x86_64-unknown-uefi/release/sysvoid.efi --expect-ext4-trim
```

Use `--expect-ext4-trim-allocated`, `--expect-ext4-trim-checksum`, and `--expect-ext4-trim-dirty` with the same build. These cases verify refusal to discard an allocated block, a block selected from a damaged bitmap, and a volume pending journal recovery. The harness verifies that each rejected case preserves the entire fixture.

The test runs against an offline, disposable filesystem with a single candidate. The shared mutation backend also scans checksummed free-space bitmaps under its exclusive allocator borrow and refuses further operations after an uncertain discard. The persistent weekly policy is described below; invoking it from the production clock/event loop and physical SSD validation remain pending. The live ISO sends no discard commands.

## Storage regression command

Run every hosted suite sequentially with `uv run --no-project python scripts/check_storage_host.py`. Add `--quick` for normal operation and corruption guards without exhaustive interruption loops. Repeat `--suite` to select `mutations`, `groups`, `extents`, `orphans`, `sparse`, `maintenance`, `access`, `buffers`, `handles`, `file_calls`, or `storage_ready`. The full runs can take substantial time because each injected interruption is independently checked by e2fsprogs. All inputs are disposable regular image files.

Run the read, overwrite, journal checkpoint, and discard cases together using the pinned Python interpreter. The command creates disposable disk images and exits immediately if a case fails.

```sh
uv run --no-project python scripts/check_storage.py /path/to/OVMF_CODE_4M.fd /path/to/OVMF_VARS_4M.fd --qemu qemu-system-x86_64
```

The suite also builds the interrupt image and runs the journal retirement test across two QEMU boots. Use `--case ext4-journal-retire` to run that case alone, or repeat `--case` to select several cases. The `nvme-ext4-error` case runs all four metadata corruption variants.

## Remaining installed-storage work

The shared API now implements file creation, allocation, growth, deletion, truncation, directory updates, and journaled mutation/recovery for its documented development format. Installed storage still requires deeper extent trees and indexed directories, a stable application ABI and authenticated scheduler identities beyond the tested credential registry, a production clock/event loop for the implemented idle-maintenance hook, and installer formatting. The block driver still needs physical-device discovery and qualification, timeout recovery, and torn-sector power-loss tests. General foreign-journal replay with revocation records remains unsupported; this writer checkpoints every transaction before reusing its log and does not generate revokes. These limits prevent treating the development storage layer as a finished installed-OS filesystem.


## Offline GPU installer catalog

Every preview ISO now packages NVIDIA, AMD and Intel development profiles on both the ISO filesystem and embedded EFI System Partition. They are metadata only, not executable drivers or firmware. Normal boot inventories display adapters read-only and reports every matching vendor, including hybrid graphics. A missing or incomplete inventory never enables a driver. The planned graphical installer can consume the same `InstallPlan` without network access; the disk-writing OS installer is not yet implemented. Until a native driver is qualified, firmware GOP is the only production preview display fallback (when supported). Linux or Windows binary drivers cannot be loaded as native sysVoid drivers. The vendor references in the profiles are documentation, not download or installation actions. Future executable packages require exact-device qualification, compatible ABI, reviewed redistribution rights and authenticated payloads before activation.
