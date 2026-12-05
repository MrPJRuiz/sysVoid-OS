# Authenticated desktop sessions

The development graphical sign-in can now open a keyboard-operated desktop and
launch an external ring-3 application under the authenticated user's filesystem
credentials. The approved mascot, black/purple/lime palette and minimum 1080p
framebuffer are retained.

The desktop contains **Session diagnostics**, an installed developer application,
and a [File Explorer](file-explorer.md), currently a trusted kernel UI
service. Tab or arrows select a card; Enter launches it. Mouse clicks also launch
cards in the USB build. Escape cancels an explorer dialog, closes the explorer, or signs out from the desktop.
Diagnostics can run repeatedly after completion. The taskbar now opens a [searchable local application launcher](application-launcher.md), also available through F1, for the three implemented desktop entries. A complete window manager,
browser, application installer and general process manager remain future work.

## Authentication and task ownership

A live account session remains in the authority while `with_tasks` derives a
bounded task credential registry and lends the mount to the scheduler. The two
current scheduler slots run two instances of the diagnostic ELF under the same
signed-in identity. Administrator accounts still give applications ordinary
nonzero UIDs. No user-supplied field selects filesystem credentials.

The desktop reserves monotonically increasing nonzero task IDs before each
launch; it does not reset them at logout/login. The scheduler validates the pair
before constructing page tables. Task identity call 27 returns a bounded,
initialized UID/GID/umask record from that trusted registry. Applications cannot
use it to change identity. Authentication tokens remain private to the kernel.

## Real application checks

`apps/session-check` is an original no_std x86-64 ELF. It obtains its UID through
call 27, constructs `home/<uid>/session-1.tmp` or `session-2.tmp`, creates a private
file, verifies inode ownership/mode, writes and reads back task-specific bytes,
and verifies that `system/accounts/users.db` cannot be opened. It unlinks its
file, closes its handle, yields and exits. The launcher reports completion only
when the expected task exits, syscall coverage and handle cleanup all succeed.
It never displays a success state merely because a program was started.

The scheduler closes handles on every returned task exit, including an unexpected
status. Successful batches finish task teardown before returning to the desktop.
A temporary frame used to verify reclaimed page tables is itself reclaimed, so
repeated launches do not consume one additional frame each time. The UI's password
workspace remains reserved while tasks allocate separate frames. Its owner clears
all password work blocks on drop. Only a successful final UI teardown rewinds the
outer checkpoint; uncertain failures retain task frames until the kernel halts.

A failed task poisons the account-service operation, clears secret state and
shows the unavailable screen. It does not return to a usable authenticated
desktop or claim a completed check. The NVMe controller is quiesced; remaining
mount-owned handles are released before stopping. Native failure tests interrupt
the app after unlink but before close, then independently check the filesystem.

Foreground launches are currently synchronous. Input received during the finite
diagnostic batch is handled after it finishes; sign-out therefore occurs after
these tasks end and their descriptors close. Arbitrary long-running applications,
interactive app windows, cancellation and background process policy require the
future event-loop/process manager. The optional [native USB input build](native-usb-input.md) now provides keyboard and pointer operation in QEMU. Broader input compatibility and physical-disk installation remain separate work.

## Verification and preview

```sh
source .test-tools/env.sh
uv run --no-project python scripts/check_account_ui.py \
  "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" --qemu "$SYSVOID_QEMU" --desktop
uv run --no-project python scripts/check_account_ui.py \
  "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" --qemu "$SYSVOID_QEMU" --desktop-abort
cargo build --release --locked --offline --features desktop-session-preview \
  --target-dir target/desktop-session-preview
cargo build --release --locked --offline --manifest-path apps/session-check/Cargo.toml \
  --target x86_64-unknown-none --target-dir target
```

The harness installs the correct diagnostic ELF in the development boot volume,
uses actual emulated keyboard presses and hardware entropy, launches twice under
UID 1000, logs out, then repeats under UID 1001 after reboot. It checks task IDs
3/4 on the repeated launch, independent e2fsck results, absent temporary files,
no plaintext passwords in records/serial output and unchanged sectors outside
the root partition. A separate negative boot verifies abort cleanup.

Normal preview images keep their existing boot path. These optional images still
require the named, marked disposable QEMU NVMe fixture; an ISO alone supplies no
installed account volume or physical-device write support.

Qualification on 2026-12-04 passed three native desktop boots (first-user login,
a second user's persisted login, and aborted-task cleanup), four existing native
account/file-call regressions, 18 shared Rust tests and all 12 hosted quick suites.
Default, all-feature, sign-in preview and desktop preview checks pass without
warnings. Repeated diagnostic launches leave no temporary files behind.

## Account settings

The desktop now offers a third keyboard/mouse entry for [local account settings](account-settings.md). It changes the signed-in identity's password through the existing authority, clears entered secrets and requires a fresh sign-in after success. Explorer and diagnostic application entry points retain their original pointer targets. Administrators can also open the [graphical account manager](account-administration.md) from settings.

## Manual lock

The desktop supports [manual locking](desktop-lock.md) from F2, the taskbar or launcher. Lock revokes the current capability, clears private views and requires a fresh identity-bound password login before the desktop can resume. This currently runs between synchronous foreground operations.
