# Graphical local account administration

Administrators can open Account Settings from the desktop and select Manage
Local Accounts. Standard users retain their own password settings, without the
administration entry. The account authority independently checks every list and
mutation request; hiding the button is not the permission boundary.

The panel lists up to the existing 32-account limit, eight rows per page, with
username, role and enabled state. Up/Down select accounts; Page Up/Down change
the selection by a page. Tab/Shift+Tab select actions, Enter activates them and
Escape returns to settings. Mouse rows select accounts and buttons activate
forms or confirmation dialogs. Controls are available at 1920×1080 and larger.

| Action | Result |
| --- | --- |
| Create account | Validated username, password and confirmation; standard role by default, with an explicit administrator toggle; private mode-0700 home |
| Reset password | New password and confirmation; revokes all existing sessions for the selected identity |
| Enable / disable | Confirmation names the target; changes login availability and revokes that identity's sessions |
| Change role | Confirmation names the target and the requested administrator grant or removal; revokes that identity's sessions |
| Remove account | Confirmation states that login is removed and the home folder is retained |

Confirmation dialogs initially focus Cancel. Enter immediately after opening one
therefore cancels. Creation and reset use explicit Apply buttons and password
confirmation. Form cancellation and policy/mismatch failures clear password
arrays. Switching back to the list or opening a fresh creation form resets the
role to standard. The native keyboard currently accepts printable ASCII; names
use the existing lowercase name policy and new passwords require 15–128
characters. Renderers receive masked password lengths, never secret bytes.

The panel reloads profiles after successful changes, revalidates the selected
UID/name/access state against the current authority list before applying, and
refuses duplicate names and the account limit without publishing anything.
The frontend gives a readable refusal for removal, disabling or demotion of the
last enabled administrator. The service retains its own canonical database
validation for the same rule. UI checks do not replace authority checks.

Administrative operations use the existing account service, password hashing,
entropy source, exclusive mount and atomic private record publication. No second
database or frontend credential source is introduced. Unexpected authority,
entropy, storage or input failures stop the authenticated UI and enter the
existing unavailable/recovery path; success is never shown for uncertain writes.

A successful operation on the acting identity revokes its capability. The UI
discards administration/settings/Explorer state and shows Account updated.
Please sign in again. Other-account updates leave the acting administrator's
session live. Foreground diagnostic tasks have ended before these panels run;
revoking future asynchronous processes needs the eventual process manager.

Removal preserves the old private home and never reuses the numeric UID. Reusing
a removed username creates a distinct identity and a new private home. There is
no UI for transferring or permanently deleting retained homes in this milestone.
There is no online account, network registration or telemetry operation.

## Verification

```sh
source .test-tools/env.sh
cargo test --release --locked --offline --manifest-path tools/storage-check/Cargo.toml --target x86_64-unknown-linux-gnu
uv run --no-project python scripts/check_accounts.py --quick
uv run --no-project python scripts/check_account_ui.py "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" --qemu "$SYSVOID_QEMU" --account-admin
uv run --no-project python scripts/check_account_ui.py "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" --qemu "$SYSVOID_QEMU" --account-settings
```

The administrative harness uses its own lifecycle fixture and cannot combine
with the Explorer/password-settings/abort/disconnect scenarios. It drives actual
USB mouse and keyboard input with the PS/2 controller disabled. Across two boots
it refuses all three last-administrator changes, resets the acting account and
requires fresh login, creates a standard user, refuses a duplicate, resets its
password, disables/enables it, promotes/demotes it, cancels removal, then removes
and recreates it. A native login verifies the fresh UID; standard-user settings
cannot open the administrative panel. Independent fresh authority reads verify
persisted identities, original logins and private retained/new homes. e2fsck and
outside-partition hashes check consistency and mutation scope, and record/serial
checks reject plaintext test passwords.

The hosted panel scenario also creates an administrator through the form's role
toggle, checks session revocation on promotion/demotion/reset/disable, confirms
self-demotion signs out, and denies a standard user's direct panel operation.
Hosted interruption tests exercise the actual panel-to-service reset, disable,
role and removal operations on cached and write-through media. Recovery compares
the exact database bytes to an independent e2fsck oracle and reopens the authority
to validate an old or new canonical state. Quick mode samples interruption points;
it does not exhaust every possible failure time.

The normal preview remains read-only. These opt-in UI builds still require the
named disposable QEMU controller and marked writable partition. Physical-device
installation, a production process/window manager and hardware qualification
remain separate milestones.

Qualification on December 5, 2026 passed 49 shared Rust tests, 54 hosted account
lifecycle/isolation/recovery cases, the native administrative workflow across
two account boots, and the separate native personal-password regression across
two boots. An additional focused hosted check covers explicit administrator
creation through the role toggle and self-demotion. Default, USB UI, all-feature,
desktop-preview and account-preview build checks plus formatting checks pass;
feature-specific unused-code warnings remain in development configurations.
