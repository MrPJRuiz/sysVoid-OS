# Local application launcher

The authenticated desktop's Applications taskbar button now opens a working
launcher. F1 opens or closes it from the desktop as well. It lists the three
implemented entries: File Explorer, Account Settings and Session Diagnostics.
The existing desktop cards remain available.

Type to filter application names with a bounded, case-insensitive substring
search. Backspace edits the query and Ctrl+U clears it. Up/Down or Tab/Shift+Tab
move between the current results and the separate Lock and Sign Out controls. Enter opens
the highlighted result. A mouse click activates the corresponding visible item.
No matching results means Enter does nothing until the user explicitly navigates
to Sign Out. A new query always returns focus to application results.

Escape, another F1 press or a click outside the popup dismisses it. The outside
click is consumed; it cannot also launch an underlying desktop card or sign out.
The Lock control opens the [manual desktop lock](desktop-lock.md). Clicking Sign Out invokes the existing account logout path. Every open menu starts
with an empty query, so search state is not retained across launches or users.

The menu routes to the same implementations as the desktop cards. File Explorer
still enters through the live authenticated access capability. Settings still
checks permissions through the account authority. Diagnostics still run a real
ring-3 task pair and report success only after verified exit and cleanup. The
launcher does not supply credentials, change roles, spawn arbitrary executables
or claim support for an unimplemented browser. The app catalog is currently a
fixed compiled table; installation/discovery and a stable application ABI remain
future work.

The popup contains a fixed 32-byte printable ASCII query and three fixed catalog
entries. Rendering/hit testing use the filtered order and enforce the 1080p
minimum. It performs no network, filesystem catalog scan or dynamic allocation.
USB and translated set-1 keyboard decoders map F1 to a dedicated UI event and
suppress held-key repeats for that toggle. F1 is handled on the desktop; Explorer
and account dialogs retain their own input and Escape behavior. This is a
foreground launcher, not a general window/process manager.

## Verification

```sh
source .test-tools/env.sh
cargo test --release --locked --offline --manifest-path tools/storage-check/Cargo.toml --target x86_64-unknown-linux-gnu
uv run --no-project python scripts/check_account_ui.py "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" --qemu "$SYSVOID_QEMU" --launcher
```

The native scenario uses its own session workflow. With PS/2 disabled, actual
USB mouse/keyboard events open the taskbar menu, exercise a no-match query and
Escape, launch Explorer and settings through search, then launch a third
ring-3 diagnostic pair with task IDs 5/6. It verifies outside-click dismissal
without logout and signs out through the menu's pointer button. The workflow
runs for two local users across reboot. Independent e2fsck, private-home listing
and outside-partition hashes check filesystem consistency, task file cleanup and
mutation scope. Test passwords must remain absent from serial output and account
records.

Shared tests cover search bounds and case handling, result dispatch, explicit
sign-out focus, empty-result Enter behavior, filtered hit targets, outside clicks,
minimum display bounds, desktop transitions, and F1 make/release/report edges.
Default, USB UI, all-feature, desktop-preview and account-preview builds remain part of
qualification. Feature-specific unused-code warnings remain in development
configurations.

Normal preview images retain their existing read-only boot path. The opt-in
interactive desktop still requires the named, marked disposable QEMU NVMe
volume; physical installation and hardware qualification are separate work.

Qualification on December 5, 2026 passed 56 shared Rust tests and the complete
native launcher workflow across two local-account boots, including searched
launches, task IDs 5/6, outside-click dismissal and pointer-based sign-out. All
five build configurations listed above and formatting checks pass.
