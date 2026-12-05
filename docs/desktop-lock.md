# Manual desktop lock

The development desktop can be locked through the launcher, the taskbar Lock
button or F2. The F2 shortcut also closes idle Explorer, password-settings and
administration views before locking. Those views are discarded, including typed
secrets; unlocking returns to the desktop rather than reopening the dialog.
The desktop's diagnostic-completion state and monotonically increasing task IDs
remain intact.

Locking validates and revokes the active account capability, removes it from the
frontend and paints a full lock screen. No live desktop session capability is
retained while locked. The lock form holds only the original username/UID and a
bounded password buffer. Its rendering view receives a public name, field length,
focus and status; it cannot receive password bytes.

Unlock requires password authentication bound to the original numeric identity.
The authority checks both username and UID before minting a fresh capability,
using the same Argon2id implementation, secure workspace, constant-time hash
comparison, disabled-account checks and monotonic throttle as ordinary login.
The old capability stays invalid. A removed username recreated under a new UID
cannot unlock the old desktop, even if its new password is known. Changed
passwords take effect immediately; disabled accounts cannot unlock.

While locked, every input event goes to the lock form before desktop, Explorer,
settings, launcher or test-exit dispatch. Escape clears the password and stays
locked. F1, F2, F10 and unrelated click targets cannot resume the desktop.
Wrong-password and throttled attempts clear secret bytes and remain locked.
Unexpected authority, input or I/O errors enter the existing unavailable/recovery
path. Explicit Sign Out discards the retained desktop state and returns to the
normal local-account picker; it does not reuse or log out a revoked token.

New password input accepts printable ASCII and is limited to the existing
128-byte bound. Tab/Shift+Tab select password, Unlock and Sign Out; Enter activates
the selected action. Mouse targets match the rendered controls. Password arrays
are zeroized on failure, Escape, sign-out and drop. Lock/unlock changes only
in-memory leases, counters and UI state; it writes no account record or lock
password file. The shared authority API retains other independent sessions for
the same identity; this action revokes the current desktop capability only.

## Scope

This is a manual UI/session lock for the current foreground prototype. It provides
neither automatic idle locking, disk encryption, suspend/hibernate protection nor
physical-memory protection. Foreground hashing, diagnostic batches and filesystem
transfers remain synchronous. The shortcut is handled between foreground
operations; it does not interrupt hashing or a transfer's progress/cleanup loop.
A future asynchronous process manager must coordinate running applications,
handles and background work when locking. It must not treat this synchronous UI
implementation as a general process-freezing mechanism.

Normal preview images retain their read-only boot path. The interactive build
still requires the named, marked disposable QEMU volume; physical hardware input,
installation and release security qualification remain separate milestones.

## Verification

```sh
source .test-tools/env.sh
cargo test --release --locked --offline --manifest-path tools/storage-check/Cargo.toml --target x86_64-unknown-linux-gnu
uv run --no-project python scripts/check_accounts.py --quick
uv run --no-project python scripts/check_account_ui.py "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" --qemu "$SYSVOID_QEMU" --lock-session
```

Hosted account checks retain an old token after revocation and verify denial of
credentials, access gates and task registries. Correct password unlock produces
a new usable capability; wrong password, wrong UID, another account, disabled
account, recreated username and obsolete password fail. More than sixteen
lock/unlock cycles verify lease reclamation without exhausting session slots.
Repeated failed unlocks exercise throttling and backward-clock rejection. A
read-only mount test compares all disk bytes before and after lock/unlock.

The native harness drives actual USB input with PS/2 disabled across two local
users and account boots. It locks from a secret-bearing settings form, attempts
desktop/launcher/test-exit bypass inputs, rejects a wrong password, and unlocks.
It repeats through the launcher and F2 from Explorer, launches task IDs 5/6 after
unlock, then locks through the taskbar and signs out from the lock screen.
Selected framebuffer pixels check that old desktop cards are cleared. Independent
e2fsck, outside-partition hashes and private-home listings check filesystem
consistency, mutation scope and diagnostic task cleanup. Test passwords must not
appear in serial logs or account records.

Qualification on December 5, 2026 passed 61 shared Rust tests, 57 hosted account
lifecycle/isolation/recovery cases, and the native four-cycle lock/unlock/sign-out
workflow for both local users across reboot. Default, all-feature, USB UI,
desktop-preview and account-preview build checks and formatting checks pass;
feature-specific unused-code warnings remain in some development configurations.
