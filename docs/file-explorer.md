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

The toolbar or F/N/M/C/X opens a dialog for a new empty file, new folder, rename,
copy or move. Recycle (D) moves the selection to the Recycle Bin immediately.
Names are one printable ASCII component, up to 255 bytes, with
no slash, backslash, dot/dot-dot component or edge spaces. Full selected names
appear in the dialog even when a listing row clips them. Enter or Confirm
submits; Escape or Cancel discards the dialog. Creation uses mode 0600 for files
and 0700 for directories, owned by the live account. Existing destination names
are always refused, including rename targets.

Rename stays in the current directory. Copy streams regular files, including
binary files, into the selected destination with a fixed 4096-byte data buffer.
There is no 64 KiB Explorer size cap. File size and free space remain subject to
the underlying filesystem. Copy and Move use a home-confined destination-folder
picker. Recursive folder copies and whole-folder moves are supported within this filesystem;
cross-filesystem transfers are not implemented.
Individual-file copies read the first chunk before creating staging; folder
copies preflight the complete tree first. Unreadable sources therefore leave no
artifact. Subsequent chunks pass through the authenticated access gate into
private .sysvoid-copy.part staging: a mode-0600 file or mode-0700 folder tree. After all journaled writes are
durable, staging is atomically renamed to the requested destination. The final name is never published
with partial contents. A power loss or write failure may leave the staging file;
a subsequent copy refuses to overwrite it. The user can inspect, rename or
explicitly delete it before retrying. The staging name is reserved for copy and
cannot itself be a copy source or destination.

## Recycle Bin

Recycle (D) immediately moves the selected file or whole folder into the signed-in
account's private Recycle Bin. It does not ask the user to type a word or unlink
the payload. Bin (B) opens it; select an item and choose Restore (R) to return it
to its original location. Existing destination names are never overwritten. If
the original parent no longer exists, the item stays in the bin with a missing
location status. Each account has its own bin, persistent across process restart,
reboot and journal recovery. There is no automatic expiration or purge.

Within the bin, Delete Forever (D) opens a Delete Forever / Cancel dialog.
Confirmation is a click or Enter, with no text entry. Escape cancels. Full original
relative paths appear in that dialog; listings show a clipped original-location
column to distinguish equal filenames from different folders. Permanent removal
handles whole subtrees. Each confirmation removes at most 1024 nodes within the
filesystem's path/depth limits. If a limit or permission blocks completion, the
remaining subtree stays in the bin; the operation does not claim success. A
confirmed permanent purge can make partial progress and cannot be undone.

Implementation: hidden .recycle under the private home is mode 0700. Up to 256
unique containers hold a mode-0600 versioned original-path record and an item.
The record is durable before the atomic source-to-item rename. Restore renames
the item back before removing bookkeeping. A loss before or after the decisive
rename may leave an unfinished container; the bin displays it for explicit
cleanup. Zero-length unpublished metadata is never treated as a payload record.
Records are untrusted: ownership/mode, schema, length, home boundary, path
components and allowed container children are checked. Recycle refuses an
unsupported original path before writing bookkeeping. The reserved .recycle name
is unavailable to general explorer creation/rename. Ordinary browsing hides the
internal directory; the Bin view exposes only user-facing items.

The filesystem's normal parent permissions determine move/remove authority;
unreadability of a file does not itself prohibit a move from a writable parent.
All operations remain confined to the signed-in home. A namespace change while
a confirmation is open cancels it and refreshes the listing before any mutation.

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
adds USB file/folder creation, copy, rename, recycling, restoration, canceled
permanent removal and confirmed permanent removal under two account identities
across reboot. Use --recycle as an alias for that complete workflow.

The recycle-specific hosted check is:

    python scripts/check_recycle.py --quick

It checks same-name/different-parent restores, overwrite refusal, nonempty-folder
restoration and permanent purge, canceled/stale confirmations, incomplete
bookkeeping, forged paths and independent account isolation. Its quick mode
samples 32 write/flush interruptions across recycle/restore and cached/write-through
media, comparing native recovery with an independent e2fsck oracle. Each payload
must survive exactly once, intact, in its original location or its bin. Omit
--quick to inject every event. The complete hosted suite includes all explorer
and recycle checks.

Qualification on 2026-12-04 passed 34 shared Rust tests, all 15 hosted suites,
the 32 sampled recycle/restore interruptions, read-only image preservation,
original-location and forged-record checks, bounded-purge exhaustion, both
USB-driven native account boots, independent filesystem checks and build checks.

## Large file copy qualification

    python scripts/check_large_copy.py --quick

This runs the exact authenticated explorer against a real 100,000,123-byte binary
on a disposable 512 MiB filesystem. An independent SHA-256 checks the complete
copy and unchanged source. Interruption checks cover the middle of that large
copy and final-name publication, comparing native journal recovery to e2fsck.
A 128 MiB fixture exhausts available unprivileged space: the final name must remain
absent and the private staging file must be a correct source prefix. The existing
small-copy interruption suite still samples cached and write-through media.

The --stream-copy native UI harness adds a real 65,537-byte USB-driven copy over
native NVMe, independently comparing every resulting byte after shutdown. This
crosses the previous cap without requiring a large native fixture.

## Copy progress and cancellation

Copies remain foreground trusted-service operations with exclusive filesystem
access. A modal screen displays copied/total bytes, a percentage and a progress
bar. Escape or the Cancel button requests cancellation. The native keyboard and
mouse are polled between durable 4096-byte chunks, so the pointer and controls
continue working; other file actions wait for the foreground operation. Repaints
update the bar and numbers at most ten times a second during normal transfer,
plus initial, first-data, final and cancelling states, instead of repainting the
whole framebuffer for every chunk. A device command already in flight must
finish or fail before cancellation can be processed.

Cancellation before staging performs no writes. Later cancellation removes only
the private staging file while the authority still holds the exclusive mount.
It also works after all bytes were written but before final-name publication.
The original is unchanged, the final name is absent and successful cancellation
leaves no partial file. Cleanup shows a cancelling state. A cleanup I/O failure or
controller/input error propagates and poisons the authority for recovery; an
uncertain failure does not trigger a blind rollback or claim successful cancel.
Automatic partial-copy resumption and cross-filesystem transfers remain
subsequent work.

    python scripts/check_copy_control.py --quick

Hosted checks exercise monotonic progress, exact final-page length, cancellation
before data, after the first chunk, in the middle and at final publication for
two local identities. They also exercise control-input failure and sampled
write/flush failures during cancellation and cleanup, comparing recovery to an
independent e2fsck oracle. The --copy-cancel native harness extends --stream-copy
with a 4 MiB source and both Escape and actual USB mouse Cancel clicks. It checks
that both cancelled destinations and staging are absent after shutdown and that
the entire original source remains byte-for-byte unchanged.

Progress/cancellation qualification passed 35 shared Rust tests, the four focused
Explorer/Recycle Bin/copy-control suites, both native USB account boots, keyboard
and mouse cancellation on the 4 MiB source, the 100 MB transfer and disk-full
checks, large-copy interruption recovery, and ten interrupted cancellation/cleanup
cases across cached and write-through media. Build and formatting checks pass.

## Destination-folder picker and moves

Copy To (C) and Move (X) retain the selected source while a modal picker browses
only destination directories beneath that account's home. Clicking a folder opens
it. Home and Up stay within the account boundary; Previous/Next page through
12 subfolders at a time. Symlinks, non-directory entries and reserved Recycle Bin
paths are not offered. Printable ASCII folder names and existing path/depth
bounds apply. No filesystem path or UID is editable. Blank name keeps the source
name; an optional new basename supports copy/rename in one operation.

Keyboard: Tab switches between name and folder focus, arrows select a folder,
Enter opens it while folder focus is active, and Home/Page Up/Page Down navigate
the picker. Tab back to the name field and Enter submits. The Copy Here / Move
Here mouse buttons always submit regardless of keyboard focus. Escape cancels
without changing either location. A denied destination restores the prior
folder listing and reports denial. A namespace change cancels the whole stale
dialog before a source can be copied or moved.

Copy keeps 4096-byte streaming, progress and cancellation, with staging in the
chosen destination directory. Completed bytes are published only by the final
atomic rename. Successful cancellation removes destination staging; source data
is unchanged. Existing destination names are refused.

Move handles regular files and qualified directory trees within this one filesystem. It uses one
journaled rename, preserving file bytes, owner, mode and size without a copy or
unlink sequence. Permission checks apply to both parents; a read-only mount,
collision or same-path destination leaves the source in place. It cannot move
files outside the account home. Directory transfers additionally qualify every
nested source and resulting destination path before performing mutations.

    python scripts/check_cross_folder.py --quick

The focused hosted check covers both identities, default and new basenames,
pagination, denied folders and parent permissions, read-only byte preservation,
collisions, same-path refusal, stale confirmations and destination-side cancel
cleanup. Its quick mode samples 24 interrupted copy/move operations across cached
and write-through media, comparing native recovery with e2fsck. Each interrupted
move must leave exactly one intact instance at the old or new path. The
--cross-folder native harness extends --copy-cancel with actual USB selection of
Documents and Downloads, a file copy, an atomic move, and independent byte checks
after shutdown.

Cross-folder qualification passed 36 shared Rust tests, the focused copy/move
suite with 24 sampled interruptions, read-only byte preservation, copy/progress
regressions and the complete native USB workflow across two account boots.
Native checks independently verify the new Documents copy and Downloads move
and the absence of the moved original after shutdown.

## Whole-folder transfer qualification

Folder Copy To and Move use the same destination picker as files. Preflight walks
the complete source tree, checks all resulting final and staging paths against
the existing 1024-byte/16-component filesystem limits, and rejects self/descendant
destinations. Copies check read access to every file before creating staging.
Both operations require read/search access to directories for qualification.
Symlinks and special entry types are refused. Preflight is cancellable and makes
no writes. File sizes remain subject to the underlying writer; the Explorer has
no small-file or item-count cap. Byte/item totals use checked arithmetic.

Folder copies build a complete private mode-0700 staging tree in the destination
parent, streaming one file at a time through a fixed 4096-byte data buffer. Files
are created mode 0600 under the signed-in identity. Empty files and directories
are preserved; hard-linked files become independent copies. Sparse data is
materialized, and extended metadata is not cloned. Only the final journaled
rename publishes the finished tree. No source node is removed or changed.
A failure leaves private staging for recovery and explicit cleanup; it does not
publish a partial folder or blindly roll back uncertain I/O.

Explicit cancellation after successful I/O removes the staged subtree in
postorder, with depth and cleanup work bounded by the preflight result. Progress
shows a scanning phase, copied byte and item counts, and a cancelling phase.
The percentage combines byte work with per-item work so empty trees still
advance. Directory traversal uses fixed-size depth/cursor state rather than a
manifest that grows with file count. Cleanup continues polling input for pointer
movement but cannot itself be cancelled midway; an input/device or filesystem
error stops it and poisons the authority for recovery.

Folder moves retain a single atomic rename after qualification, preserving the
whole tree and its metadata. There is no copy/delete sequence. Deepening or
lengthening a path past the filesystem profile is refused before the move.
Existing destinations are never merged or replaced.

    python scripts/check_tree_transfers.py --quick

The hosted suite checks two identities, empty nodes, nested binary bytes,
permissions, cycles, destination depth overflow, collisions, monotonic progress,
and cancellation during scanning, after mkdir, during file data and at final
publication. It independently verifies a complete tree copy containing a 4 MiB
binary. Its quick mode samples 36 interrupted copy/move/cancellation cases across
cached and write-through media, comparing native recovery to e2fsck. An interrupted
move must retain exactly one complete tree at the old or new path. Incomplete
copy staging may contain only original directory names and correct file prefixes.

The --folder-transfers native harness extends --cross-folder with successful
small nested-folder copies/moves, empty-directory checks, and cancellation of a
folder containing a 4 MiB binary through actual USB input. Add --large-folder to
copy a tree containing a 4 MiB + 123 byte binary to Documents and move the
original to Downloads. Whole-file content in both trees is independently checked
after shutdown. The original 60-second completion deadline remains the default;
--transfer-timeout permits diagnostic observations without changing that default.

A prior full large-tree run exceeded that deadline. Investigation showed repeated
sector-sized metadata reads rather than a stalled transfer. Native page reads and
a bounded 16-page read cache reduced the measured full-copy wall time to 8.939
seconds under QEMU TCG. The uncached diagnostic run reached roughly half the
bytes after 165 seconds and did not complete within 180 seconds. These emulator
observations qualify this fixture's completion, not physical-hardware throughput.
See [read performance and cache invariants](storage-read-performance.md).

The read-cache qualification passed 43 shared Rust tests, all 19 quick hosted
storage suites (including the 100 MB streaming copy and 36 interrupted folder
transfer/cleanup cases), three native storage cases, and the native USB workflow
across two account boots. Native verification includes the complete large tree,
small transfers, cancellation, moves, outside-partition preservation and e2fsck.
