# Local account authority

The account-service backend is implemented and exercised through native NVMe and
ring-3 file access. This milestone supplies the local identity authority and
first-user setup API. The [graphical setup/login prototype](graphical-sign-in.md) now exercises keyboard
input and persistent sign-in in QEMU. The [desktop session prototype](desktop-sessions.md) now launches authenticated diagnostic tasks. General desktop orchestration and production hardware input remain subsequent integration work. Normal preview images
still contain no configured accounts and do not mount the development writer.

## Persistent identities and first-user setup

`accounts::Service::open` exclusively borrows a verified storage mount. A missing
`users.db` means setup is needed; a malformed or inaccessible database is an
error and never silently resets setup. `setup` accepts one initial administrator,
assigns UID/GID 1000, provisions `home/1000` with mode 0700 and atomically publishes
the account record. Repeated setup is refused. There is no default password,
pre-created administrator, network registration, telemetry or online dependency.

The authority supports up to 32 accounts, administrator-authorized creation,
listing, password reset, enable/disable, administrator changes and removal.
Authenticated users can change their own password after proving the old one.
The [desktop lock](desktop-lock.md) revokes its current capability and uses
identity-bound password authentication to mint a fresh capability on unlock.
The [graphical administrator panel](account-administration.md) now exposes these
management operations through the authenticated desktop settings.
The unauthenticated [local sign-in picker](local-sign-in-picker.md) receives only
enabled username labels, without roles, UIDs, salts, hashes or session data.
The service refuses removal, disabling or demotion of the last enabled
administrator. An administrator retains an ordinary nonzero filesystem identity;
administrator status authorizes account-service operations rather than granting
filesystem root access to applications.

Usernames are 1–32 lowercase ASCII letters/digits/underscore/hyphen, beginning
with a letter. `root`, `system` and `nobody` are reserved. Password creation
accepts 15 or more Unicode scalar values, at most 128 UTF-8 bytes, with no NUL.
Passwords are not trimmed or normalized. The eventual setup form must confirm
password entry and explain this policy. This is not a claim of full NIST policy
compliance or a substitute for a common-password blocklist.

IDs increase monotonically and are never reused after deletion. Primary GID is
equal to UID; supplementary group management is not part of this database format.
Deleting an account preserves its home for explicit later data-management policy.
The account record is published only after its private home is ready. Interrupted
setup/creation can leave an unreferenced private home; retry reuses its matching
ownership safely. A questionable home is refused rather than overwritten.

## Passwords and entropy

The shared no_std implementation uses RustCrypto Argon2 0.6.0 with Argon2id v1.3,
64 MiB, three passes, four lanes, a unique random 16-byte salt and a 32-byte
verifier. The profile is fixed by the database version, avoiding attacker-selected
memory/time costs. Comparisons use subtle 2.6.1; password copies, candidate
verifiers and all hash workspace blocks are cleared with zeroize 1.9.2.
Callers remain responsible for clearing their original input and UI buffers.

Sources: [RustCrypto API](https://docs.rs/argon2/0.6.0/argon2/struct.Argon2.html),
[RFC 9106 parameter guidance](https://www.rfc-editor.org/rfc/rfc9106.html#section-4).
The latest stable releases were checked on 2026-12-04. Cargo locks the transitive
dependencies. The small, documented [UEFI platform patch](../vendor/argon2/SYSVOID-PATCH.md)
keeps upstream's scalar path on the soft-float kernel target; it changes no
hashing algorithm or parameters. Hosted targets retain upstream AVX2 dispatch.
The wrapper matches an independent argon2-cffi/libargon2 known answer.

The authority requires a trusted `Entropy` implementation. The kernel includes
a bounded RDSEED provider that checks CPU support, carry, zero/all-one words and
consecutive repetition. It fails closed when the source is absent or exhausted;
there is no clock/counter/random-looking fallback. A firmware/platform entropy
alternative is needed for machines without RDSEED before enabling installed
account setup there. The hosted adapter uses `/dev/urandom`. The opt-in native
fixture deliberately uses deterministic test entropy and synthetic passwords;
that fixture is not a deployed account-creation path.

The 64 MiB work area belongs to the caller and never lives on the 1 MiB kernel
stack. The native fixture obtains exclusive contiguous conventional frames,
clears them before/after use and reclaims only those frames before scheduling.
A trusted kernel/service must serialize calls and protect this workspace.

## Authentication and sessions

Successful password verification mints one of 16 opaque, instance-scoped session
capabilities. Each token binds its serial to a 128-bit keyed BLAKE2s proof,
using an instance secret that never leaves the authority and is cleared on drop.
One session token cannot be changed into another user's token by guessing a serial.
Tokens are neither user IDs nor on-disk credentials. Reopening the
service changes its random instance identity and invalidates old tokens. Logout,
password replacement, account deletion and access changes invalidate the affected
sessions. Public profiles contain names/IDs/flags, never salts or verifiers.

`credentials` derives non-root filesystem credentials from a live authenticated
session, with umask 077. `with_tasks` validates live capabilities and distinct
nonzero task IDs, derives the complete bounded credential registry, and lends
the mount to the scheduler while retaining the authority and its sessions. A
failed scheduler operation requires service recovery/reopen. The native account boot proves the flow from setup to
password verification to two distinct task identities and actual ring-3 storage
access. The optional desktop build wires task launch and teardown to the live graphical account session for its diagnostic application. General application lifecycle policy remains subsequent work. Revoking an authentication capability does not magically terminate an
already running task or revoke a copied kernel credential/previously opened
file descriptor; the future session manager must apply its logout/termination
policy explicitly.

Unknown users, disabled users and wrong passwords return the same login error
and run the same configured password hash (within the bounded input limit).
After five failures the instance delays attempts for 30 seconds, increasing up
to 15 minutes. Trusted monotonic time is required; backward time is refused.
This global in-memory throttle resets on service restart and can cause local
login denial of service. It is not protection against offline cracking of a
stolen disk. Disk encryption remains separate work.

## Storage and recovery

`system/accounts/users.db` is a root-owned 0600, single-link private record.
`SVACCT01` identifies a strict little-endian format: a 32-byte header, followed
by 1–32 fixed 128-byte records. Header fields are count, next UID and revision;
records contain UID/GID, flags, bounded zero-padded name, credential generation,
salt and verifier. Reserved bytes must be zero. Invalid sizes, duplicated
identities/names/salts, invalid generations/flags, or no enabled administrator
fail closed. This record is not encrypted or cryptographically authenticated;
root/disk tampering is outside its trust boundary.

Updates clone the current table, validate it, replace the complete private
record through the journaled staging/rename API, then publish RAM state. An
uncertain storage result poisons the service: no further authentication or
credential extraction is allowed until recovery and reopen. Read-only mounts
can authenticate existing users but cannot publish changes. The filesystem's
reserved blocks/inodes protect room for account updates against ordinary
application exhaustion.

## Validation

```sh
source .test-tools/env.sh
cargo fetch --locked
cargo fetch --locked --manifest-path tools/storage-check/Cargo.toml
cargo test --release --locked --offline --manifest-path tools/storage-check/Cargo.toml \
  --target x86_64-unknown-linux-gnu accounts::tests
uv run --no-project python scripts/check_accounts.py --quick
uv run --no-project python scripts/check_accounts.py
uv run --no-project python scripts/check_storage_host.py --quick
uv run --no-project python scripts/check_storage.py "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" \
  --qemu "$SYSVOID_QEMU" --case file-syscalls-accounts
```

The hosted lifecycle covers first-user setup, duplicate/reserved inputs,
authorization, private homes, password changes, disable/re-enable, logout,
instance invalidation, retained homes/non-reused IDs, last-administrator
protection, rate limiting and reboot-style reload. Format/entropy/password tests
and an independent hash answer run as Rust tests. The account recovery suite
injects storage failure under writeback and write-through models; the full mode
visits every I/O/persistence/flush event. Recovery is compared byte-for-byte
with independent e2fsck replay before setup retry or login.

Physical NVMe support, installer formatting, production clock/session orchestration,
and signed boot are subject to the existing development-storage limits.

Qualification on 2026-12-04 passed 12 hosted quick suites, all 1,267 account
recovery/lifecycle/schema cases, five Rust account/cryptography tests, and three
native account boot cases (cooperative, timer-preempted and aborted-task cleanup).
Default/all-feature builds and formatting checks pass without warnings.
