# Graphical first-user setup and local sign-in

The development kernel now runs keyboard-operated graphical account forms after
ExitBootServices, directly on its GOP framebuffer. These forms call the real
persistent account authority and Argon2id verifier. They are not web pages or
firmware console prompts. The approved mascot, black/purple/lime palette and
1920×1080 minimum are retained.

## Completed flow

A verified store without `users.db` opens first-user setup. It accepts a local
username, password and confirmation; the first account becomes an administrator.
Username/password rules are shared with the authority. Mismatched confirmation
clears both secret fields and creates no account. Successful setup atomically
publishes the account/home and returns to sign-in, requiring password verification.

Existing stores open sign-in directly. The screen accepts any existing local
username, reports generic failed-login/throttle states, and derives credentials
only from successful authentication. Its authenticated screen identifies the
signed-in user; Enter/Escape logs out through the authority and clears the form.
The optional [desktop session build](desktop-sessions.md) connects authentication to a keyboard-operated launcher and ring-3 diagnostic application. The sign-in-only build retains its session-ready screen.
There are no online accounts, network requests or telemetry in this flow.

Tab/Shift-Tab moves focus; Enter submits; Backspace edits; Ctrl-U clears the
focused field; Escape clears secret input or signs out. The current development
keyboard layout is US ASCII. The authority supports UTF-8 passwords, but broader
input layouts, compose/IME are not implemented by the US-layout adapter. The optional [native USB input build](native-usb-input.md) now supplies boot-HID keyboard and mouse input.
The terminal-style font preserves ASCII letter case, including case-sensitive
usernames, filenames and text previews.

## Input and secret handling

The renderer receives a view containing the username, focus, status and secret
lengths, with no password-byte field. Fields are masked; repainting clears old
pixels. Secret buffers are bounded at 128 bytes and cleared using zeroize on
mismatch, unsuccessful sign-in, page transition, logout, Escape and drop.
Backspace/Ctrl-U clear discarded bytes. Equal-length different passwords produce
identical rendered pixels in the shared renderer tests. Input/secret values are
never written to serial diagnostics.

The UI uses the kernel's fail-closed RDSEED provider for instance secrets and
salts. Neither interactive previews nor the graphical VM test use deterministic
entropy. Machines lacking a usable provider receive an unavailable screen rather
than a predictable fallback. This is still subject to physical-platform entropy
qualification; the VM exposes RDSEED with `-cpu max`.

A bounded i8042 initializer and translated set-1 decoder provide keyboard input
for QEMU's development keyboard. Modifiers, caps lock, key releases, extended
prefixes and Pause bytes are handled without exposing raw scan codes to forms.
The driver polls with controller IRQs disabled and bounded setup waits. The optional USB build replaces it with native xHCI boot-HID input and pointer clicks. Neither adapter is a physical-keyboard qualification claim.

The development monotonic clock calibrates TSC with PIT channel 2 and refuses
unavailable/backward timing. It feeds the authority's login throttle; users cannot
set it through form fields. A production platform clock and power-efficient input
service remain separate kernel integration work. The UI currently polls and
reserves its 64 MiB password workspace for its lifetime; it does not implement an
asynchronous compositor or password worker. Large work memory stays off the
kernel stack and is cleared before reclamation.

## Native verification and builds

```sh
source .test-tools/env.sh
uv run --no-project python scripts/check_account_ui.py \
  "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" --qemu "$SYSVOID_QEMU"
```

The harness builds the UI image and creates a marked disposable NVMe fixture.
It sends real QMP key presses through the emulated keyboard, not form-method
calls. It checks confirmation rejection, account creation, wrong-password
rejection, authentication under UID 1000, logout, persisted reload and a second
account's sign-in under UID 1001 after reboot. The second account is provisioned
offline through the same authority to exercise multi-user login and host/kernel
hash interoperability. Every boot is checked with independent e2fsck and a hash
of all sectors outside the root partition. Serial output and stored account
records are checked for plaintext test-password absence.

Verification captures are temporary artifacts in `target/account-ui-captures`.
The `account-ui-self-test` feature permits F10 to finish only after a successful
sign-in and logout. `account-ui-preview` removes that test exit and keeps the
interactive loop running. Both retain the existing driver restriction to the
named QEMU controller and marked scratch partition. An ISO alone supplies neither
an installed account volume nor physical-device write support.

```sh
cargo build --release --locked --offline --features account-ui-preview \
  --target-dir target/account-ui-preview
```

Do not treat this as a physical-machine installer. A graphical installer, broader USB hardware input, disk qualification, and a general desktop process/window manager remain subsequent integration work. The optional desktop build now launches and tears down its diagnostic tasks from a live authenticated session. The
normal preview ISO continues to use its existing read-only boot path.

Qualification on 2026-12-04 passed both native graphical boots (first setup and
persisted multi-user sign-in), 17 shared Rust tests, all 12 hosted quick suites,
and three existing native account/file-call regressions. Default, all-feature,
UI self-test and interactive-preview checks pass without warnings.

## Local account picker

The login screen now offers [enabled local account selection](local-sign-in-picker.md) with bounded paging, mouse/keyboard selection and secret clearing when switching users. Manual username entry remains available. Only public enabled names are listed; account roles and administrative profiles retain their existing authority checks.
