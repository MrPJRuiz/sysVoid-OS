# Persistent C-drive experiment

The initial read-only file bridge passed native QEMU CI run 47657169346. The win32-disk-self-test feature adds an experimental persistent backing tree on the project's disposable, explicitly guarded NVMe/ext4 fixture. It does not enable Windows apps to modify a user's actual disk.

The trusted kernel provisioning pass creates the following canonical lowercase names beneath win32/:
- windows/system32
- program files
- programdata
- users
- temp
- readme.txt (root-owned read-only-to-guests sample content)

Directories are root-owned mode 0755 and the file is root-owned mode 0644. Provisioning requires a fresh fixture; a pre-existing tree is rejected instead of overwritten. The existing controller serial, GPT scratch partition and scratch-content write guards are retained. The volume is flushed and reopened read-only before guest execution. The two guest tasks run with distinct non-root test credentials, not authenticated desktop accounts. These are test identities rather than a production login integration.

The same native PE fixture first runs against the deterministic service, then against the existing credential-bound ext4 file service backed by NVMe. Kernel32 CreateFileW, ReadFile and CloseHandle use task-owned file handles. Direct native file syscalls are denied to the restricted PE tasks, so the translated C-drive namespace cannot be bypassed through the raw file-call interface. Path translation accepts internal ASCII spaces for Program Files but rejects leading/trailing spaces and dot aliases. This is not full Windows filename semantics.

The test requires native successful open/read/close counts, automatic cleanup, independent file cursors, no cross-task handle use, unchanged scratch sectors and read-only mount enforcement. The controller is quiesced before continuing the ordinary ELF regression. Host-side smoke checks e2fsck, the unchanged original SYSVOID.TXT, unchanged sectors outside the root partition, persisted readme bytes and directory metadata. The fixture currently runs both isolated sessions with the same fixed IDs; their services and descriptor tables are separate.

```sh
source .test-tools/env.sh
uv run --no-project python scripts/check_pe.py
cargo build --release --locked --offline --features win32-disk-self-test --target-dir target/win32-disk-native
cargo build --release --locked --offline --manifest-path apps/boot-check/Cargo.toml --target x86_64-unknown-none --target-dir target
uv run --no-project python scripts/smoke_boot.py "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" --qemu "$SYSVOID_QEMU" --image target/win32-disk-native/x86_64-unknown-uefi/release/sysvoid.efi --expect-win32-disk
```

CI uses supplemental runner QEMU/OVMF and e2fsprogs. Native qualification is pending; no persistent guest write or create API, real account-backed drive provisioning, general launcher, or arbitrary EXE support is claimed. The system directories are placeholders rather than an installed runtime. The pinned emulator suite remains a merge prerequisite.
