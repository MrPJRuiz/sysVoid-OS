# File Explorer prototype

The authenticated desktop opens a home-folder browser using the signed-in
account's filesystem credentials. It is currently a trusted kernel graphics
service, not a separate ring-3 explorer application. The normal ISO remains a
read-only boot preview; writable account fixtures use only the explicitly marked
disposable QEMU NVMe test partition.

## Behavior

Home, Up, Previous, Next, Open and Close support keyboard and USB mouse input.
A click or arrow key selects a row; Open or Enter opens it. Page Up/Down change
pages; R refreshes; Escape closes the browser.
Navigation cannot ascend above the private home. Directory listings retain disk
order with 16 entries per page. Names preserve ASCII case; the display clips long
names while navigation retains the complete bounded name.

Regular ASCII text files have a read-only preview of up to 4096 bytes, 120 columns
and 24 lines. The viewport does not scroll. Binary and non-ASCII text previews
are refused. Symlinks and special files are not followed. Text editing is not
implemented.

## File operations

The toolbar or F/N/M/C/D opens a dialog for a new empty file, new folder, rename,
copy or delete. Names are one printable ASCII component, up to 255 bytes, with
no slash, backslash, dot/dot-dot component or edge spaces. Full selected names
appear in the dialog even when a listing row clips them. Enter or Confirm
submits; Escape or Cancel discards the dialog. Creation uses mode 0600 for files
and 0700 for directories, owned by the live account. Existing destination names
are always refused, including rename targets.

Rename stays in the current directory. Copy handles regular files up to 64 KiB,
including binary files, into the current directory; recursive/cross-folder copy
is not implemented. It first reads the complete source, writes private mode-0600
.sysvoid-copy.part in 4096-byte journaled chunks, then atomically renames that
staging file to the requested destination. The final name is never published
with partial contents. A power loss or write failure may leave the staging file;
a subsequent copy refuses to overwrite it. The user can inspect, rename or
explicitly delete it before retrying. The staging name is reserved for copy and
cannot itself be a copy source or destination.

Deletion is permanent, has no trash or undo, and requires typing exactly DELETE
in addition to confirming. Only files and empty directories can be removed.
The filesystem's normal parent permissions determine rename/delete authority;
unreadability of a file does not itself prohibit removal from a writable parent.
All operations remain confined to the signed-in home. A namespace change while
a dialog is open cancels it and refreshes the listing before any mutation.

## Authority and bounds

The account authority's new with_access operation derives credentials from a live
session and lends only the existing user access gate. Cached explorer state is
bound to its original UID and cleared if used with another identity. Every read
passes permission checks. Ordinary denied/missing entries, existing targets,
nonempty folders and read-only refusals return a safe status.
Other filesystem errors propagate and poison the authority instead of continuing
with uncertain state. Logout drops the browser; preview buffers are zeroized.

Paths are bounded to 1024 bytes and 16 components. Page history has 1024 cookies,
enough for the current filesystem directory profile. Namespace epoch changes
refresh the list before a cached row can open. No file handles are retained and
browsing issues no filesystem writes.

## Verification

On 2026-12-04 the native USB workflow passed with PS/2 disabled: empty home,
guest login after reboot, folder navigation, multiple directory pages, text
previews, permission denial, binary refusal and close/sign-out. Independent
filesystem checks passed and bytes outside the test partition were unchanged.

Hosted tests cover private account isolation, cached-owner mismatch, stale names,
denied and binary previews, pagination, home confinement, and byte-for-byte disk
preservation on both writable and read-only backends. The shared Rust tests
include case-preserving font and explorer failure cleanup.

Run the focused hosted check with the pinned Python environment:

    python scripts/check_explorer.py --quick

The mutation and staged-copy recovery check is:

    python scripts/check_explorer_operations.py --quick

The quick run samples 20 power-loss points across cached and write-through media;
omit --quick to test every event. The independent e2fsck replay oracle must agree
with native recovery. Sources remain unchanged and final copies are absent or
byte-for-byte complete. Filesystem errors poison the authority; failed writes
never report success or attempt an uncertain rollback.

The native harness is scripts/check_account_ui.py with --explorer-operations and
the same image/firmware arguments documented for the desktop session tests. It
adds USB file/folder creation, copy, rename, incorrect delete confirmation,
cancellation and confirmed deletion under two account identities across reboot.
Qualification on 2026-12-04 passed both native boots, all 14 hosted suites,
33 shared Rust tests, the 20 sampled copy interruptions, and the preview/build
checks. The complete hosted storage suite includes both explorer checks.
