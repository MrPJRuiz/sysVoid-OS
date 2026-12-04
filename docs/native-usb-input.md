# Native USB keyboard and pointer prototype

The development kernel now runs direct-attached USB boot keyboards and mice
through its own xHCI driver after ExitBootServices. The optional USB build does
not call firmware input services and does not initialize the i8042 adapter.
QEMU verification explicitly disables the PS/2 controller (`i8042=off`).

The graphical forms accept mouse clicks to focus fields and submit, and the
desktop accepts clicks to launch its diagnostic app and sign out. Relative mouse
movement drives a clipped cursor whose saved background is restored before
moving or repainting. Held buttons do not repeatedly activate a target. Keyboard
focus, confirmation, password masking and authenticated task credentials continue
to use the existing account and desktop logic.

## Current specification references

Checked on 2026-12-04:

- Intel's [current xHCI specifications](https://www.intel.com/content/www/us/en/products/docs/io/universal-serial-bus/universal-serial-bus-specifications.html)
  list both Revision 2.0 and 1.2c, dated October 2025. The implementation was checked
  against [Revision 2.0](https://cdrdv2.intel.com/v1/dl/getContent/868296), including
  its compatible register/ring/context definitions. QEMU currently advertises an
  earlier compatible register revision; this prototype does not claim complete
  Revision 2.0/Gen T, SuperSpeed or physical-controller qualification.
- USB-IF [HID 1.12](https://www.usb.org/sites/default/files/hid1_12.pdf), including
  the boot keyboard/mouse interfaces and SET_PROTOCOL request. No HID report
  descriptor is guessed: an eligible boot interface is required, boot protocol
  is explicitly selected, and rejection stops initialization.

No third-party controller or OS driver code was copied into the kernel. These
references describe the wire/register interface; the Rust implementation is
original. No new runtime package dependency was introduced.

## Handoff, DMA and controller ownership

Firmware discovery records only the explicitly supported QEMU PCI function
`1b36:000d`, class/prog-if `0c0330`, its BAR and segment-zero configuration address.
After handoff the kernel rechecks vendor/device/class and the BAR, restores PCI
memory decoding/bus mastering, and verifies the command bits. This handles the
observed firmware shutdown of PCI access at ExitBootServices. It refuses a moved
BAR, unexpected controller identity or invalid register layout.

The driver requests legacy ownership where applicable, halts/resets the
controller, checks capabilities/page size, and establishes an owned device
context array, command ring, event ring/segment table, control buffers and any
bounded scratchpads. All transfer/ring/context memory consists of exclusively
reserved coherent 4 KiB frames. These frames are allocated before storage,
password-workspace and application checkpoints. They are never recycled while
DMA might continue, including after an uncertain failure.

Command/control requests are synchronous and bounded. Interrupt IN endpoints
have at most one outstanding transfer each. Producer rings use a link TRB and
cycle toggles; event ownership is checked before reading completion fields and
updating the dequeue pointer. Release/acquire ordering accompanies volatile DMA
access. Completion type, pointer, slot, endpoint, result and residual length are
validated. Unexpected or duplicate completions fail closed.

Controller drop requests a halt and reports whether it succeeded; DMA frames
remain reserved in either case. On detected input-device disconnection the UI
operation fails, account/secret state is cleared, the unavailable screen appears,
and both input and storage controllers are quiesced. This is not automatic
hot-plug/reconnect support or a recovery path that resumes an existing session.

## Enumeration and reports

The current profile supports up to two directly attached USB2 low/full/high-speed
boot devices, with one keyboard and one optional mouse. Device descriptors,
configuration lengths, descriptor strides, boot interfaces, interrupt endpoint
addresses/packet sizes and intervals are bounded before contexts are programmed.
The driver addresses slots, adjusts control packet size where needed, configures
interrupt endpoints, selects a USB configuration and explicitly selects boot HID.
Context stride is capability-based; QEMU qualification covers its advertised
context format rather than every physical variant.

Keyboard input handles modifier state, caps lock, new presses/releases, US ASCII,
Tab/Shift-Tab, Enter/Escape, Backspace and Ctrl-U. Rollover/error reports generate
no text; duplicate usages and malformed reports are refused. Unsupported Alt/GUI
combinations do not inject characters into forms. Mouse reports use signed
relative axes and three boot buttons; this UI acts on left-button rising edges.
The bounded event queue never silently overwrites pending input.

This profile does not implement USB hubs/transaction translators, SuperSpeed
input enumeration, USB4/Gen T behavior, arbitrary report-protocol/NKRO/vendor HID,
multiple keyboards, attach/reconnect, wheel gestures, keyboard LED output,
key-repeat/compose/IME, interrupts/power management, IOMMU setup or physical
hardware qualification. The checked polling profile is deliberately narrower
than a production USB stack.

## Verification

```sh
source .test-tools/env.sh
uv run --no-project python scripts/check_account_ui.py \
  "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" --qemu "$SYSVOID_QEMU" --usb
uv run --no-project python scripts/check_account_ui.py \
  "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" --qemu "$SYSVOID_QEMU" --usb-disconnect
uv run --no-project python scripts/check_account_ui.py \
  "$SYSVOID_OVMF_CODE" "$SYSVOID_OVMF_VARS" --qemu "$SYSVOID_QEMU" --usb --desktop-abort
cargo build --release --locked --offline --features usb-input-preview \
  --target-dir target/usb-input-preview
```

The first native test uses USB typing and actual relative USB mouse clicks for
first-user setup, failed confirmation/sign-in, authenticated app launches,
repeated launches and logout, then repeats under a second account after reboot.
It checks activation and controller-stop markers, independent e2fsck results,
no temporary application files, no plaintext test password in records/serial,
and unchanged sectors outside the marked root partition. The other native tests
exercise keyboard detach and an app aborted after unlink but before close.

Shared Rust tests cover descriptor truncation/mutation, usage/modifier mutation,
rollover, signed motion, clipping/click boundaries, saved-pixel restoration and
800 ring publications spanning multiple link/cycle wraps. Existing hosted storage
and non-USB native account/file-call suites remain part of the regression checks.

Normal preview images keep their existing boot behavior. USB-enabled developer
images still require the marked QEMU storage fixture; they are not a physical
machine installer or a promise of universal keyboard/mouse support.

Qualification on 2026-12-04 passed four native USB workflow cases (two normal
account boots, keyboard detach, and aborted desktop-task cleanup), three existing
non-USB native regressions, all 12 hosted quick suites, and 27 shared Rust tests.
Default, desktop-preview, USB-preview and all-feature checks pass without warnings.
The current profile requires 64-bit DMA capability and refuses an unsupported
controller before programming new DMA structures.
