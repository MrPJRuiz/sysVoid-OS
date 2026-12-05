# Interactive desktop VM bundle

The desktop is now packaged as an actual interactive UEFI ISO, a fresh guarded
virtual disk and a standalone runner. This replaces the need to manually stage a
writable FAT directory and scratch disk for an interactive session. It uses the
usb-input-preview feature, so the self-test F10 exit is disabled. The normal
read-only boot preview is still a separate build.

The bundle contains desktop.iso, nvme-seed.raw, run_vm.py, README.md,
manifest.json, SHA256SUMS, SOURCE.txt and dependency notices under LICENSES.
No default account, password, mutable VM state, QEMU executable or firmware is
included. The disk is the existing marked QEMU development fixture: a 70 MiB
image with a 32 MiB ext4 root, not a physical installer or general disk formatter.

## Build and run

Use the existing pinned test-tool bootstrap, then prepare the ISO packagers:

```sh
source .test-tools/env.sh
uv run --no-project python scripts/bootstrap_iso_tools.py
export PATH="$SYSVOID_TEST_TOOLS/iso/bin:$PATH"
uv run --no-project python scripts/build_desktop_vm.py
```

The additional bootstrap builds mtools 4.0.50 and GNU xorriso 1.5.8.pl02 under
.test-tools/iso with pinned source checksums. It does not change system packages.
Release references: [GNU mtools announcement](https://lists.gnu.org/archive/html/info-mtools/2026-10/msg00002.html)
and [GNU xorriso](https://www.gnu.org/software/xorriso/). The builder requires
Python 3.15.2 and records actual compiler/packager versions, the Cargo lockfile
hash, the origin/main reference and a digest of kernel/application source inputs.
The reference is provenance context, not a claim that a mutable checkout is clean.
Media timestamps and filesystem identifiers mean byte-identical rebuilds are not
promised. Checksums detect corruption; this is not a signed release.

Choose --output with a new directory for another build. An existing destination,
including an existing blank directory, is refused before compilation. The builder
stages everything privately and publishes the directory only after verification.
It does not reset any existing VM disk or account state.

From the resulting bundle directory:

```sh
python run_vm.py --verify-only
python run_vm.py --code /path/to/OVMF_CODE_4M.fd --vars /path/to/OVMF_VARS_4M.fd
```

The qualified runtime is QEMU 11.1.4 with matching x86-64 OVMF images from EDK II
stable202611, Secure Boot disabled. Python and those external tools must already
be installed. --qemu supplies a non-PATH executable. The default uses QEMU's
available graphical display; --display gtk, sdl or cocoa selects an installed
frontend, and none is reserved for headless testing. Only x86-64 Linux hosts were
validated. Other hosts and frontends require qualification.

First boot runs graphical administrator setup. Subsequent boots show local login.
Desktop applications, account administration, files, Recycle Bin, launcher and
manual lock are the same implementations exercised by the focused test suites.
There is no browser, general app installer or accelerated native GPU driver.

## Persistent state and file boundaries

The runner copies the blank seed and pristine variable template into a separate
state directory, defaulting to bundle/state. --state selects another directory.
It binds that directory to the original ISO, seed and firmware hashes. Reusing
an unknown or mismatched directory is refused rather than overwritten. A fresh
state directory creates a fresh VM; the immutable seed stays account-free.

Startup checks every manifest member, its checksum and path containment. It
refuses symlinked bundle members, redirected/hard-linked state files, changed disk
geometry/guard bytes and truncated firmware variables. Spaces in paths work;
commas are refused because of QEMU's drive-option grammar. The constructed QEMU
argv attaches only the read-only ISO/code, mutable variable copy and guarded
file-backed NVMe disk. It provides no host shared folder, physical disk or network
device. Guest networking is disabled with -nic none. The existing kernel named-
controller and marked-partition guards remain unchanged.

An exclusive vm.lock prevents concurrent use of the state. Normal exit removes
it. Interrupting the runner first terminates and reaps QEMU, then releases the
lock. A host crash can leave a stale marker; remove it manually only after
confirming no VM is running. Finish writes and sign out before closing the VM.
Closing the VM is emulator termination, not a guest shutdown/suspend feature.
The state folder contains the user's persisted files and account records; it
is not part of the distributable blank bundle.

## Validation

```sh
uv run --no-project python scripts/check_vm_runner.py
uv run --no-project python scripts/check_desktop_vm.py \
  target/sysVoid-OS-desktop-vm "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" --qemu "$SYSVOID_QEMU"
```

Eight focused checks cover checksum/path validation, state binding, symlink and
hard-link refusal, guard preservation, networkless argv and SIGINT/SIGTERM child
cleanup. The native test invokes the included standalone runner and boots the
actual CD ISO, not a writable FAT staging directory. It performs setup, creates
private files and a second account, launches the native diagnostic ELF, locks and
unlocks, signs out, and proves that F10 cannot halt the interactive image.

After stopping the VM it independently checks ext4 with e2fsck, reads file owners
and modes through debugfs, verifies unchanged outside-root bytes and checks
password absence from records/logs. A second boot reuses the same state and signs
in the other local user. Interrupting that runner must stop QEMU and release disk
ownership; a third boot proves the state can reopen. Account records and private
files must survive all three boots, while the original bundle remains unchanged.
The test also refuses a corrupt ISO, ambiguous paths, unknown state and concurrent
launches. Test credentials and populated state are confined to temporary files.

The existing read-only ISO packager/smoke test remains a required regression
because build_iso is shared. Physical installation, signed boot, a production
shutdown path and native hardware qualification remain future milestones.

Qualification on December 5, 2026 passed eight focused runner checks (including
SIGINT/SIGTERM child cleanup), two complete interactive-ISO workflows and a third
restart after runner interruption. Independent ext4 checks, file ownership/modes,
account-record equality and outside-root preservation passed. The original
read-only ISO smoke test also passed. The distributable ZIP was extracted to a
fresh directory and every manifest member verified; it contains no populated
VM state.

The [modern desktop theme](desktop-theme.md) replaces the old desktop cards with the approved ivory/teal Files window and bottom taskbar. Bundles include Inter font notices, standard private folders, and a firmware-local clock.
