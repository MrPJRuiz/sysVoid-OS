# Local account settings

The authenticated desktop's Account Settings button opens a password-change
panel. It operates on the signed-in identity; users cannot choose a different
account or change roles through this panel. Both administrators and standard
users may change their own password. Administrators also have a [Manage Local Accounts](account-administration.md)
entry; standard users retain only their own password settings.

The panel accepts current password, new password and confirmation. The native
keyboard currently accepts printable ASCII, with 15–128 characters required for
the new password. Tab and Shift+Tab cycle fields, Apply, Cancel and the administration entry where available. Enter applies
from fields or Apply; Enter on Cancel and Escape return to the desktop. Mouse
clicks focus fields or activate the two buttons. Cancellation makes no account
service call and clears the secret arrays.

Policy and confirmation failures clear all three fields. An incorrect current
password and throttling also clear fields and show an actionable message. The
existing account authority verifies the current Argon2id password hash, applies
its monotonic throttle, generates a fresh salt and atomically replaces the private
account record. No new hash format, password storage path or bypass credential is
introduced. Unknown authority, entropy or I/O failures stop the authenticated UI
and show the existing unavailable/recovery screen.

After a successful commit, the authority revokes every session for that identity
through its password generation. The frontend discards its revoked capability,
settings, Explorer and desktop state and shows “Password changed. Please sign in
again.” It does not call logout with the already-revoked token. Other identities
retain their existing access. Native foreground tasks finish synchronously
before settings can open; revoking future asynchronous processes will require
integration with the eventual process manager.

The renderer receives only field lengths and status, never password bytes.
Secret buffers are fixed at three 128-byte arrays and zeroized on cancellation,
validation/service rejection and drop. The existing password workspace handles
hashing and clearing. Neither serial diagnostics nor account records contain
plaintext passwords. There is no network operation.

## Verification

```sh
source .test-tools/env.sh
cargo test --release --locked --offline --manifest-path tools/storage-check/Cargo.toml --target x86_64-unknown-linux-gnu
uv run --no-project python scripts/check_accounts.py --quick
uv run --no-project python scripts/check_account_ui.py "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" --qemu "$SYSVOID_QEMU" --account-settings
```

The shared Rust tests cover bounded fields, deletion, zeroization, policy and
confirmation failures, focus, click targets and desktop keyboard navigation.
The hosted account suite samples password-change interruption points around
publication on cached and write-through media, comparing
recovery with independent e2fsck. The recovered account database must be exactly
the oracle's old or new record; a fresh service must accept exactly one password.
The successful change also verifies revocation of two same-identity sessions.

The native USB harness opens/cancels settings for the first administrator and a
standard user across two account boots. It rejects mismatched confirmation and
wrong current password, changes the standard user's password, rejects the old
login and accepts the new one. After shutdown, a newly opened hosted authority
independently verifies the persisted new password and the unaffected administrator
login. Independent filesystem checks and outside-partition hashes guard storage
consistency and scope. Test passwords are checked for absence from serial logs
and account records. The unchanged preview and physical-disk restrictions apply:
only the named controller and marked disposable QEMU volume are writable.

Graphical creation, role changes, enable/disable, account removal and password
reset are now available through the separate [administration panel](account-administration.md),
with independent authority checks and confirmation for access changes.

Qualification on December 5, 2026 passed 46 shared Rust tests, 29 hosted account
lifecycle/recovery cases, and the native USB password-settings workflow across
two account boots. Default, all-feature, desktop-preview and account-preview
build checks and formatting checks pass; feature-specific unused-code warnings
remain in some development builds.

The separate native large-folder regression also passed across two account boots,
including Explorer actions, Recycle Bin, moves and cancellation; its full tree
copy completed in 9.587 seconds under QEMU TCG. This is an emulator observation,
not a physical-hardware performance guarantee.
