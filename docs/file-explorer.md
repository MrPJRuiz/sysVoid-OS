# Read-only File Explorer prototype

The authenticated desktop opens a home-folder browser using the signed-in
account's filesystem credentials. It is currently a trusted kernel graphics
service, not a separate ring-3 explorer application. The normal ISO remains a
read-only boot preview; writable account fixtures use only the explicitly marked
disposable QEMU NVMe test partition.

## Behavior

Home, Up, Previous, Next and Close support keyboard and USB mouse input. Arrows
select rows; Enter opens; Page Up/Down change pages; R refreshes; Escape closes.
Navigation cannot ascend above the private home. Directory listings retain disk
order with 16 entries per page. Names preserve ASCII case; the display clips long
names while navigation retains the complete bounded name.

Regular ASCII text files have a read-only preview of up to 4096 bytes, 120 columns
and 24 lines. The viewport does not scroll. Binary and non-ASCII text previews
are refused. There is no editing, creation, renaming, copying or deletion yet.
Symlinks and special files are not followed.

## Authority and bounds

The account authority's new with_access operation derives credentials from a live
session and lends only the existing user access gate. Cached explorer state is
bound to its original UID and cleared if used with another identity. Every read
passes permission checks; ordinary denied/missing entries return a safe status.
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

The native harness is scripts/check_account_ui.py with --explorer and the same
image/firmware arguments documented for the desktop session tests. The complete
hosted storage suite includes the explorer checks.
