//! Owned coherent DMA pages, polling rings and direct USB2 boot-HID enumeration.
use super::hid::{self, Endpoint, Event, Kind};
use super::ring::Ring;
use crate::{memory::FrameAllocator, serial};
use core::{
    ptr::without_provenance_mut,
    sync::atomic::{Ordering, fence},
};
type Result<T> = core::result::Result<T, &'static [u8]>;
const LIMIT: usize = 20_000_000;
fn read(address: usize) -> u32 {
    unsafe { without_provenance_mut::<u32>(address).read_volatile() }
}
fn write(address: usize, value: u32) {
    unsafe {
        without_provenance_mut::<u32>(address).write_volatile(value);
    }
}
fn wide(address: usize, value: u64) {
    write(address, value as u32);
    write(address + 4, (value >> 32) as u32);
}
fn page(frames: &mut FrameAllocator) -> Result<usize> {
    let mut f = frames.allocate().ok_or(&b"USB DMA allocation failed"[..])?;
    f.clear();
    Ok(f.address() as usize)
}
fn wait(address: usize, mask: u32, value: u32) -> Result<()> {
    for _ in 0..LIMIT {
        if read(address) & mask == value {
            return Ok(());
        }
        core::hint::spin_loop();
    }
    Err(b"USB controller register timeout")
}
#[derive(Clone, Copy)]
struct Trb {
    parameter: u64,
    status: u32,
    control: u32,
}
impl Trb {
    fn read(at: usize) -> Self {
        let control = read(at + 12);
        fence(Ordering::Acquire);
        Self {
            parameter: u64::from(read(at)) | (u64::from(read(at + 4)) << 32),
            status: read(at + 8),
            control,
        }
    }
    fn kind(&self) -> u32 {
        (self.control >> 10) & 63
    }
    fn code(&self) -> u32 {
        self.status >> 24
    }
}
struct Device {
    slot: u8,
    port: u8,
    ep: u8,
    descriptor: Endpoint,
    output: usize,
    input: usize,
    control: Ring,
    interrupt: Ring,
    data: usize,
    submitted: u64,
    pending: Option<usize>,
    keys: hid::Keyboard,
}
impl Device {
    fn new(frames: &mut FrameAllocator, slot: u8, port: u8) -> Result<Self> {
        Ok(Self {
            slot,
            port,
            ep: 0,
            descriptor: Endpoint {
                kind: Kind::Keyboard,
                configuration: 0,
                interface: 0,
                address: 0,
                packet: 0,
                interval: 0,
            },
            output: page(frames)?,
            input: page(frames)?,
            control: unsafe { Ring::new_at(page(frames)?) },
            interrupt: unsafe { Ring::new_at(page(frames)?) },
            data: page(frames)?,
            submitted: 0,
            pending: None,
            keys: hid::Keyboard::default(),
        })
    }
}
pub struct Controller {
    op: usize,
    db: usize,
    intr: usize,
    stride: usize,
    ports: usize,
    dcbaa: usize,
    commands: Ring,
    events: usize,
    event_index: usize,
    event_cycle: bool,
    control_data: usize,
    devices: [Option<Device>; 2],
    queue: [Option<Event>; 32],
    head: usize,
    tail: usize,
}
impl Controller {
    pub fn new(frames: &mut FrameAllocator, expected_base: usize, pci: u32) -> Result<Self> {
        fn config(pci: u32, offset: u32) -> u32 {
            let value: u32;
            unsafe {
                core::arch::asm!("out dx,eax",in("dx")0xcf8_u16,in("eax")pci|offset,options(nomem,nostack));
                core::arch::asm!("in eax,dx",in("dx")0xcfc_u16,out("eax")value,options(nomem,nostack));
            }
            value
        }
        if config(pci, 0) != 0x000d1b36 || config(pci, 8) >> 8 != 0x0c0330 {
            return Err(b"USB PCI identity changed");
        }
        let command = config(pci, 4) as u16;
        serial::write(b"sysVoid: xHCI PCI command=");
        serial::write_hex(u64::from(command));
        serial::write(b"\r\n");
        unsafe {
            core::arch::asm!("out dx,eax",in("dx")0xcf8_u16,in("eax")pci|4,options(nomem,nostack));
            core::arch::asm!("out dx,ax",in("dx")0xcfc_u16,in("ax")command|6,options(nomem,nostack));
        }
        let low = config(pci, 16);
        let high = config(pci, 20);
        if low & 15 != 4 {
            return Err(b"unsupported USB PCI BAR");
        }
        let base = ((u64::from(high) << 32) | u64::from(low & !15)) as usize;
        if base != expected_base {
            return Err(b"USB PCI BAR changed during handoff");
        }
        if config(pci, 4) & 6 != 6 {
            return Err(b"USB PCI decoding or bus mastering unavailable");
        }
        if base == 0 || base & 15 != 0 {
            return Err(b"invalid xHCI MMIO base");
        }
        let cap = read(base);
        serial::write(b"sysVoid: xHCI MMIO base/header=");
        serial::write_hex(base as u64);
        serial::write(b"/");
        serial::write_hex(u64::from(cap));
        serial::write(b"\r\n");
        let length = (cap & 255) as usize;
        let version = cap >> 16;
        if length < 0x20 || !(0x100..=0x200).contains(&version) {
            return Err(b"unsupported xHCI register version");
        }
        let hcs = read(base + 4);
        let ports = hcs >> 24;
        let slots = hcs & 255;
        if ports == 0 || ports > 16 || slots < 2 || (hcs >> 8) & 2047 == 0 {
            return Err(b"unsupported xHCI capabilities");
        }
        let hcc = read(base + 16);
        if hcc & 1 == 0 {
            return Err(b"xHCI 64-bit DMA is required");
        }
        let mut ext = ((hcc >> 16) as usize) * 4;
        let mut terminated = ext == 0;
        for _ in 0..64 {
            if ext == 0 {
                break;
            }
            if ext > 65536 {
                return Err(b"invalid xHCI extended capability");
            }
            let v = read(base + ext);
            if v & 255 == 1 {
                write(base + ext, v | (1 << 24));
                wait(base + ext, 1 << 16, 0)?;
                write(base + ext + 4, 0);
            }
            let next = ((v >> 8) & 255) as usize * 4;
            if next == 0 {
                terminated = true;
                break;
            }
            ext = ext
                .checked_add(next)
                .ok_or(&b"xHCI capability overflow"[..])?;
        }
        if !terminated {
            return Err(b"too many xHCI extended capabilities");
        }
        let op = base + length;
        write(op, 0);
        wait(op + 4, 1, 1)?;
        write(op, 2);
        wait(op, 2, 0)?;
        wait(op + 4, 1 << 11, 0)?;
        if read(op + 8) & 1 == 0 {
            return Err(b"xHCI does not support 4K pages");
        }
        let dcbaa = page(frames)?;
        let commands = unsafe { Ring::new_at(page(frames)?) };
        let events = page(frames)?;
        let table = page(frames)?;
        let control_data = page(frames)?;
        let hcs2 = read(base + 8);
        let scratch = ((hcs2 >> 27) & 31) | (((hcs2 >> 21) & 31) << 5);
        if scratch > 32 {
            return Err(b"too many xHCI scratchpad buffers");
        }
        if scratch != 0 {
            let array = page(frames)?;
            for i in 0..scratch {
                wide(array + i as usize * 8, page(frames)? as u64);
            }
            wide(dcbaa, array as u64);
        }
        let intr = base + (read(base + 0x18) & !31) as usize + 0x20;
        let db = base + (read(base + 0x14) & !3) as usize;
        wide(table, events as u64);
        write(table + 8, 256);
        wide(op + 0x30, dcbaa as u64);
        wide(op + 0x18, commands.base as u64 | 1);
        write(op + 0x38, slots.min(8));
        write(intr, 1);
        write(intr + 4, 0);
        write(intr + 8, 1);
        wide(intr + 0x10, table as u64);
        wide(intr + 0x18, events as u64);
        let mut c = Self {
            op,
            db,
            intr,
            stride: if hcc & 4 != 0 { 64 } else { 32 },
            ports: ports as usize,
            dcbaa,
            commands,
            events,
            event_index: 0,
            event_cycle: true,
            control_data,
            devices: [None, None],
            queue: [None; 32],
            head: 0,
            tail: 0,
        };
        fence(Ordering::Release);
        write(op, 1);
        wait(op + 4, 1, 0)?;
        c.command(23, 0, 0)?;
        serial::write(b"sysVoid: native xHCI command and event rings ready\r\n");
        for port in 1..=ports as usize {
            let register = op + 0x400 + (port - 1) * 16;
            let status = read(register);
            if status & 1 == 0 {
                continue;
            }
            if c.devices.iter().all(Option::is_some) {
                return Err(b"too many direct USB input devices");
            }
            write(register, (status & !(0x00fe0000 | 2)) | (1 << 9) | (1 << 4));
            wait(register, 1 << 4, 0)?;
            let status = read(register);
            if status & 3 != 3 {
                return Err(b"USB port reset failed");
            }
            let speed = (status >> 10) & 15;
            if !(1..=3).contains(&speed) {
                return Err(b"USB input speed not yet supported");
            }
            let device = c.enumerate(frames, port as u8, speed)?;
            if c.devices
                .iter()
                .flatten()
                .any(|d| d.descriptor.kind == device.descriptor.kind)
            {
                return Err(b"duplicate USB input class");
            }
            let index = c.devices.iter().position(Option::is_none).unwrap();
            c.devices[index] = Some(device);
        }
        if !c
            .devices
            .iter()
            .flatten()
            .any(|d| d.descriptor.kind == Kind::Keyboard)
        {
            return Err(b"no USB boot keyboard");
        }
        for i in 0..2 {
            c.submit(i);
        }
        serial::write(b"sysVoid: native USB HID input ready after firmware handoff\r\n");
        Ok(c)
    }
    fn next(&mut self) -> Option<Trb> {
        let e = Trb::read(self.events + self.event_index * 16);
        if e.control & 1 != u32::from(self.event_cycle) {
            return None;
        }
        self.event_index += 1;
        if self.event_index == 256 {
            self.event_index = 0;
            self.event_cycle = !self.event_cycle;
        }
        wide(
            self.intr + 0x18,
            (self.events + self.event_index * 16) as u64 | 8,
        );
        Some(e)
    }
    fn hid_event(&mut self, e: Trb) -> Result<()> {
        if e.kind() == 34 {
            let port = ((e.parameter >> 24) & 255) as usize;
            if !(1..=self.ports).contains(&port) {
                return Err(b"invalid USB port event");
            }
            let register = self.op + 0x400 + (port - 1) * 16;
            let status = read(register);
            if status & 1 == 0
                && self
                    .devices
                    .iter()
                    .flatten()
                    .any(|d| usize::from(d.port) == port)
            {
                return Err(b"USB input device disconnected");
            }
            write(
                register,
                (status & !(0x00fe0000 | 2)) | (status & 0x00fe0000),
            );
            return Ok(());
        }
        if e.kind() != 32 {
            return Err(b"unexpected xHCI event");
        }
        let slot = (e.control >> 24) as u8;
        let endpoint = ((e.control >> 16) & 31) as u8;
        let d = self
            .devices
            .iter_mut()
            .flatten()
            .find(|d| d.slot == slot && d.ep == endpoint && d.submitted == e.parameter)
            .ok_or(&b"unowned USB transfer event"[..])?;
        if !matches!(e.code(), 1 | 13) || e.status & 0xffffff > u32::from(d.descriptor.packet) {
            return Err(b"USB interrupt transfer failed");
        }
        if d.pending.is_some() {
            return Err(b"duplicate USB transfer completion");
        }
        d.pending = Some(d.descriptor.packet as usize - (e.status & 0xffffff) as usize);
        Ok(())
    }
    fn completion(&mut self, kind: u32, pointer: u64) -> Result<Trb> {
        for _ in 0..LIMIT {
            if let Some(e) = self.next() {
                if e.kind() == kind && e.parameter == pointer {
                    if e.code() != 1 {
                        serial::write(b"sysVoid: xHCI completion code=");
                        serial::write_hex(u64::from(e.code()));
                        serial::write(b"\r\n");
                        return Err(b"xHCI operation rejected");
                    }
                    return Ok(e);
                }
                self.hid_event(e)?;
            }
            core::hint::spin_loop();
        }
        Err(b"xHCI completion timeout")
    }
    fn command(&mut self, kind: u32, slot: u8, parameter: u64) -> Result<u8> {
        let ptr = self
            .commands
            .push(parameter, 0, (kind << 10) | (u32::from(slot) << 24));
        fence(Ordering::SeqCst);
        write(self.db, 0);
        let e = self.completion(33, ptr)?;
        let actual = (e.control >> 24) as u8;
        if slot != 0 && actual != slot {
            return Err(b"xHCI command slot mismatch");
        }
        Ok(actual)
    }
    fn control(&mut self, d: &mut Device, request: [u8; 8]) -> Result<()> {
        let length = u16::from_le_bytes([request[6], request[7]]);
        if length > 256 {
            return Err(b"USB control request too large");
        }
        for i in 0..256 {
            unsafe {
                without_provenance_mut::<u8>(self.control_data + i).write_volatile(0);
            }
        }
        let incoming = request[0] & 128 != 0;
        let trt = if length == 0 {
            0
        } else if incoming {
            3
        } else {
            2
        };
        d.control.push(
            u64::from_le_bytes(request),
            8,
            (2 << 10) | (1 << 6) | (trt << 16),
        );
        if length != 0 {
            d.control.push(
                self.control_data as u64,
                u32::from(length),
                (3 << 10) | (u32::from(incoming) << 16),
            );
        }
        let ptr = d.control.push(
            0,
            0,
            (4 << 10) | (1 << 5) | (u32::from(length == 0 || !incoming) << 16),
        );
        fence(Ordering::SeqCst);
        write(self.db + d.slot as usize * 4, 1);
        let e = self.completion(32, ptr)?;
        if (e.control >> 24) as u8 != d.slot || ((e.control >> 16) & 31) != 1 {
            return Err(b"USB control event identity mismatch");
        }
        Ok(())
    }
    fn enumerate(&mut self, frames: &mut FrameAllocator, port: u8, speed: u32) -> Result<Device> {
        let slot = self.command(9, 0, 0)?;
        if slot == 0 || slot > 8 {
            return Err(b"invalid USB slot");
        }
        let mut d = Device::new(frames, slot, port)?;
        wide(self.dcbaa + slot as usize * 8, d.output as u64);
        write(d.input + 4, 3);
        let s = d.input + self.stride;
        write(s, (speed << 20) | (1 << 27));
        write(s + 4, u32::from(port) << 16);
        let ep = s + self.stride;
        let packet = if speed == 3 { 64 } else { 8 };
        write(ep + 4, (3 << 1) | (4 << 3) | (packet << 16));
        wide(ep + 8, d.control.base as u64 | 1);
        write(ep + 16, 8);
        self.command(11, slot, d.input as u64)?;
        self.control(&mut d, [128, 6, 0, 1, 0, 0, 8, 0])?;
        let max_packet = read(self.control_data + 4) >> 24;
        if !matches!(max_packet, 8 | 16 | 32 | 64)
            || (speed == 2 && max_packet != 8)
            || (speed == 3 && max_packet != 64)
        {
            return Err(b"invalid USB control packet size");
        }
        if max_packet != packet {
            write(d.input + 4, 2);
            let src = d.output + self.stride;
            for i in (0..self.stride).step_by(4) {
                write(ep + i, read(src + i));
            }
            write(ep + 4, (read(ep + 4) & 0xffff) | (max_packet << 16));
            self.command(13, slot, d.input as u64)?;
        }
        self.control(&mut d, [128, 6, 0, 1, 0, 0, 18, 0])?;
        if read(self.control_data) & 65535 != 0x112 {
            return Err(b"invalid USB device descriptor");
        }
        self.control(&mut d, [128, 6, 0, 2, 0, 0, 9, 0])?;
        let total = read(self.control_data) >> 16;
        if !(9..=256).contains(&total) {
            return Err(b"invalid USB configuration length");
        }
        self.control(
            &mut d,
            [128, 6, 0, 2, 0, 0, total as u8, (total >> 8) as u8],
        )?;
        let mut bytes = [0; 256];
        for (i, b) in bytes[..total as usize].iter_mut().enumerate() {
            *b = unsafe { without_provenance_mut::<u8>(self.control_data + i).read_volatile() };
        }
        d.descriptor = hid::configuration(&bytes[..total as usize])?;
        d.ep = (d.descriptor.address & 15) * 2 + 1;
        let descriptor = d.descriptor;
        for i in (0..4096).step_by(4) {
            write(d.input + i, 0);
        }
        write(d.input + 4, 1 | (1 << d.ep));
        write(s, (speed << 20) | (u32::from(d.ep) << 27));
        write(s + 4, u32::from(port) << 16);
        let target = d.input + (d.ep as usize + 1) * self.stride;
        let interval = if speed == 3 {
            if descriptor.interval > 16 {
                return Err(b"invalid high-speed USB interval");
            }
            u32::from(descriptor.interval - 1)
        } else {
            31 - (u32::from(descriptor.interval) * 8).leading_zeros()
        };
        write(target, interval << 16);
        write(
            target + 4,
            (3 << 1) | (7 << 3) | (u32::from(descriptor.packet) << 16),
        );
        wide(target + 8, d.interrupt.base as u64 | 1);
        write(
            target + 16,
            u32::from(descriptor.packet) | (u32::from(descriptor.packet) << 16),
        );
        self.command(12, slot, d.input as u64)?;
        self.control(&mut d, [0, 9, descriptor.configuration, 0, 0, 0, 0, 0])?;
        self.control(&mut d, [0x21, 11, 0, 0, descriptor.interface, 0, 0, 0])?;
        serial::write(if descriptor.kind == Kind::Keyboard {
            b"sysVoid: USB boot keyboard configured\r\n"
        } else {
            b"sysVoid: USB boot mouse configured\r\n"
        });
        Ok(d)
    }
    fn submit(&mut self, i: usize) {
        if let Some(d) = self.devices[i].as_mut() {
            d.submitted = d.interrupt.push(
                d.data as u64,
                u32::from(d.descriptor.packet),
                (1 << 10) | (1 << 5) | (1 << 2),
            );
            fence(Ordering::SeqCst);
            write(self.db + d.slot as usize * 4, u32::from(d.ep));
        }
    }
    fn push(&mut self, event: Event) -> Result<()> {
        let next = (self.tail + 1) % 32;
        if next == self.head {
            return Err(b"USB input queue overflow");
        }
        self.queue[self.tail] = Some(event);
        self.tail = next;
        Ok(())
    }
    pub fn poll(&mut self) -> Result<Option<Event>> {
        if self.head != self.tail {
            let event = self.queue[self.head].take();
            self.head = (self.head + 1) % 32;
            return Ok(event);
        }
        for _ in 0..16 {
            let Some(e) = self.next() else {
                break;
            };
            self.hid_event(e)?;
        }
        for i in 0..2 {
            let events = if let Some(d) = self.devices[i].as_mut() {
                if let Some(length) = d.pending.take() {
                    let mut report = [0; 64];
                    for (j, b) in report[..length].iter_mut().enumerate() {
                        *b = unsafe { without_provenance_mut::<u8>(d.data + j).read_volatile() };
                    }
                    let mut events = [None; 6];
                    if d.descriptor.kind == Kind::Keyboard {
                        events = d.keys.report(&report[..length])?;
                    } else {
                        events[0] = Some(hid::mouse(&report[..length])?);
                    }
                    Some(events)
                } else {
                    None
                }
            } else {
                None
            };
            if let Some(events) = events {
                for event in events.into_iter().flatten() {
                    self.push(event)?;
                }
                self.submit(i);
            }
        }
        if self.head != self.tail {
            let event = self.queue[self.head].take();
            self.head = (self.head + 1) % 32;
            Ok(event)
        } else {
            Ok(None)
        }
    }
}
impl Drop for Controller {
    fn drop(&mut self) {
        write(self.op, 0);
        if wait(self.op + 4, 1, 1).is_ok() {
            serial::write(b"sysVoid: xHCI controller quiesced; DMA frames retained\r\n");
        } else {
            serial::write(b"sysVoid: xHCI stop failed; DMA frames retained\r\n");
        }
    }
}
