# Desktop application fault recovery

Desktop session builds now enable the shared user-fault recovery gate.
When a diagnostic task faults, its peer can finish, task handles are released,
and paired user frame allocations are reclaimed. The authenticated desktop
stays open and displays “Session check stopped unexpectedly” with a clickable
Continue button. Files, Settings and the application menu remain available.
The notice does not imply that unfinished user work was saved or rolled back.

`run_session_report` returns a count of terminated contexts separately from
kernel/storage errors. The older `run_session` interface retains its unit result
for existing probes. Desktop launch still requires exactly two task cleanups
and no remaining handles before showing a recovery notice. A storage, session
or cleanup failure propagates as an error and retains the existing fail-closed
behavior. Normal diagnostic completion retains its successful-completion message.
Task IDs advance across launches, including failed launches.

## Native qualification

```sh
source .test-tools/env.sh
uv run --no-project python scripts/check_account_ui.py \
  "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" --qemu "$SYSVOID_QEMU" \
  --desktop-recovery
```

The test patches only the disposable boot-volume copy of our original session
probe. Task 1 deliberately writes to its RX code after unlinking an open private
file; task 2 completes normally. QMP keyboard/mouse input creates an account,
authenticates, launches the failing diagnostic twice with fresh task IDs,
clicks Continue and opens/closes Files between launches. It signs out, validates
the filesystem with `e2fsck -fn`, checks for leftover session files and repeats
after reboot under another account. Captures record the actual rendered notice.
The ordinary desktop and unexpected-exit tests remain separate regressions.

Ring-3 page faults, invalid instructions and divide errors in active contexts
are contained. The graphical test above uses a page fault; native PE and file
service tests separately qualify the other two exception classes. Other CPU
exception classes and kernel faults remain fatal. The supported application is still our
original diagnostic ELF; this does not enable arbitrary EXE launching or Windows
APIs. There is no automatic restart, saved crash history, general process manager
or individual frame reclamation while long-lived peers remain active.
