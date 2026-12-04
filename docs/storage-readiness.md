# Storage prerequisite for user accounts

The supported development storage target is ready for implementing the account system. This is a completion gate for the account work, not a claim that arbitrary physical SSDs or every ext4 feature are production-qualified.

## Completed guarantees

| Requirement | Implementation and evidence |
| --- | --- |
| Persistent file/directory operations | Journaled create, mkdir, read/write, truncate, remove/rmdir, rename, links, metadata and ownership; independently checked with e2fsprogs |
| Application access | Ring-3 calls 10–26, checked user buffers, trusted task credentials, opaque handles and task-exit cleanup |
| Directory enumeration | Bounded, initialized records, continuation cookies and mount namespace epochs; stale cursors fail without changing the output buffer |
| Private account storage | Idempotent root-owned layout, strict modes/types/attributes/link checks, a versioned readiness marker, verification on writable or read-only mounts |
| Atomic records | Private staging, bounded complete writes and final journaled rename; the active record remains old or new after interruption |
| System allocation reserve | Unprivileged allocations preserve at least 64 blocks and 8 inodes, and honor a larger ext4 reserved-block count; root account updates and home creation are tested after application exhaustion |
| Capacity/error behavior | Full-volume and inode exhaustion preserve the previous active record and allow retry after capacity is restored |
| Recovery | Journal replay, restartable orphan cleanup and open-unlinked inode lifetime; native/host crash oracles |
| Maintenance | Allocator-aware discard, persistent weekly eligibility, hourly idle-check throttle, backward-clock handling, unsupported/read-only skips and scheduler idle integration |
| Account isolation | Search/read/write checks, owner/group rules, sticky directories and rejection of unsupported alternate access controls |

No account, password, administrator, or authenticated login is created by this storage setup. The guest identities remain test fixtures. The readiness marker says that storage is provisioned; it must never be interpreted as an account database or as proof that first-user setup has finished.

## On-disk layout

| Path | Owner/group | Mode | Purpose |
| --- | --- | --- | --- |
| `system` | 0/0 | 0755 | System-owned parent |
| `system/accounts` | 0/0 | 0700 | Private account-service records |
| `system/accounts/storage-ready` | 0/0 | 0600 | Storage format/version marker |
| `home` | 0/0 | 0755 | Parent for future per-user homes |
| `tmp` | 0/0 | 01777 | Shared temporary namespace with sticky protection |
| `.sysvoid` | 0/0 | 0700 | Private maintenance state |

`storage_setup::prepare` creates missing objects, validates existing ones, and refuses suspicious ownership, permissions, types, attributes, invalid directory-link counts or multiple links to regular records. It does not silently repair or overwrite a questionable account store. A failed first setup may leave a safe partial layout; recovery and retry finish it. Repeating completed setup performs no writes.

`prepare_home` provisions numeric `home/<uid>` directories with mode 0700 and the requested non-root UID/GID. It preserves existing matching homes, rejects conflicting ownership, and resumes an interrupted empty root-owned staging directory safely. It never adopts a nonempty root-owned directory or creates an authenticated identity.

Unprivileged credential-aware namespace and handle writes enforce the allocation reserve at every new block/inode allocation. Trusted root operations can consume that reserve; it is an availability margin, not a per-user quota or a guarantee against an administrator filling the disk. Existing allocated blocks remain writable at the reserve boundary.

`verify` validates the complete layout without writes. `replace_private` publishes a named record of at most 64 KiB through a protected `.account-update` staging file. `read_private` validates the store and record, reads into bounded scratch storage, then copies only a complete successful result to the caller. Reserved names, path escapes, oversized records, unsafe destinations and unsafe staging objects are refused. Record bytes are opaque; account schema, password hashing, authentication and semantic update serialization belong to the account service.

## Maintenance integration

The scheduler calls the file service's idle hook after runnable tasks finish and before task frames are reclaimed. Its maintenance coordinator verifies the layout and checks persisted TRIM eligibility. RAM state limits checks to at most hourly during a continuous service lifetime; the on-disk success timestamp limits discard to weekly, including after restart. A backward clock skips the attempt. Busy and read-only states do not issue discard.

The kernel supplies time and idle state. The development tests use a fixed trusted epoch and exercise the clock-update interface; a production RTC/time source and long-running desktop event loop are broader kernel/service integration work. User arguments cannot set the maintenance clock, and unprivileged maintenance requests are rejected. The maintenance service preserves allocated account-record blocks.

## Verification gate

```sh
source .test-tools/env.sh
uv run --no-project python scripts/check_storage_host.py --quick
uv run --no-project python scripts/check_storage_ready.py
uv run --no-project python scripts/check_storage.py "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" --qemu "$SYSVOID_QEMU"
```

The readiness suite injects interruption at every logical write, persistence, and flush event under both writeback and write-through models. It verifies setup retry, old-or-new active records against independent e2fsck recovery, read-only preservation, permission/tamper guards, the 64 KiB/empty-record boundaries, capacity exhaustion/retry, and retained record data across TRIM. Native tests exercise creation/enumeration/ownership and the provisioned private store through the actual NVMe path under cooperative and timer-preempted scheduling.

The completed gate on 2026-12-04 passed all 11 hosted quick suites, 1,923 account-storage cases, 1,458 full handle/recovery cases, and all 50 native storage boot cases. The reserve checks additionally exercise handle-based allocation refusal and successful overwrite of existing blocks. Default and all-feature Rust checks and formatting pass; the hosted quick suites run with the pinned Python 3.15.2 interpreter.

## Deployment and compatibility work kept separate

The current driver still deliberately restricts writes to the named disposable QEMU controller and marked partition. Physical-device discovery/qualification, 4Kn support, controller timeout recovery, IOMMU integration and torn-sector power-loss qualification are not complete. Installer partitioning/formatting, disk encryption, signed boot/updates and deployment policy remain later installation/security milestones.

Use the documented development ext4 profile: 4 KiB blocks, 256-byte inodes, 64-byte descriptors, group-local metadata, metadata checksums, linear directories and inline/one-level initialized extent trees. Deeper/indexed trees, indexed directories, unwritten extents, symlinks, ACL/security-label interpretation and arbitrary foreign-journal revocation are not supported. These are compatibility limits of the selected profile, not missing prerequisites for the small private account store. Do not enable this development writer on arbitrary existing user disks.

The [local account authority](local-accounts.md) now uses these APIs for versioned identities, password verification, first-administrator setup, private homes and authentication sessions. The [graphical sign-in prototype](graphical-sign-in.md) now exercises the account authority. The [desktop session prototype](desktop-sessions.md) now launches and tears down authenticated diagnostic tasks. General desktop and production hardware integration remain subsequent work.
