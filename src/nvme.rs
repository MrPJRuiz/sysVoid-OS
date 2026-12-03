//! Polling NVMe bring-up for the QEMU self-test controller.

use core::hint::spin_loop;
use core::ptr::{without_provenance, without_provenance_mut};
use core::sync::atomic::{Ordering, fence};

use crate::{
    ext4, fat32,
    gpt::{self, BLOCK_SIZE},
    memory::{Frame, FrameAllocator, PAGE_SIZE},
    serial,
};

const CAP: usize = 0x00;
const INTMS: usize = 0x0c;
const CC: usize = 0x14;
const CSTS: usize = 0x1c;
const AQA: usize = 0x24;
const ASQ: usize = 0x28;
const ACQ: usize = 0x30;
const DOORBELLS: usize = 0x1000;
const DEPTH: u16 = 16;
const POLL_LIMIT: usize = 12_000_000;
const NAMESPACE: u32 = 1;

struct Registers(usize);

impl Registers {
    fn read(&self, offset: usize) -> u32 {
        unsafe { without_provenance::<u32>(self.0 + offset).read_volatile() }
    }

    fn write(&self, offset: usize, value: u32) {
        unsafe { without_provenance_mut::<u32>(self.0 + offset).write_volatile(value) };
    }

    fn read64(&self, offset: usize) -> u64 {
        u64::from(self.read(offset)) | (u64::from(self.read(offset + 4)) << 32)
    }

    fn write64(&self, offset: usize, value: u64) {
        self.write(offset, value as u32);
        self.write(offset + 4, (value >> 32) as u32);
    }

    fn wait_ready(&self, ready: bool) -> Result<(), &'static [u8]> {
        for _ in 0..POLL_LIMIT {
            let status = self.read(CSTS);
            if ready && status & 2 != 0 {
                return Err(b"controller reported a fatal status");
            }
            if (status & 1 != 0) == ready {
                return Ok(());
            }
            spin_loop();
        }
        Err(b"controller readiness timed out")
    }

    fn disable(&self) -> Result<(), &'static [u8]> {
        self.write(CC, self.read(CC) & !1);
        self.wait_ready(false)
    }
}

struct Queue {
    sq: Frame,
    cq: Frame,
    id: usize,
    tail: u16,
    head: u16,
    phase: u32,
    next_id: u16,
}

impl Queue {
    fn new(frames: &mut FrameAllocator, id: usize) -> Result<Self, &'static [u8]> {
        Ok(Self {
            sq: dma_page(frames)?,
            cq: dma_page(frames)?,
            id,
            tail: 0,
            head: 0,
            phase: 1,
            next_id: 0,
        })
    }

    fn submit(&mut self, registers: &Registers, mut cmd: [u32; 16]) -> Result<(), &'static [u8]> {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        cmd[0] |= u32::from(id) << 16;
        let submission = self.sq.address() as usize + self.tail as usize * size_of_val(&cmd);
        unsafe { without_provenance_mut::<[u32; 16]>(submission).write_volatile(cmd) };
        fence(Ordering::SeqCst);
        self.tail = (self.tail + 1) % DEPTH;
        let doorbell = DOORBELLS + self.id * 8;
        registers.write(doorbell, u32::from(self.tail));

        let completion = self.cq.address() as usize + self.head as usize * 16 + 12;
        for _ in 0..POLL_LIMIT {
            let status = unsafe { without_provenance::<u32>(completion).read_volatile() };
            if (status >> 16) & 1 == self.phase {
                fence(Ordering::Acquire);
                self.head = (self.head + 1) % DEPTH;
                if self.head == 0 {
                    self.phase ^= 1;
                }
                registers.write(doorbell + 4, u32::from(self.head));
                if status as u16 != id || status >> 17 != 0 {
                    return Err(b"command completion reported an error");
                }
                return Ok(());
            }
            if registers.read(CSTS) & 2 != 0 {
                return Err(b"controller reported a fatal status");
            }
            spin_loop();
        }
        Err(b"command completion timed out")
    }
}

fn dma_page(frames: &mut FrameAllocator) -> Result<Frame, &'static [u8]> {
    let mut frame = frames
        .allocate()
        .ok_or(b"no DMA frame available" as &[u8])?;
    frame.clear();
    Ok(frame)
}

fn command(opcode: u32, namespace: u32, buffer: u64, word10: u32, word11: u32) -> [u32; 16] {
    let mut command = [0; 16];
    command[0] = opcode;
    command[1] = namespace;
    command[6] = buffer as u32;
    command[7] = (buffer >> 32) as u32;
    command[10] = word10;
    command[11] = word11;
    command
}

fn read_byte(frame: &Frame, offset: usize) -> u8 {
    debug_assert!(offset < PAGE_SIZE);
    unsafe { without_provenance::<u8>(frame.address() as usize + offset).read_volatile() }
}

fn read_test_block(
    registers: &Registers,
    frames: &mut FrameAllocator,
) -> Result<(), &'static [u8]> {
    let capabilities = registers.read64(CAP);
    if capabilities & 0xffff < u64::from(DEPTH - 1)
        || capabilities & (1 << 37) == 0 // NVM command set.
        || (capabilities >> 48) & 0xf != 0 // 4 KiB minimum page size.
        || (capabilities >> 32) & 0xf != 0
    // Four-byte doorbell stride.
    {
        return Err(b"controller capabilities exceed the probe's supported subset");
    }

    registers.disable()?;
    registers.write(INTMS, u32::MAX);
    let mut admin = Queue::new(frames, 0)?;
    let mut io = Queue::new(frames, 1)?;
    let data = dma_page(frames)?;
    let queue_size = u32::from(DEPTH - 1);
    registers.write(AQA, queue_size << 16 | queue_size);
    registers.write64(ASQ, admin.sq.address());
    registers.write64(ACQ, admin.cq.address());
    fence(Ordering::SeqCst);
    registers.write(CC, (4 << 20) | (6 << 16) | 1);
    registers.wait_ready(true)?;

    // Identify Namespace 1 (CNS 0), then create a polling I/O queue pair.
    admin.submit(registers, command(0x06, NAMESPACE, data.address(), 0, 0))?;
    let nsze = u64::from_le_bytes(core::array::from_fn(|index| read_byte(&data, index)));
    let flbas = read_byte(&data, 26);
    let format = usize::from((flbas & 0x0f) | ((flbas & 0x60) >> 1));
    let lbaf = 128 + format * 4;
    let metadata = u16::from_le_bytes([read_byte(&data, lbaf), read_byte(&data, lbaf + 1)]);
    if nsze < 68 || metadata != 0 || read_byte(&data, lbaf + 2) != 9 {
        return Err(b"expected namespace 1 with 512-byte logical blocks and no metadata");
    }
    admin.submit(
        registers,
        command(0x05, 0, io.cq.address(), queue_size << 16 | 1, 1),
    )?;
    admin.submit(
        registers,
        command(0x01, 0, io.sq.address(), queue_size << 16 | 1, 1 << 16 | 1),
    )?;

    let mut read_block = |lba, block: &mut [u8; BLOCK_SIZE]| {
        // NVM Read is opcode 2. NLB is zero-based, so zero reads one block.
        io.submit(
            registers,
            command(
                0x02,
                NAMESPACE,
                data.address(),
                lba as u32,
                (lba >> 32) as u32,
            ),
        )?;
        for (index, byte) in block.iter_mut().enumerate() {
            *byte = read_byte(&data, index);
        }
        Ok(())
    };
    let partitions = gpt::find_partitions(nsze, &mut read_block)?;
    let partition = partitions
        .efi
        .ok_or(b"GPT has no usable EFI System Partition" as &[u8])?;
    let mut file = [0; 1024];
    let count = fat32::read_root_file(partition, b"SYSVOID TXT", &mut file, &mut read_block)?;
    if count != file.len()
        || !file.into_iter().enumerate().all(|(index, byte)| {
            byte == (index as u8).wrapping_mul(37) ^ (index / BLOCK_SIZE) as u8 ^ 0xa5
        })
    {
        return Err(b"FAT32 file did not match the QEMU fixture");
    }
    serial::write(
        b"sysVoid: native NVMe verified GPT and all 1024 bytes of SYSVOID.TXT from FAT32\r\n",
    );

    let root = partitions
        .linux
        .ok_or(b"GPT has no usable Linux filesystem partition" as &[u8])?;
    let mut file = [0; 8193];
    let count = ext4::read_root_file(root, b"SYSVOID.TXT", &mut file, &mut read_block)?;
    if count != file.len()
        || !file.into_iter().enumerate().all(|(index, byte)| {
            byte == (index as u8).wrapping_mul(41) ^ (index / 4096) as u8 ^ 0x5a
        })
    {
        return Err(b"ext4 file did not match the QEMU fixture");
    }
    Ok(())
}

pub fn verify_read(frames: &mut FrameAllocator, bar: Option<usize>) {
    let Some(base) = bar else {
        serial::write(b"sysVoid: QEMU NVMe probe found no supported controller\r\n");
        crate::halt();
    };
    let registers = Registers(base);
    let result = read_test_block(&registers, frames);
    // The allocator retains all DMA pages, including after errors.
    let stopped = registers.disable();
    if let Err(reason) = result.and(stopped) {
        serial::write(b"sysVoid: NVMe probe failed: ");
        serial::write(reason);
        serial::write(b"\r\n");
        crate::halt();
    }
    serial::write(
        b"sysVoid: native NVMe read all 8193 bytes of SYSVOID.TXT from checksummed ext4\r\n",
    );
}
