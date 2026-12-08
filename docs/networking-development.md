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
vendor/device/class IDs. The host diagnostic bridge emits only candidate names.

An optional firmware-network-probe feature calls UEFI PXE Start, Dhcp (IPv4),
Stop on exactly one firmware-provided PXE instance. It refuses ambiguity,
does not stop a preexisting session, and halts if cleanup fails. Firmware
may not expose PXE, or may expose more than one instance for a single NIC.
Firmware calls can block; this experimental feature is not part of the
published offline ISO. It never fetches or executes a boot image. The lease
is not retained across ExitBootServices, so success is only evidence of
firmware-level DHCP, not a running kernel network connection.

Compile separately:
    cargo build --release --locked --offline --no-default-features --features firmware-network-probe --target-dir target/firmware-network

Original allocation-free Ethernet, ARP, IPv4 and UDP wire primitives
are in src/net_wire.rs; hosted tests verify malformed ranges, checksums,
ARP construction and unsupported fragments. This module is not connected
to the kernel yet. No driver or TCP/IP socket service is claimed.

Next: exact PCI subsystem/revision discovery, safe BAR resource discovery,
DMA ownership and IOMMU coordination, RTL8126-specific reset/PHY/firmware
and descriptor rings, frame TX/RX, then ARP/DHCPv4 state machines, IPv6
neighbor discovery, routing, DNS, TCP and authenticated TLS. Wi-Fi firmware
and authentication follow wired qualification. The NVIDIA GPU is not needed
for this networking milestone. Windows drivers and Linux kernel modules
cannot be installed unchanged into this original kernel.

Physical test PC: preserve Windows disk, use only the read-only USB preview
until independent storage and recovery qualification. Internet stays off
by default. No physical hardware or working internet has been qualified.
