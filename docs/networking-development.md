# Networking: MSI Z890I hardware target

MSI MPG Z890I EDGE TI WIFI: Killer E5000B 5 GbE (RTL8126 family),
Killer BE1750x (Intel BE200 family). Treat PCI IDs 10ec:8126 and
10ec:5000, and 8086:272b/272d, as candidates rather than a proof of
silicon revision. Confirm actual device and subsystem IDs on physical
hardware before enabling any device-specific register access.

References:
- https://www.msi.com/Motherboard/MPG-Z890I-EDGE-TI-WIFI/Specification
- https://cateee.net/lkddb/web-lkddb/R8169.html
- https://man.openbsd.org/OpenBSD-8.0/rge.4
- https://uefi.org/specs/UEFI/2.11/24_Network_Protocols_SNP_PXE_BIS.html

The standard read-only ISO now enumerates PCI class 02 network devices
and emits coarse allowlisted network candidate markers. It does not enable
PCI bus mastering, touch NIC MMIO or send packets. Raw serial output records
vendor/device/class IDs. The host diagnostic bridge emits only candidate names. Raw serial also
records revision, subsystem register and unvalidated BAR register values;
these must not be treated as validated resources or used for MMIO.

An optional firmware-network-probe feature calls UEFI PXE Start, Dhcp (IPv6),
Stop on exactly one firmware-provided PXE instance. It falls back to IPv4 only
if IPv6 is explicitly unsupported or DHCP fails after successful cleanup. It refuses ambiguity,
does not stop a preexisting session, and halts if cleanup fails. Firmware
may not expose PXE, or may expose more than one instance for a single NIC.
Firmware calls can block; this experimental feature is not part of the
published offline ISO. It never fetches or executes a boot image. The lease
is not retained across ExitBootServices, so success is only evidence of
firmware-level DHCP, not a running kernel network connection. DHCPv6 failure
also does not imply IPv6 is unavailable: a network can use SLAAC alone.

Compile separately:
    cargo build --release --locked --offline --no-default-features --features firmware-network-probe --target-dir target/firmware-network

Original allocation-free Ethernet, ARP, IPv4 and UDP wire primitives
are in src/net_wire.rs; hosted tests verify malformed ranges, checksums,
ARP construction and unsupported fragments. This module is not connected
to the kernel yet. No driver or TCP/IP socket service is claimed.

Next: confirm physical PCI subsystem/revision, safe BAR resource discovery,
DMA ownership and IOMMU coordination, RTL8126-specific reset/PHY/firmware
and descriptor rings, frame TX/RX, then ARP/DHCPv4 state machines, IPv6
neighbor discovery, routing, DNS, TCP and authenticated TLS. Wi-Fi firmware
and authentication follow wired qualification. The NVIDIA GPU is not needed
for this networking milestone. Windows drivers and Linux kernel modules
cannot be installed unchanged into this original kernel.

Physical test PC: preserve Windows disk, use only the read-only USB preview
until independent storage and recovery qualification. Internet stays off
by default. No physical hardware or working internet has been qualified.

## IPv6-first policy

Networking is off until explicitly enabled. When enabled, prefer a usable
IPv6 route; use IPv4 when IPv6 is unavailable or a transport attempt fails.
An authentication or certificate failure must not trigger fallback. Both
families require the same trust rules and default-deny inbound access.
The pure policy in src/net_policy.rs is not yet a live socket scheduler.
Production scheduling will need bounded connection attempts and address
selection (RFC 6724 and RFC 8305); no DNS or transport service is active.

src/net_ipv6.rs adds IPv6 base-header parsing, ICMPv6 pseudoheader checksums,
router advertisement validation (RFC 4861), /64 autonomous prefix option
parsing (RFC 4862), solicited-node multicast mapping and mandatory UDP
checksum validation. It rejects unsupported extension headers and fragments.
No router state, SLAAC address assignment, DAD, neighbor cache or DHCPv6
client exists yet. The wire module is tested separately, not a running stack.

The normal USB image remains offline and read-only. The feature-gated firmware
probe is compiled separately and is not packaged as a qualified physical
network boot image. Firmware PXE is not a native Realtek driver.

## Native Ethernet descriptor planning and IPv6 discovery

The firmware PCI inventory now reports the exact segment/bus/device/function
for network endpoints with compile-time UEFI ABI offset checks. No BAR writes,
MMIO, or DMA activation are performed by discovery.

The isolated src/rtl8126_ring.rs module plans disjoint, aligned descriptor and
buffer regions and encodes a 64-slot legacy descriptor format with bounded
single-frame transmit lengths and explicit ownership publication images.
The common Realtek descriptor format is documented in the RTL8169 data sheet
and Linux r8169 hardware definitions; RTL8126 revision-specific format and
register programming still require verification. This is an offline planner,
not a working DMA driver; no physical addresses are allocated or mapped and
no descriptor is exposed to hardware. Real device reset, PHY, RX completion
and cache/ordering contracts remain outstanding.

IPv6 now includes router solicitation and duplicate-address-detection probe
encoders with valid ICMPv6 checksums, solicited multicast destinations and
no source link-layer option for unspecified source. Tentative /64 addresses
are constructed from caller-provided opaque interface IDs. A live DAD state
machine, multicast membership, interface ID generation, router lifetimes and
socket service remain future work. See RFC 4861/4862. These routines are
host-tested separately and not active in the boot preview.

## NIC resource and SLAAC qualification (staging)

The read-only PCI inventory now decodes 32-/64-bit BARs and queries firmware
GetBarAttributes for memory ranges. It validates identity translation, length,
alignment and range overflow. On a Realtek 5GbE candidate with already-enabled
memory decoding, it may read TxConfig at offset 0x40 via UEFI PCI I/O to report
the silicon XID. It never enables decoding, writes registers, resets the device,
or starts DMA. This is firmware inventory, not kernel MMIO ownership.
Register reference: https://github.com/torvalds/linux/blob/master/drivers/net/ethernet/realtek/r8169_main.c

The standalone net_slaac.rs model handles one interface, one router and one
/64 autonomous prefix. It requires explicit observation of a successful DAD
interval before promoting addresses, tracks duplicates and monotonic lifetime
expiry, and conservatively handles unauthenticated lifetime reductions. It is
not bound to a live NIC or complete SLAAC implementation. No real address or
route is configured. Multiple prefix/router selection, privacy IID generation,
ND receive and timers remain outstanding.

An experimental CI step now boots the firmware-probe EFI on an isolated QEMU
user network (restrict=on). It requires a successful firmware DHCP marker and
normal kernel boot. This step runs after the separately qualified offline ISO
artifact is uploaded. A failed experimental test does not establish physical
NIC failure, and a pass would not establish post-handoff connectivity.
Native RTL8126 TX/RX, DMA isolation, PHY and firmware support remain blockers.

## Dual-stack firmware handle selection and DNS wire codec

Run 48072318310 passed the offline USB and network unit gates but the
isolated firmware DHCP test refused two PXE child handles. UEFI 2.11 permits
separate IPv4 and IPv6 PXE handles per NIC. The corrected probe matches a
bounded MAC/IP device path, accepts at most one handle of each family with
identical parent paths, rejects other or malformed paths, and prefers IPv6.
IPv4 fallback is allowed only after a known-safe result and cleanup. The
isolated QEMU test allows up to 300 seconds for firmware negotiation; the
firmware may still fail, and this is not a kernel network driver.
References: UEFI 2.11 sections 10 and 24, EDK II UefiPxeBcDxe.

The standalone net_dns.rs module encodes A and AAAA queries and decodes
bounded direct answers, matching the transaction ID, question name/type and
class, validating compression pointer traversal and record boundaries.
It rejects truncation, unsupported responses and direct CNAME redirection.
It is not a complete resolver: endpoint matching, unpredictable transaction
IDs and ports, retries, TCP fallback, CNAME handling, caching and DNSSEC are
not implemented. No actual query is transmitted.

## Native emulated NIC qualification (experimental)

The qemu-net-self-test feature adds a deliberately fixture-only post-handoff
Intel 82540EM (QEMU e1000) packet exchange. It requires TCG CPUID, exact PCI
identity/subsystem, fixed BDF, firmware aperture and fixed fixture MAC. It
quiesces inherited bus mastering, initializes separately owned RX/TX pages,
publishes one IPv6 router solicitation, checks TX completion and validates a
received router advertisement. It then stops RX/TX, disables PCI bus mastering
and resets the device before returning. This is not a general Intel driver or
a Realtek driver. The feature is never included in the offline USB artifact.
The CI command uses isolated QEMU user networking with restrict=on; test
results remain unverified until the new gate succeeds. No physical DMA, PHY,
firewall, socket or TLS implementation is claimed.

Run 48073828250 completed a native TX descriptor but did not receive an RA.
The QEMU e1000 model defers receive queue delivery after RCTL writes (see
https://git.zx2c4.com/qemu/commit/hw/net/e1000.c?id=157628d067072118b15569661f0adf9141c34383).
The next fixture uses a localhost-only socket backend and an independently
checked RS/RA peer with a documentation prefix, rather than SLIRP. It also
extends bounded RX polling to accommodate device emulation. The host validates
the solicitation checksum and headers before replying; no internet or host LAN
connection is made. Native test remains pending until CI passes both sides.

## Native IPv6 exchange milestone

Run 48075358189 passed post-handoff native QEMU e1000 TX/RX with the
independent loopback Ethernet peer, and stopped/reset the device with DMA
disabled. The physical RTL8126 and Intel Wi-Fi are not qualified.
The next gate adds a second TX descriptor and a native IPv6 UDP/AAAA DNS
query to that isolated peer. It uses a fixed link-local address, neighbor
MAC, transaction ID and source port strictly for deterministic testing;
this is not live SLAAC, internet DNS, or a production resolver. The host
checks the transmitted packet and checksum independently before replying.
The TCP wire codec and active-open state model are separately host-tested;
no live TCP service, retransmission or TLS is implemented yet.

Run 48075908897 also passed the native IPv6 UDP DNS exchange gate. The
subsequent fixture now performs an IPv6 TCP three-way active-open exchange
using independently validated SYN/SYN-ACK/ACK, a fixed test peer and fixed
sequence numbers. This is not a production TCP transport or TLS service.
The TCP exchange requires a new CI pass. Native Realtek activation and
physical machine tests remain mandatory before claiming working networking.

The next fixture extends TCP active-open with one bounded outstanding data
segment, a validated reply and final ACK. It has no general TCP stream,
retransmission, graceful close or TLS and uses fixed test-only parameters.
Realtek silicon detection now distinguishes XID 0x649 and 0x64a using the
0x7cf mask documented by Linux r8169, reports the corresponding firmware
asset name and refuses unknown revisions. Firmware is not bundled or loaded;
PHY initialization and verified DMA/MMIO admission remain outstanding.
Reference: https://linux.googlesource.com/linux/kernel/git/torvalds/linux.git/%2B/f35e3b5784221654f9cdbd6222275a7fa203f6c3/drivers/net/ethernet/realtek/r8169_main.c

## Physical Realtek firmware and register groundwork

Run 48076909657 passed the native isolated IPv6 TCP payload and ACK gate,
network unit tests and offline USB smoke test. The separate experimental
firmware PXE DHCP gate still failed for both address families; no native
physical networking result follows from that test.

The RTL8126 firmware module parses the versioned 45-byte vendor container,
checks byte checksum, validates action bounds and limits instruction count
and total requested delay. Its interpreter has a mock-backed test interface,
not a live hardware mapping. The OCP module adds paged PHY and MAC register
transactions with checked addresses, bounded PHY polling and a latched
failure state. The legacy ring decoder validates receive ownership, length,
address and single-frame status, assuming CRC retention and the documented
legacy descriptor layout. No actual RTL8126 descriptor is published to DMA.
References for hardware interoperability: Linux r8169 firmware container and
register definitions, https://android.googlesource.com/kernel/common/+/54343d951838ef4e423de7d124616bf66eca92e7/drivers/net/ethernet/realtek/r8169_firmware.c
and https://linux.googlesource.com/linux/kernel/git/torvalds/linux.git/+/f35e3b5784221654f9cdbd6222275a7fa203f6c3/drivers/net/ethernet/realtek/r8169_main.c.
No Linux driver source was imported into the tree. Firmware blobs are not
bundled; upstream lists rtl8126a-2.fw and rtl8126a-3.fw under LICENSE.r8169
in linux-firmware tag 20250917. They are separately licensed binary assets,
not open-source sysVoid code. Authenticity must be checked independently
of the format checksum; no hardware execution is enabled.

Remaining release gates: verify revision on the physical test machine,
implement complete revision-specific MAC/PHY initialization, firmware
provenance and loading, live PCI/MMIO and DMA isolation, TX/RX, real
IPv6 SLAAC/DAD/ND and IPv4 fallback, interoperable TCP, DNS and TLS, a
firewall, and authenticated Jarvis connectivity. Do not treat the fixture
TCP exchange or firmware action model as production sockets or drivers.

Run 48079966726 passed network unit tests (including firmware interpreter,
OCP transactions and descriptor completion), offline USB and native
emulated IPv6 TCP exchange. Firmware PXE remains unsuccessful.

The NIC DMA model now tracks requester identity, nonoverlapping pinned
IOVA/physical spans, direction-specific device access, mapping admission,
quiescence and IOTLB invalidation prerequisites for page release. The
Realtek ring planner checks coverage of both descriptor rings and separate
TX/RX buffers before model admission. Backend evidence is not live IOMMU
proof; no hardware is enabled.

For real-format qualification, scripts/fetch_rtl8126_firmware.py fetches
both upstream assets at linux-firmware commit
6a0152a5d1a9d7699e13ca7ed81df2caa1262a77 (20251021), checks size and pinned
Git blob identity, and records SHA-256 in a local manifest. CI runs the
parser against these exact bytes, without executing the actions. This is
an experimental qualification gate, not a signed firmware chain or a
redistribution package. The firmware is not included in the boot ISO.
Upstream: https://kernel.googlesource.com/pub/scm/linux/kernel/git/firmware/linux-firmware.git/+/refs/tags/20251021/rtl_nic/

## Native neighbor discovery and IPv4 fallback development

The QEMU fixture now sends an IPv6 neighbor solicitation, validates a
solicited neighbor advertisement and uses the resulting link-layer address
for its DNS and TCP exchanges. The independent peer must validate the NS
before replying; the CI gate checks both sides. Addresses remain static
fixture-only addresses; SLAAC, DAD, real routing and general socket access
are not yet qualified. The DHCPv4 module encodes discovery/request and
validates offer/ack/nak, client identity, subnet mask and lease options.
It ends at a tentative lease, not an installed address. It is not connected
to the live network path or the IPv6-first policy yet.

For the physical RTL8126 path, scripts/physical-net-inventory.ps1 can be
run on Windows on the gaming PC (no administrator rights required) to
retrieve present PCI network device vendor/device/subsystem/revision IDs.
It does not return IP addresses, serial numbers or device instance IDs.
The resulting JSON, together with the UEFI read-only inventory when
available, is needed to qualify the exact hardware rather than guessing.
The source script is included in the offline USB artifact.

Chromium is a distinct porting task. The existing kernel is neither Linux
nor Windows, so a stock binary is not a qualified native application.
Choose a platform ABI and implement or port its process/thread, shared
memory, file and IPC services, socket interfaces, clocks and entropy,
TLS/certificate verification, GUI/compositor, fonts and renderer sandbox.
Use an upstream Chromium revision and preserve its third-party licenses;
never disable the sandbox to browse the public internet. Before Chromium,
qualify basic HTTPS from the running kernel against an independent host
and then a real network, with certificate rejection and IPv4 fallback
checks. The project remains offline-first, opt-in networking by default.
See https://chromium.googlesource.com/chromium/src/+/refs/heads/main/docs/linux/build_instructions.md

## Controller setup and physical link snapshot

Run 48084122766 passed native virtual neighbor resolution, UDP/DNS and TCP
payload exchange, offline USB boot and validation of both pinned upstream
Realtek firmware files (no execution). The PXE experiment is independent.
The RTL8126 setup module adds a bounded reset of an already-quiesced,
exclusively owned controller and high/low ring base programming with
readback, requester matching and DMA layout coverage. It refuses active
engines, reset in progress or enabled bus mastering. It is host-tested
against a mock backend only. No physical register writes are wired in.
Device-specific power/PHY/MAC preparation, actual IOMMU mapping and live
transmission still require implementation and physical qualification.
The normal USB loader may read PHYstatus (0x6c) via firmware PCI I/O on a
recognized silicon revision, without modifying any register. The result
is a firmware-time link snapshot, not a native Ethernet connection.
Reference: https://linux.googlesource.com/linux/kernel/git/torvalds/linux.git/+/c83e3d2912432107148cc5e288ddd153a84c0f43/drivers/net/ethernet/realtek/r8169_main.c

## Shared DMA remapping discovery

Run 48084927334 passed the Realtek setup mock tests, the offline USB boot,
isolated native IPv6 exchange and both real firmware format checks (7282
and 3279 actions). Firmware PXE DHCP still failed in both families.
The networking branch now reuses the project's ACPI RSDP/XSDT/DMAR/IVRS
parser and bounded boot inventory from dev/native-gpu-iommu-foundation,
without merging unrelated GPU changes. The UEFI configuration pointer is
captured before handoff; only validated ACPI-reserved ranges are read after
handoff. Diagnostic markers report discovered Intel or AMD remapping units.
The new QEMU gate requires Intel DMAR discovery with a virtual IOMMU.
No translation activation, register writes or actual DMA isolation are
implied. Live domain setup and verified requester routing remain required.
Chromium porting remains deferred until usable networking.

## Independent native IPv4 fallback and PXE fixture correction

The PXE test now includes a QEMU BOOTP boot filename offer, without a boot
file server or external network access. Firmware return status is logged
on a separate line so that diagnostic markers survive PXE console output.
PXE boot negotiation is not equivalent to native address assignment;
this experimental test must still pass before claiming a correction.
References: https://www.qemu.org/docs/master/system/qemu-manpage.html and
https://www.tianocore.org/tianocore-wiki.github.io/platforms-packages/component-guides/pxe.html.

A separate qemu-net-ipv4-self-test feature uses the existing emulated NIC
and a loopback peer that sees, but deliberately does not answer, the
initial IPv6 router solicitation. Only a bounded receive timeout can enter
the IPv4-only fixture path. The guest then sends checksummed IPv4/UDP DHCP
discover/request frames; the independent host validates the headers,
checksums, transaction ID, client identity, selected server and address.
The guest must receive matching offer/ack and produce a tentative lease.
The QEMU gate requires both sides' observations and DMA shutdown. It does
not install the IPv4 address, perform ARP conflict checks or open general
sockets. The default preview remains offline. No physical NIC activation
or Chromium port is included. New gates require CI qualification.
