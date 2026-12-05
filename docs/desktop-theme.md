# Modern desktop theme

The 2026-12-05 approved design is implemented in the native shell: ivory Files
window, charcoal text, teal selection and buttons, gold folders, sysVoid OS mascot
wallpaper, rounded panels and a dark bottom taskbar. This is the framebuffer UI
in the running OS, rather than a screenshot used as a replacement application.
The separate mascot boot splash remains unchanged. Setup and sign-in now use
the same neutral panels, smooth text and rounded controls as the desktop.

## Controls

- Applications opens the local app catalog, with a searchable list, Lock and
  Sign out. Files and Settings have labelled taskbar buttons. The bin icon opens
  the account's Recycle Bin. These taskbar targets also work while Files, account settings or account
  administration is open, and while the launcher is open. Switching closes the
  current foreground window and clears unfinished names/passwords. The taskbar
  cannot switch applications while the session is locked.
- Files has a private-home sidebar with Documents, Downloads, Pictures, Videos,
  Music and Projects. Missing standard directories are provisioned as mode 0700
  through the signed-in user's access capability when Files first opens. Existing
  names are preserved. Read-only browsing does not provision directories.
- Home uses a three-column icon grid when its contents fit six tiles. Larger
  directories and subfolders use a compact list with the existing 16-item paging.
  Click an item to select it and Open to open it. Up returns to its parent.
  Previous and Next page through the directory listing; these are not history.
- New file, New folder, Rename, Copy to, Move to, Move to bin, Restore and Delete
  forever invoke the existing bounded storage operations. Operation sheets and
  transfer progress use the neutral palette and clickable confirmation/cancel.
  Ordinary deletion moves items to the private bin without a typed phrase.
- The clock reads the firmware's local civil time before ExitBootServices, then
  advances using the calibrated monotonic UI clock. Date rollover includes leap
  years. Unavailable/invalid firmware time displays placeholders. There is no
  internet time access or timezone settings yet. QEMU firmware may report UTC.
  The foreground UI repaints the taskbar once per second while idle; synchronous
  hashing or copying can defer repaints until its normal progress/input boundary.

The display remains a minimum 1920x1080 firmware framebuffer. Fixed window
geometry, foreground applications, ASCII font coverage and lack of native GPU
acceleration remain preview limits. There are no pretend browser, network,
minimize/maximize or installed-app controls. The window close button works.
Keyboard access remains available without displaying shortcut instructions in
the desktop or Files views.

## Assets and validation

`src/ui.rs` shares the palette, rounded panels, embedded Inter 4.1 glyph masks,
icons and wallpaper. `assets/ui/README.md` documents assets, format and rebuild.
Inter is licensed under SIL OFL 1.1; its notice ships in VM bundle LICENSES.
The runtime does not load a font library, add a network dependency or allocate
for text rendering. The boot QOI decoder also decodes the desktop wallpaper.

```sh
cargo test --manifest-path tools/storage-check/Cargo.toml \
  --target x86_64-unknown-linux-gnu --locked --offline
uv run --no-project python scripts/check_desktop_theme.py
uv run --no-project python scripts/check_account_ui.py CODE VARS \
  --qemu /path/to/qemu-system-x86_64 --folder-transfers
uv run --no-project python scripts/build_desktop_vm.py --output target/modern-vm
uv run --no-project python scripts/check_desktop_vm.py target/modern-vm CODE VARS \
  --qemu /path/to/qemu-system-x86_64
```

The hosted theme check verifies private folder ownership, repeat provisioning,
wrong-account rejection and byte-preserving read-only behavior. Native checks
exercise the actual USB pointer/keyboard, private folders, file operations and
persistent accounts; filesystem checks use independent e2fsck/debugfs. Runtime
captures from the VM, rather than concept renders, demonstrate the result.

## Settings window

Password settings share the ivory/teal desktop theme and proportional Inter
font, with rounded password fields, readable validation messages, clickable
Change password/Cancel controls and a close button. A local-account card shows
the signed-in name and role. Only administrators see Manage local accounts.
The Settings taskbar indicator remains active while settings/administration is
open. The backdrop is painted on window entry rather than on each keystroke.
Renderers receive password lengths only; the existing account authority still
validates password policy, throttling and current-password verification.

Account management uses the same neutral panels, smooth text and rounded
controls. Account lists retain selection, role and enabled/disabled status,
with clickable Previous/Next pagination. Create/reset forms, role changes,
disable/enable and removal continue through the existing account authority
and confirmation checks. Password text never crosses the renderer boundary.

## Setup and sign-in

First-user setup, sign-in and the paged enabled-account chooser use the shared
ivory/teal theme with readable validation messages and clickable Create account,
Sign in, Previous and Next controls. The form and pointer coordinates remain
consistent with the existing native input workflow. Only password lengths reach
the renderer, and choosing an account clears the old password before sign-in.
The first account still becomes administrator through the existing authority.
The UI needs no online account or network sign-in. Lock-screen revocation and
its separate renderer are unchanged by this setup/sign-in milestone.
