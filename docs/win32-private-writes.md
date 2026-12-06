# Private Windows file writes

The win32-write-self-test feature extends the guarded disposable NVMe/ext4 C-drive test. It adds original Kernel32 exports WriteFile and CreateDirectoryW and a limited CREATE_NEW branch of CreateFileW. The previous read-only in-memory file bridge passed run 47657169346. The new persistent drive and write gates both require native qualification.

The existing read path remains unchanged. Only the two explicitly write-enabled original PE tasks (0x4701 and 0x4702) may create directories and files under their respective win32/users/user1/ and win32/users/user2/ prefixes. Their directories are owned by distinct non-root fixture credentials and mode 0700. No system directory or other user's directory can be created through this path. Raw native file calls remain blocked in the PE tasks.

CreateFileW accepts GENERIC_READ|GENERIC_WRITE, share mode zero, CREATE_NEW, null security and template, and normal attributes. It never opens or truncates an existing target in this mode. A trusted kernel-only native service method preflights descriptor capacity, creates mode-0600 files and opens the file under one exclusive credential session. If opening fails after creation, removal is attempted; I/O failure can prevent rollback. This is not a crash-atomic combined create/open operation. Read-only OPEN_EXISTING remains available; other creation dispositions and sharing arbitration are unsupported. CreateDirectoryW accepts null security and creates a private mode-0700 directory.

WriteFile is synchronous, supports at most 4096 bytes per call, requires a valid owned handle and checked readable source and disjoint writable byte-count pointer, and refuses non-null OVERLAPPED. Native handle access rights prevent writes through read-only handles. Invalid pointers are rejected before mutation. Most backend errors still map to a generic Win32 error; full error translation, quotas, concurrent sharing, file replacement, delete, seek and installation are future work.

The write probe attempts system and cross-user directory creation, creates a private directory and exclusive file, rejects a bad write pointer, writes its own process ID, rejects a duplicate CREATE_NEW, reopens for reading, rejects writing through the read-only handle, verifies contents and EOF, and leaves an open handle for scheduler cleanup. The storage test checks call counts, ownership, permissions and contents after flush and read-only remount, and verifies rejected directories are absent. Host-side e2fsck and debugfs check persisted contents; the existing guard verifies no sectors outside the root partition change.

Build and test (original PE fixtures and standalone ELF must be built first):

```sh
cargo build --release --locked --offline --features win32-write-self-test --target-dir target/win32-write-native
python3 scripts/smoke_boot.py "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" --qemu "$SYSVOID_QEMU" --image target/win32-write-native/x86_64-unknown-uefi/release/sysvoid.efi --expect-win32-write
```

No user-selected executables or real user disks are enabled. The feature is experimental until CI and the pinned emulator suite pass. No merge to main is implied.
