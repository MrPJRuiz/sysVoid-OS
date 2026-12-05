# Local account selection at sign-in

The login screen now shows enabled local usernames as selectable cards alongside
the existing username/password form. Select a card and enter the password, or
continue typing a username manually. There is no automatic login and no online
account. Setup still creates the first administrator through the existing form.

The picker shows eight accounts per page, within the authority's existing
32-account limit. Previous/Next buttons and Page Up/Down browse pages. Up/Down
choose accounts with the keyboard. Choosing an account fills the username,
clears both secret buffers and focuses the password field. Merely selecting a
name never creates a session. Editing the username clears the card highlight;
password entry retains it. The existing generic login failure and monotonic
throttling behavior remain in place.

## Authority and visibility

The account service exposes a deliberately public sign-in label type containing
only a bounded username and its length. It returns enabled names only, clears
unused output slots so old disabled names cannot linger, and rejects undersized
output buffers. It supplies no UID, role, password hash, salt or session data.
Usernames are intentionally visible at this local login screen. The separate
privileged profile list and every management operation still require an
administrator's authenticated capability.

The UI reloads labels on entry to login: initial boot, account creation, normal
sign-out, password change and administrative self-revocation. Removed and disabled
accounts therefore disappear from the next login screen. Enabling an account
makes it visible again. State and selection are bounded and require no allocation.
The account authority remains the authentication decision-maker even if a name
was previously displayed; a stale card cannot bypass current account policy.
The picker does not modify the database or home folders.

## Verification

```sh
source .test-tools/env.sh
cargo test --release --locked --offline --manifest-path tools/storage-check/Cargo.toml --target x86_64-unknown-linux-gnu
uv run --no-project python scripts/check_accounts.py --quick
uv run --no-project python scripts/check_account_ui.py "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" --qemu "$SYSVOID_QEMU" --account-picker
```

The native picker harness uses its own enabled-account fixture. It exercises
first-user setup and login with actual USB input, then provisions a second page
of enabled names and one disabled account through the existing authority before
reboot. It selects across pages, types a password to discard, chooses another
account and authenticates the expected UID. A surviving previous password would
make that login fail. Independent authority checks after shutdown verify the
enabled-name count, disabled-account rejection and persisted guest login.
Filesystem consistency and outside-partition hashes are checked as usual.

Shared tests cover all 32 selection slots, paging bounds, unused row clicks,
invalid coordinates, secret clearing, rejected reserved names and selection's
inability to authenticate. Hosted account checks exercise enabled/disabled and
removed labels, output bounds/clearing, and the continued denial of privileged
profile enumeration to a standard user. The native administration regression
covers label refresh after self-reset and normal sign-out while retaining manual
username entry.

This remains the opt-in development UI on a named, marked disposable QEMU NVMe
volume. The normal read-only preview, physical installation and hardware support
qualification are unchanged. Native input currently supports printable ASCII;
accessibility services and configurable hiding of login names remain future work.

Qualification on December 5, 2026 passed 51 shared Rust tests, 55 hosted account
lifecycle/isolation/recovery cases, the native paged-picker workflow across two
account boots, and a separate native administration replay across two boots.
Default, all-feature, desktop-preview and account-preview build checks and
formatting checks pass; feature-specific unused-code warnings remain in some
development configurations.
