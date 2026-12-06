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

#[cfg(feature = "account-ui-self-test")]
static READ_COMMANDS: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
#[cfg(feature = "account-ui-self-test")]
static READ_SECTORS: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
#[cfg(feature = "account-ui-self-test")]
pub fn read_metrics() -> (u64, u64) {
    (
        READ_COMMANDS.load(Ordering::Relaxed),
        READ_SECTORS.load(Ordering::Relaxed),
    )
}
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
                #[cfg(feature = "account-ui-self-test")]
                if self.id == 1 && cmd[0] & 0xff == 0x02 {
                    READ_COMMANDS.fetch_add(1, Ordering::Relaxed);
                    READ_SECTORS.fetch_add(u64::from(cmd[12] & 0xffff) + 1, Ordering::Relaxed);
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

struct BlockIo<'a> {
    registers: &'a Registers,
    queue: &'a mut Queue,
    data: &'a mut Frame,
    blocks: u64,
}

impl BlockIo<'_> {
    fn read(&mut self, lba: u64, block: &mut [u8; BLOCK_SIZE]) -> Result<(), &'static [u8]> {
        self.transfer(0x02, lba)?; // NVM Read.
        for (index, byte) in block.iter_mut().enumerate() {
            *byte = read_byte(self.data, index);
        }
        Ok(())
    }

    #[cfg(feature = "ext4-mutation-self-test")]
    fn read_page(&mut self, lba: u64, page: &mut [u8; PAGE_SIZE]) -> Result<(), &'static [u8]> {
        const SECTORS: u64 = (PAGE_SIZE / BLOCK_SIZE) as u64;
        if lba.checked_add(SECTORS).is_none_or(|end| end > self.blocks) {
            return Err(b"NVMe page read exceeds namespace");
        }
        let mut payload = command(
            0x02,
            NAMESPACE,
            self.data.address(),
            lba as u32,
            (lba >> 32) as u32,
        );
        payload[12] = (SECTORS - 1) as u32;
        self.queue.submit(self.registers, payload)?;
        for (index, byte) in page.iter_mut().enumerate() {
            *byte = read_byte(self.data, index);
        }
        Ok(())
    }

    #[cfg(any(
        feature = "ext4-journal-write-self-test",
        feature = "ext4-mutation-self-test"
    ))]
    fn write_page(&mut self, lba: u64, page: &[u8; PAGE_SIZE]) -> Result<(), &'static [u8]> {
        let sectors = (PAGE_SIZE / BLOCK_SIZE) as u64;
        if lba.checked_add(sectors).is_none_or(|end| end > self.blocks) {
            return Err(b"NVMe checkpoint exceeds namespace");
        }
        self.data.copy_bytes(page);
        let mut payload = command(
            0x01,
            NAMESPACE,
            self.data.address(),
            lba as u32,
            (lba >> 32) as u32,
        );
        payload[12] = (sectors - 1) as u32;
        self.queue.submit(self.registers, payload)
    }

    #[cfg(all(
        feature = "nvme-write-self-test",
        not(feature = "ext4-journal-self-test"),
        not(feature = "nvme-trim-self-test")
    ))]
    fn write(&mut self, lba: u64, block: &[u8; BLOCK_SIZE]) -> Result<(), &'static [u8]> {
        self.data.copy_bytes(block);
        self.transfer(0x01, lba) // NVM Write.
    }

    #[cfg(all(
        feature = "nvme-write-self-test",
        any(
            not(feature = "ext4-journal-self-test"),
            feature = "ext4-journal-write-self-test"
        )
    ))]
    fn flush(&mut self) -> Result<(), &'static [u8]> {
        self.queue
            .submit(self.registers, command(0x00, NAMESPACE, 0, 0, 0))
    }

    #[cfg(all(
        feature = "nvme-trim-self-test",
        not(feature = "ext4-journal-self-test")
    ))]
    fn deallocate(&mut self, first: u64, count: u32, limit: u32) -> Result<u32, &'static [u8]> {
        let end = first
            .checked_add(u64::from(count))
            .ok_or(b"NVMe discard range overflow" as &[u8])?;
        if count == 0 || limit == 0 || end > self.blocks {
            return Err(b"invalid NVMe discard range");
        }
        let mut cursor = first;
        let mut submitted = 0;
        while cursor < end {
            let length = (end - cursor).min(u64::from(limit)) as u32;
            let mut range = [0; 16];
            range[4..8].copy_from_slice(&length.to_le_bytes());
            range[8..16].copy_from_slice(&cursor.to_le_bytes());
            self.data.copy_bytes(&range);
            // Dataset Management: one range (NR = 0), Deallocate attribute.
            self.queue.submit(
                self.registers,
                command(0x09, NAMESPACE, self.data.address(), 0, 1 << 2),
            )?;
            cursor += u64::from(length);
            submitted += 1;
        }
        Ok(submitted)
    }

    fn transfer(&mut self, opcode: u32, lba: u64) -> Result<(), &'static [u8]> {
        if lba >= self.blocks {
            return Err(b"NVMe logical block exceeds namespace");
        }
        // NLB is zero-based, so the zeroed command field transfers one block.
        self.queue.submit(
            self.registers,
            command(
                opcode,
                NAMESPACE,
                self.data.address(),
                lba as u32,
                (lba >> 32) as u32,
            ),
        )
    }
}

#[cfg(all(
    feature = "nvme-write-self-test",
    any(
        not(feature = "nvme-trim-self-test"),
        feature = "ext4-journal-write-self-test",
        feature = "ext4-mutation-self-test"
    ),
    any(
        not(feature = "ext4-journal-self-test"),
        feature = "ext4-journal-write-self-test"
    )
))]
fn check_scratch(
    io: &mut BlockIo<'_>,
    scratch: gpt::Partition,
    middle: &[u8; BLOCK_SIZE],
) -> Result<(), &'static [u8]> {
    const HEADER: &[u8] = b"SYSVOID NVME WRITE FIXTURE V1";
    let mut first = [0; BLOCK_SIZE];
    first[..HEADER.len()].copy_from_slice(HEADER);
    let last = [0xd3; BLOCK_SIZE];
    let mut block = [0; BLOCK_SIZE];
    for (lba, pattern) in [
        (scratch.first, &first),
        (scratch.first + 1, middle),
        (scratch.last, &last),
    ] {
        io.read(lba, &mut block)?;
        if &block != pattern {
            return Err(b"NVMe write fixture signature or guard-sector mismatch");
        }
    }
    Ok(())
}

#[cfg(all(
    feature = "nvme-write-self-test",
    not(feature = "ext4-write-self-test"),
    not(feature = "ext4-journal-self-test"),
    not(feature = "nvme-trim-self-test")
))]
fn verify_scratch_write(
    io: &mut BlockIo<'_>,
    scratch: gpt::Partition,
) -> Result<(), &'static [u8]> {
    let expected = core::array::from_fn(|index| (index as u8).wrapping_mul(67) ^ 0x3c);
    io.write(scratch.first + 1, &expected)?;
    io.flush()?;
    check_scratch(io, scratch, &expected)?;
    serial::write(b"sysVoid: native NVMe write, flush, and guard-sector readback verified\r\n");
    Ok(())
}

#[cfg(all(
    feature = "ext4-write-self-test",
    not(feature = "ext4-journal-self-test"),
    not(feature = "nvme-trim-self-test")
))]
fn verify_ext4_overwrite(
    io: &mut BlockIo<'_>,
    root: gpt::Partition,
    scratch: gpt::Partition,
    mut original: [u8; 8193],
) -> Result<(), &'static [u8]> {
    const FILE_SECTOR: u32 = 8;
    const OFFSET: usize = FILE_SECTOR as usize * BLOCK_SIZE;
    let target = ext4::existing_file_sector(root, b"SYSVOID.TXT", FILE_SECTOR, |lba, block| {
        io.read(lba, block)
    })?;
    let mut previous = [0; BLOCK_SIZE];
    io.read(target, &mut previous)?;
    if previous != original[OFFSET..OFFSET + BLOCK_SIZE] {
        return Err(b"ext4 overwrite target did not match original file data");
    }
    let replacement = core::array::from_fn(|index| (index as u8).wrapping_mul(73) ^ 0x7e);
    io.write(target, &replacement)?;
    io.flush()?;

    original[OFFSET..OFFSET + BLOCK_SIZE].copy_from_slice(&replacement);
    let mut actual = [0; 8193];
    let size = ext4::read_root_file(root, b"SYSVOID.TXT", &mut actual, |lba, block| {
        io.read(lba, block)
    })?;
    if size != original.len() || actual != original {
        return Err(b"ext4 overwrite changed unexpected file bytes");
    }
    check_scratch(io, scratch, &[0x69; BLOCK_SIZE])?;
    serial::write(
        b"sysVoid: ext4 file sector overwrite, flush, and full file readback verified\r\n",
    );
    Ok(())
}

#[cfg(all(
    feature = "nvme-trim-self-test",
    not(feature = "ext4-journal-self-test"),
    not(feature = "ext4-trim-self-test")
))]
fn verify_scratch_trim(
    io: &mut BlockIo<'_>,
    scratch: gpt::Partition,
    limit: u32,
) -> Result<(), &'static [u8]> {
    const PAGE_SECTORS: u64 = (PAGE_SIZE / BLOCK_SIZE) as u64;
    if !scratch.first.is_multiple_of(PAGE_SECTORS)
        || scratch.last - scratch.first != 2 * PAGE_SECTORS
    {
        return Err(b"invalid NVMe TRIM fixture partition bounds");
    }
    let mut first = [0; BLOCK_SIZE];
    const SIGNATURE: &[u8] = b"SYSVOID NVME TRIM FIXTURE V1";
    first[..SIGNATURE.len()].copy_from_slice(SIGNATURE);
    let last = [0xd3; BLOCK_SIZE];
    let target = scratch.first + PAGE_SECTORS;
    let mut actual = [0; BLOCK_SIZE];
    for (lba, expected) in [(scratch.first, first), (scratch.last, last)] {
        io.read(lba, &mut actual)?;
        if actual != expected {
            return Err(b"NVMe TRIM fixture signature or guard mismatch");
        }
    }
    for lba in target..scratch.last {
        io.read(lba, &mut actual)?;
        if actual != [0x79; BLOCK_SIZE] {
            return Err(b"NVMe TRIM fixture payload mismatch");
        }
    }
    let commands = io.deallocate(target, PAGE_SECTORS as u32, limit)?;
    io.flush()?;
    for (lba, expected) in [(scratch.first, first), (scratch.last, last)] {
        io.read(lba, &mut actual)?;
        if actual != expected {
            return Err(b"NVMe TRIM changed a guard sector");
        }
    }
    serial::write(b"sysVoid: NVMe DSM deallocated only the TRIM fixture range; commands=");
    serial::write_hex(u64::from(commands));
    serial::write(b"\r\n");
    Ok(())
}

#[cfg(all(
    feature = "ext4-trim-self-test",
    not(feature = "ext4-journal-self-test")
))]
fn verify_ext4_trim(
    io: &mut BlockIo<'_>,
    root: gpt::Partition,
    scratch: gpt::Partition,
    limit: u32,
) -> Result<(), &'static [u8]> {
    const SIGNATURE: &[u8] = b"SYSVOID EXT4 TRIM FIXTURE V1";
    let mut marker = [0; BLOCK_SIZE];
    io.read(scratch.first, &mut marker)?;
    if !marker.starts_with(SIGNATURE) || marker[SIGNATURE.len()..].iter().any(|&byte| byte != 0) {
        return Err(b"ext4 TRIM fixture marker mismatch");
    }
    let mut request = [0; BLOCK_SIZE];
    io.read(scratch.first + 1, &mut request)?;
    if request[8..].iter().any(|&byte| byte != 0) {
        return Err(b"ext4 TRIM fixture request is malformed");
    }
    let candidate = u64::from_le_bytes(request[..8].try_into().unwrap());
    let lba = ext4::free_block_lba(root, candidate, |lba, buffer| io.read(lba, buffer))?;
    let sectors = (PAGE_SIZE / BLOCK_SIZE) as u32;
    for index in 0..u64::from(sectors) {
        io.read(lba + index, &mut request)?;
        if request != [0x79; BLOCK_SIZE] {
            return Err(b"ext4 TRIM fixture free block has unexpected contents");
        }
    }
    io.deallocate(lba, sectors, limit)?;
    io.flush()?;
    serial::write(
        b"sysVoid: NVMe deallocated an ext4 block verified free by its allocation bitmap\r\n",
    );
    Ok(())
}

#[cfg(all(
    feature = "file-syscall-self-test",
    not(feature = "exception-self-test")
))]
struct FileTest<'a> {
    image: &'a [u8],
    timer: bool,
    display: Option<crate::framebuffer::Framebuffer>,
    #[cfg(feature = "usb-input-self-test")]
    input: Option<crate::usb::Controller>,
}
fn run_storage_probe(
    registers: &Registers,
    frames: &mut FrameAllocator,
    #[cfg(all(
        feature = "file-syscall-self-test",
        not(feature = "exception-self-test")
    ))]
    file_test: Option<FileTest<'_>>,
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
    let mut data = dma_page(frames)?;
    let queue_size = u32::from(DEPTH - 1);
    registers.write(AQA, queue_size << 16 | queue_size);
    registers.write64(ASQ, admin.sq.address());
    registers.write64(ACQ, admin.cq.address());
    fence(Ordering::SeqCst);
    registers.write(CC, (4 << 20) | (6 << 16) | 1);
    registers.wait_ready(true)?;

    #[cfg(all(
        feature = "nvme-write-self-test",
        any(
            not(feature = "ext4-journal-self-test"),
            feature = "ext4-journal-write-self-test"
        )
    ))]
    {
        // Identify Controller (CNS 1). Arm writes only for the named QEMU fixture.
        admin.submit(registers, command(0x06, 0, data.address(), 1, 0))?;
        let serial: [u8; 20] = core::array::from_fn(|index| read_byte(&data, index + 4));
        const EXPECTED: &[u8] = b"sysvoid-write-test";
        if !serial.starts_with(EXPECTED)
            || serial[EXPECTED.len()..]
                .iter()
                .any(|&byte| byte != b' ' && byte != 0)
        {
            return Err(b"NVMe controller is not the named write fixture");
        }
    }

    #[cfg(all(
        feature = "nvme-trim-self-test",
        not(feature = "ext4-journal-self-test")
    ))]
    let trim_limit = {
        // Inspect ONCS before replacing the Identify Controller response.
        if read_byte(&data, 520) & (1 << 2) == 0 {
            return Err(b"NVMe controller does not advertise Dataset Management");
        }
        // CNS 06h, CSI 0: NVM I/O command-set-specific Identify Controller.
        admin.submit(registers, command(0x06, 0, data.address(), 6, 0))?;
        let range_limit =
            u32::from_le_bytes(core::array::from_fn(|index| read_byte(&data, index + 4)));
        let total_limit =
            u64::from_le_bytes(core::array::from_fn(|index| read_byte(&data, index + 8)));
        [u64::from(range_limit), total_limit]
            .into_iter()
            .filter(|&limit| limit != 0)
            .fold(u64::from(u32::MAX), u64::min) as u32
    };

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

    let mut blocks = BlockIo {
        registers,
        queue: &mut io,
        data: &mut data,
        blocks: nsze,
    };
    let mut read_block = |lba, buffer: &mut [u8; BLOCK_SIZE]| blocks.read(lba, buffer);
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
    #[cfg(feature = "ext4-mutation-self-test")]
    if true {
        #[cfg(all(
            feature = "nvme-trim-self-test",
            not(feature = "ext4-journal-self-test")
        ))]
        let limit = Some(trim_limit);
        #[cfg(not(all(
            feature = "nvme-trim-self-test",
            not(feature = "ext4-journal-self-test")
        )))]
        let limit = None;
        #[cfg(all(
            feature = "file-syscall-self-test",
            not(feature = "exception-self-test")
        ))]
        if let Some(test) = file_test {
            return verify_file_calls(
                &mut blocks,
                root,
                partitions,
                limit,
                frames,
                test.image,
                test.timer,
                test.display,
                #[cfg(feature = "usb-input-self-test")]
                test.input,
            );
        }
        return verify_mutations(&mut blocks, root, partitions, limit);
    }
    #[cfg(all(
        feature = "ext4-journal-self-test",
        not(feature = "ext4-journal-write-self-test")
    ))]
    verify_journal(root, &mut read_block, &mut [0; 8193])?;

    #[cfg(feature = "ext4-journal-write-self-test")]
    {
        let scratch = write_fixture_partition(partitions)?;
        check_scratch(&mut blocks, scratch, &[0x69; BLOCK_SIZE])?;
        let mut file = [0; 8193];
        let recovery = verify_journal(root, |lba, block| blocks.read(lba, block), &mut file)?;
        #[cfg(feature = "ext4-journal-publish-self-test")]
        publish_journal(&mut blocks, &recovery)?;
        #[cfg(not(feature = "ext4-journal-publish-self-test"))]
        match recovery.replay {
            crate::jbd2::Replay::Committed(sequence) => {
                let data = file[PAGE_SIZE..2 * PAGE_SIZE].try_into().unwrap();
                write_and_verify_page(&mut blocks, recovery.data_lba, data)?;
                check_scratch(&mut blocks, scratch, &[0x69; BLOCK_SIZE])?;
                serial::write(b"sysVoid: JBD2 home block flushed, recovery marker retained\r\n");

                #[cfg(feature = "ext4-journal-retire-self-test")]
                retire_journal(&mut blocks, root, &recovery, sequence)?;
                #[cfg(not(feature = "ext4-journal-retire-self-test"))]
                let _ = sequence;
            }
            #[cfg(feature = "ext4-journal-retire-self-test")]
            crate::jbd2::Replay::Empty => {
                serial::write(b"sysVoid: ext4 resumed after journal retirement\r\n");
                finish_recovery(&mut blocks, root)?;
            }
            crate::jbd2::Replay::Uncommitted => {
                return Err(b"NVMe checkpoint fixture has no committed transaction");
            }
        }
    }
    #[cfg(not(feature = "ext4-journal-self-test"))]
    {
        let mut file = [0; 8193];
        let count = ext4::read_root_file(root, b"SYSVOID.TXT", &mut file, &mut read_block)?;
        if count != file.len()
            || !file.iter().copied().enumerate().all(|(index, byte)| {
                byte == (index as u8).wrapping_mul(41) ^ (index / 4096) as u8 ^ 0x5a
            })
        {
            return Err(b"ext4 file did not match the QEMU fixture");
        }
        serial::write(
            b"sysVoid: native NVMe read all 8193 bytes of SYSVOID.TXT from checksummed ext4\r\n",
        );

        let mut nested = [0; 8193];
        let count = ext4::read_root_file(
            root,
            b"system/config/probe.dat",
            &mut nested,
            |lba, buffer| blocks.read(lba, buffer),
        )?;
        if count != file.len() || nested != file {
            return Err(b"ext4 nested file contents differ from the reference file");
        }
        serial::write(b"sysVoid: ext4 resolved and read system/config/probe.dat\r\n");

        #[cfg(all(
            feature = "nvme-write-self-test",
            not(feature = "ext4-journal-self-test")
        ))]
        {
            let scratch = write_fixture_partition(partitions)?;
            #[cfg(feature = "ext4-trim-self-test")]
            verify_ext4_trim(&mut blocks, root, scratch, trim_limit)?;
            #[cfg(all(feature = "nvme-trim-self-test", not(feature = "ext4-trim-self-test")))]
            verify_scratch_trim(
                &mut blocks,
                scratch,
                if cfg!(feature = "nvme-trim-split-self-test") {
                    trim_limit.min(2)
                } else {
                    trim_limit
                },
            )?;
            #[cfg(not(feature = "nvme-trim-self-test"))]
            {
                check_scratch(&mut blocks, scratch, &[0x69; BLOCK_SIZE])?;
                #[cfg(feature = "ext4-write-self-test")]
                verify_ext4_overwrite(&mut blocks, root, scratch, file)?;
                #[cfg(not(feature = "ext4-write-self-test"))]
                verify_scratch_write(&mut blocks, scratch)?;
            }
        }
    }

    Ok(())
}

#[cfg(all(
    feature = "nvme-write-self-test",
    any(
        not(feature = "ext4-journal-self-test"),
        feature = "ext4-journal-write-self-test"
    )
))]
fn write_fixture_partition(partitions: gpt::Partitions) -> Result<gpt::Partition, &'static [u8]> {
    let scratch = partitions
        .scratch
        .ok_or(b"GPT has no usable NVMe write fixture partition" as &[u8])?;
    let expected_span = if cfg!(all(
        feature = "nvme-trim-self-test",
        not(feature = "ext4-journal-self-test"),
        not(feature = "ext4-mutation-self-test")
    )) {
        16
    } else {
        2
    };
    if scratch.last - scratch.first != expected_span
        || partitions.efi.is_none_or(|efi| scratch.first <= efi.last)
        || partitions
            .linux
            .is_none_or(|root| scratch.first <= root.last)
    {
        return Err(b"invalid NVMe write fixture partition bounds");
    }
    Ok(scratch)
}

#[cfg(feature = "ext4-journal-write-self-test")]
fn write_and_verify_page(
    io: &mut BlockIo<'_>,
    lba: u64,
    data: &[u8; PAGE_SIZE],
) -> Result<(), &'static [u8]> {
    io.write_page(lba, data)?;
    io.flush()?;
    for (index, expected) in data.chunks_exact(BLOCK_SIZE).enumerate() {
        let mut actual = [0; BLOCK_SIZE];
        io.read(lba + index as u64, &mut actual)?;
        if actual != expected {
            return Err(b"JBD2 page readback mismatch");
        }
    }
    Ok(())
}

#[cfg(all(
    feature = "ext4-journal-retire-self-test",
    not(feature = "ext4-journal-publish-self-test")
))]
fn read_page(
    io: &mut BlockIo<'_>,
    lba: u64,
    page: &mut [u8; PAGE_SIZE],
) -> Result<(), &'static [u8]> {
    for (index, sector) in page.as_chunks_mut::<BLOCK_SIZE>().0.iter_mut().enumerate() {
        io.read(lba + index as u64, sector)?;
    }
    Ok(())
}

#[cfg(all(
    feature = "ext4-journal-retire-self-test",
    not(feature = "ext4-journal-publish-self-test")
))]
fn retire_journal(
    io: &mut BlockIo<'_>,
    root: gpt::Partition,
    recovery: &ext4::JournalRecovery,
    sequence: u32,
) -> Result<(), &'static [u8]> {
    if recovery.journal_lba == root.first || recovery.journal_lba == recovery.data_lba {
        return Err(b"JBD2 retirement would overlap another checkpoint block");
    }
    let mut page = [0; PAGE_SIZE];
    read_page(io, recovery.journal_lba, &mut page)?;
    crate::jbd2::retire_header(&mut page, sequence);
    write_and_verify_page(io, recovery.journal_lba, &page)?;
    serial::write(b"sysVoid: JBD2 journal retired, ext4 recovery flag retained\r\n");
    if cfg!(feature = "ext4-journal-retire-interrupt-self-test") {
        crate::halt();
    }
    finish_recovery(io, root)
}

#[cfg(all(
    feature = "ext4-journal-retire-self-test",
    not(feature = "ext4-journal-publish-self-test")
))]
fn finish_recovery(io: &mut BlockIo<'_>, root: gpt::Partition) -> Result<(), &'static [u8]> {
    let mut page = [0; PAGE_SIZE];
    read_page(io, root.first, &mut page)?;
    ext4::clear_recovery_flag(&mut page)?;
    write_and_verify_page(io, root.first, &page)?;
    let mut file = [0; 8193];
    let size = ext4::read_root_file(root, b"SYSVOID.TXT", &mut file, |lba, block| {
        io.read(lba, block)
    })?;
    if size != file.len() {
        return Err(b"ext4 clean file has unexpected length");
    }
    check_recovered_file(&file, true)?;
    serial::write(b"sysVoid: ext4 recovery flag cleared and flushed\r\n");
    Ok(())
}

#[cfg(feature = "ext4-journal-self-test")]
fn verify_journal(
    root: gpt::Partition,
    read: impl FnMut(u64, &mut [u8; BLOCK_SIZE]) -> Result<(), &'static [u8]>,
    file: &mut [u8; 8193],
) -> Result<ext4::JournalRecovery, &'static [u8]> {
    use crate::jbd2::Replay;
    let recovery = ext4::read_journal_fixture(root, file, read)?;
    let replayed = !matches!(recovery.replay, Replay::Uncommitted);
    check_recovered_file(file, replayed)?;
    match recovery.replay {
        Replay::Committed(sequence) => {
            let _ = (sequence, recovery.data_lba);
            serial::write(b"sysVoid: JBD2 recovered committed file data in memory\r\n");
        }
        Replay::Uncommitted => serial::write(b"sysVoid: JBD2 ignored uncommitted file data\r\n"),
        #[cfg(feature = "ext4-journal-retire-self-test")]
        Replay::Empty => {}
    }
    Ok(recovery)
}

#[cfg(feature = "ext4-journal-self-test")]
fn check_recovered_file(file: &[u8; 8193], replayed: bool) -> Result<(), &'static [u8]> {
    for (index, &byte) in file.iter().enumerate() {
        let expected = if cfg!(feature = "ext4-journal-multi-self-test") && replayed && index < 4096
        {
            if index < 4 {
                [0xc0, 0x3b, 0x39, 0x98][index]
            } else {
                0x91
            }
        } else if replayed && (4096..8192).contains(&index) {
            (index as u8).wrapping_mul(79) ^ 0x33
        } else {
            (index as u8).wrapping_mul(41) ^ (index / 4096) as u8 ^ 0x5a
        };
        if byte != expected {
            return Err(b"JBD2 recovered file did not match its expected contents");
        }
    }
    Ok(())
}

#[cfg_attr(feature = "file-syscall-self-test", allow(dead_code))]
pub fn verify_read(frames: &mut FrameAllocator, bar: Option<usize>) {
    let Some(base) = bar else {
        serial::write(b"sysVoid: QEMU NVMe probe found no supported controller\r\n");
        crate::halt();
    };
    let registers = Registers(base);
    let result = run_storage_probe(
        &registers,
        frames,
        #[cfg(all(
            feature = "file-syscall-self-test",
            not(feature = "exception-self-test")
        ))]
        None,
    );
    // The allocator retains all DMA pages, including after errors.
    let stopped = registers.disable();
    if let Err(reason) = result.and(stopped) {
        serial::write(b"sysVoid: NVMe probe failed: ");
        serial::write(reason);
        serial::write(b"\r\n");
        crate::halt();
    }
}

#[cfg(feature = "ext4-journal-publish-self-test")]
fn publish_journal(
    io: &mut BlockIo<'_>,
    recovery: &ext4::JournalRecovery,
) -> Result<(), &'static [u8]> {
    if !matches!(recovery.replay, crate::jbd2::Replay::Uncommitted) {
        return Err(b"JBD2 publish requires an empty disposable log");
    }
    let plan = &recovery.publish;
    let mut pages = [[0; PAGE_SIZE]; 2];
    // Do not overwrite an existing log, even if it has no valid commit.
    for &slot in &plan.slots {
        for index in 0..8 {
            let mut sector = [0; BLOCK_SIZE];
            io.read(slot + index, &mut sector)?;
            if sector.iter().any(|&byte| byte != 0) {
                return Err(b"JBD2 publish fixture log is not empty");
            }
        }
    }
    for (index, byte) in pages[0].iter_mut().enumerate() {
        *byte = (index as u8).wrapping_mul(79) ^ 0x33;
    }
    pages[1].fill(0x91);
    pages[1][..4].copy_from_slice(&0xc03b_3998_u32.to_be_bytes());
    let mut stored = [[0; PAGE_SIZE]; 2];
    let mut descriptor = [0; PAGE_SIZE];
    let mut commit = [0; PAGE_SIZE];
    crate::jbd2::encode_transaction(
        &plan.uuid,
        plan.sequence,
        &plan.targets[..plan.count],
        &pages[..plan.count],
        &mut stored[..plan.count],
        &mut descriptor,
        &mut commit,
    )?;
    io.write_page(plan.slots[0], &descriptor)?;
    for (index, block) in stored[..plan.count].iter().enumerate() {
        io.write_page(plan.slots[index + 1], block)?;
    }
    io.flush()?;
    serial::write(b"sysVoid: JBD2 new descriptor and data flushed before commit\r\n");
    if cfg!(feature = "ext4-journal-prepare-self-test") {
        crate::halt();
    }
    write_and_verify_page(io, plan.slots[plan.count + 1], &commit)?;
    serial::write(b"sysVoid: JBD2 new commit record flushed\r\n");
    crate::halt();
}

#[cfg(feature = "ext4-mutation-self-test")]
struct MountedNvme<'a, 'b> {
    io: &'a mut BlockIo<'b>,
    partition: gpt::Partition,
    trim_limit: Option<u32>,
}

#[cfg(feature = "ext4-mutation-self-test")]
impl ext4::write::Device for MountedNvme<'_, '_> {
    fn sectors(&self) -> u64 {
        self.partition.last - self.partition.first + 1
    }
    fn read_sector(&mut self, lba: u64, out: &mut [u8; 512]) -> Result<(), &'static [u8]> {
        if lba >= self.sectors() {
            return Err(b"filesystem read exceeds partition");
        }
        self.io.read(self.partition.first + lba, out)
    }
    fn read_page(&mut self, block: u64, out: &mut [u8; 4096]) -> Result<(), &'static [u8]> {
        if block
            .checked_add(1)
            .and_then(|n| n.checked_mul(8))
            .is_none_or(|end| end > self.sectors())
        {
            return Err(b"filesystem page read exceeds partition");
        }
        self.io.read_page(self.partition.first + block * 8, out)
    }
    fn write_page(&mut self, block: u64, data: &[u8; 4096]) -> Result<(), &'static [u8]> {
        if block
            .checked_add(1)
            .and_then(|n| n.checked_mul(8))
            .is_none_or(|end| end > self.sectors())
        {
            return Err(b"filesystem write exceeds partition");
        }
        self.io.write_page(self.partition.first + block * 8, data)
    }
    fn supports_discard(&self) -> bool {
        cfg!(all(
            feature = "nvme-trim-self-test",
            not(feature = "ext4-journal-self-test")
        )) && self.trim_limit.is_some()
    }
    fn discard(&mut self, first: u64, count: u64) -> Result<(), &'static [u8]> {
        if first
            .checked_add(count)
            .and_then(|n| n.checked_mul(8))
            .is_none_or(|end| end > self.sectors())
        {
            return Err(b"filesystem discard exceeds partition");
        }
        #[cfg(all(
            feature = "nvme-trim-self-test",
            not(feature = "ext4-journal-self-test")
        ))]
        {
            let sectors = u32::try_from(count.checked_mul(8).ok_or(b"discard overflow" as &[u8])?)
                .map_err(|_| b"discard is too large" as &[u8])?;
            self.io.deallocate(
                self.partition.first + first * 8,
                sectors,
                self.trim_limit.ok_or(b"discard unsupported" as &[u8])?,
            )?;
            Ok(())
        }
        #[cfg(not(all(
            feature = "nvme-trim-self-test",
            not(feature = "ext4-journal-self-test")
        )))]
        Err(b"discard unsupported")
    }
    fn flush(&mut self) -> Result<(), &'static [u8]> {
        self.io.flush()
    }
}

#[cfg(feature = "ext4-mutation-self-test")]
fn verify_mutations(
    io: &mut BlockIo<'_>,
    root: gpt::Partition,
    partitions: gpt::Partitions,
    trim_limit: Option<u32>,
) -> Result<(), &'static [u8]> {
    let scratch = write_fixture_partition(partitions)?;
    check_scratch(io, scratch, &[0x69; 512])?;
    let mut mounted = MountedNvme {
        io,
        partition: root,
        trim_limit,
    };
    let mut cached = crate::block_cache::Cached::new(&mut mounted);
    let mut fs = ext4::write::Filesystem::open(&mut cached)?;
    const NOW: u32 = 1_796_342_400;
    {
        let mut mount = crate::access::Mount::new(&mut fs, false);
        crate::storage_setup::verify_record_roundtrip(&mut mount, NOW)?;
    }
    fs.create(b"native.dat", false, 1000, 1000, 0o600, NOW)?;
    fs.create(b"users", true, 1000, 1000, 0o700, NOW)?;
    let attributes = fs.metadata(b"native.dat")?;
    if attributes.uid != 1000
        || attributes.gid != 1000
        || attributes.mode != 0o600
        || attributes.directory
        || attributes.links != 1
        || attributes.size != 0
    {
        return Err(b"native inode ownership or permissions did not persist");
    }
    fs.set_metadata(b"native.dat", 1001, 1002, 0o640, NOW)?;
    if fs.metadata(b"native.dat")?.uid != 1001 {
        return Err(b"native ownership update failed");
    }
    fs.write_at(b"native.dat", 0, &[0x73; 4096], NOW)?;
    fs.write_at(b"native.dat", 4096, &[0x47; 4096], NOW)?;
    fs.rename(b"native.dat", b"users/native.dat", NOW)?;
    let mut entries = 0;
    let mut listed_file = false;
    fs.read_dir(b"users", 0, |entry| {
        entries += 1;
        if entry.name == b"native.dat" && entry.inode >= 11 && entry.file_type == 1 {
            listed_file = true;
        }
        true
    })?;
    if entries != 3 || !listed_file {
        return Err(b"native directory enumeration failed");
    }
    let mut contents = [0; 8192];
    if fs.read(b"users/native.dat", 0, &mut contents)? != 8192
        || contents[..4096] != [0x73; 4096]
        || contents[4096..] != [0x47; 4096]
    {
        return Err(b"native filesystem API readback mismatch");
    }
    fs.truncate(b"users/native.dat", 37, NOW)?;
    if fs.len(b"users/native.dat")? != 37 {
        return Err(b"native truncate failed");
    }
    fs.remove(b"users/native.dat", NOW)?;
    fs.remove(b"users", NOW)?;
    fs.create(b"fragment.dat", false, 1000, 1000, 0o600, NOW)?;
    fs.create(b"spacer.dat", false, 1000, 1000, 0o600, NOW)?;
    for index in 0..8 {
        fs.write_at(b"fragment.dat", index * 4096, &[0x51; 4096], NOW)?;
        fs.write_at(b"spacer.dat", index * 4096, &[0x82; 4096], NOW)?;
    }
    fs.link(b"fragment.dat", b"alias.dat", NOW)?;
    if fs.metadata(b"fragment.dat")?.links != 2 {
        return Err(b"native hard-link creation failed");
    }
    fs.remove(b"fragment.dat", NOW)?;
    if fs.metadata(b"alias.dat")?.links != 1 {
        return Err(b"native unlink released a live hard link");
    }
    fs.rename(b"alias.dat", b"spacer.dat", NOW)?;
    let mut fragmented = [0; 32768];
    if fs.read(b"spacer.dat", 0, &mut fragmented)? != fragmented.len()
        || fragmented.iter().any(|&byte| byte != 0x51)
    {
        return Err(b"native external extent read or replacement failed");
    }
    fs.truncate(b"spacer.dat", 77, NOW)?;
    if fs.len(b"spacer.dat")? != 77 {
        return Err(b"native extent conversion after truncate failed");
    }
    fs.remove(b"spacer.dat", NOW)?;
    serial::write(
        b"sysVoid: external extent growth read replacement truncate release verified\r\n",
    );
    fs.create(b"sparse.dat", false, 1000, 1000, 0o600, NOW)?;
    for index in [10, 2, 18, 6, 14] {
        fs.write_at(b"sparse.dat", index * 4096, &[0x93; 4096], NOW)?;
    }
    let mut hole = [0xff; 4096];
    if fs.read(b"sparse.dat", 0, &mut hole)? != hole.len() || hole.iter().any(|&byte| byte != 0) {
        return Err(b"native leading sparse hole did not read as zero");
    }
    let large = (1_u64 << 32) + 5;
    fs.truncate(b"sparse.dat", large, NOW)?;
    fs.write_at(b"sparse.dat", large, &[0x79; 37], NOW)?;
    let mut high = [0xff; 42];
    if fs.read(b"sparse.dat", 1_u64 << 32, &mut high)? != high.len()
        || high[..5] != [0; 5]
        || high[5..] != [0x79; 37]
    {
        return Err(b"native 64-bit sparse read or write failed");
    }
    fs.truncate(b"sparse.dat", 17_001, NOW)?;
    fs.remove(b"sparse.dat", NOW)?;
    serial::write(b"sysVoid: sparse holes zero exposure and 64-bit writes verified\r\n");
    fs.create(b"private", true, 1000, 1000, 0o700, NOW)?;
    let alice = crate::access::Credentials::new(1000, 1000, &[2000], 0o077)?;
    let bob = crate::access::Credentials::new(1001, 1001, &[], 0o022)?;
    let administrator = crate::access::Credentials::new(0, 0, &[], 0o077)?;
    {
        let mut mount = crate::access::Mount::new(&mut fs, false);
        let mut user = mount.access(&alice);
        user.create(b"private/notes", false, 0o666, NOW)?;
        user.write_at(b"private/notes", 0, b"local account data", NOW)?;
        if user.metadata(b"private/notes")?.mode != 0o600 {
            return Err(b"native creation mask failed");
        }
        user.chown(b"private/notes", 1000, 2000, NOW)?;
        user.chmod(b"private/notes", 0o640, NOW)?;
        let mut listed = false;
        user.read_dir(b"private", 0, |entry| {
            listed |= entry.name == b"notes";
            true
        })?;
        if !listed {
            return Err(b"native authorized directory listing failed");
        }
    }
    {
        let mut mount = crate::access::Mount::new(&mut fs, false);
        let mut other = mount.access(&bob);
        let mut untouched = [0xcc; 18];
        if other.read(b"private/notes", 0, &mut untouched).is_ok()
            || untouched != [0xcc; 18]
            || other.write_at(b"private/notes", 0, b"stolen", NOW).is_ok()
            || other.remove(b"private/notes", NOW).is_ok()
            || other.trim_if_due(u64::from(NOW)).is_ok()
        {
            return Err(b"native per-user access denial failed");
        }
    }
    {
        let mut mount = crate::access::Mount::new(&mut fs, true);
        let mut readonly = mount.access(&administrator);
        let mut contents = [0; 18];
        if readonly.read(b"private/notes", 0, &mut contents)? != 18
            || &contents != b"local account data"
            || readonly.truncate(b"private/notes", 0, NOW).is_ok()
        {
            return Err(b"native read-only mount enforcement failed");
        }
    }
    {
        let mut mount = crate::access::Mount::new(&mut fs, false);
        let mut user = mount.access(&alice);
        user.link(b"private/notes", b"private/alias", NOW)?;
        user.rename(b"private/alias", b"private/renamed", NOW)?;
        user.remove(b"private/notes", NOW)?;
        user.truncate(b"private/renamed", 7, NOW)?;
        user.remove(b"private/renamed", NOW)?;
    }
    {
        use crate::access::{OpenMode, Seek};
        let mut mount = crate::access::Mount::new(&mut fs, false);
        let descriptors = {
            let mut user = mount.task_access(1, &alice)?;
            user.create(b"private/held", false, 0o600, NOW)?;
            let rw = user.open(b"private/held", OpenMode::ReadWrite)?;
            user.write_file(rw, b"handle-", NOW)?;
            [
                rw,
                user.open(b"private/held", OpenMode::Read)?,
                user.open(b"private/held", OpenMode::Write)?,
                user.open(b"private/held", OpenMode::Append)?,
                user.open(b"private/held", OpenMode::ReadAppend)?,
            ]
        };
        {
            let mut other_task = mount.task_access(2, &alice)?;
            let mut untouched = [0xcc; 7];
            if other_task.read_file(descriptors[0], &mut untouched).is_ok()
                || untouched != [0xcc; 7]
            {
                return Err(b"native handle crossed task identities");
            }
        }
        {
            let mut user = mount.task_access(1, &alice)?;
            user.rename(b"private/held", b"private/moved", NOW)?;
            user.remove(b"private/moved", NOW)?;
            let held = user.file_metadata(descriptors[0])?;
            if held.links != 0 || held.size != 7 {
                return Err(b"native unlinked handle metadata failed");
            }
            user.seek_file(descriptors[3], Seek::Start(0))?;
            user.write_file(descriptors[3], b"tail", NOW)?;
            user.sync_file(descriptors[3])?;
            user.seek_file(descriptors[0], Seek::Start(0))?;
            let mut contents = [0; 11];
            if user.read_file(descriptors[0], &mut contents)? != 11 || &contents != b"handle-tail" {
                return Err(b"native open-unlinked handle or append failed");
            }
            user.truncate_file(descriptors[0], 7, NOW)?;
            user.seek_file(descriptors[4], Seek::End(-2))?;
            user.seek_file(descriptors[4], Seek::Current(-1))?;
            let mut suffix = [0; 3];
            if user.read_file(descriptors[4], &mut suffix)? != 3 || &suffix != b"le-" {
                return Err(b"native open-unlinked truncate or seek failed");
            }
            if user.write_file(descriptors[1], b"denied", NOW).is_ok()
                || user.read_file(descriptors[2], &mut suffix).is_ok()
            {
                return Err(b"native handle rights were widened");
            }
            user.close_file(descriptors[0])?;
            if user.read_file(descriptors[0], &mut suffix).is_ok() {
                return Err(b"native closed handle remained valid");
            }
            user.close_task()?;
        }
        if mount.open_handles() != 0 {
            return Err(b"native task teardown left open handles");
        }
    }
    fs.remove(b"private", NOW)?;
    serial::write(
        b"sysVoid: task-owned handles retained renamed and unlinked inodes until close\r\n",
    );
    serial::write(b"sysVoid: credential-bound file access and read-only mounts verified\r\n");
    if trim_limit.is_some() {
        let mut mount = crate::access::Mount::new(&mut fs, false);
        let mut system = mount.access(&administrator);
        match system.trim_if_due(u64::from(NOW))? {
            ext4::write::TrimOutcome::Completed { blocks } if blocks > 0 => {}
            _ => return Err(b"no free filesystem ranges were discarded"),
        }
        if system.trim_if_due(u64::from(NOW) + 1)? != ext4::write::TrimOutcome::NotDue {
            return Err(b"filesystem maintenance repeated before its deadline");
        }
        serial::write(
            b"sysVoid: filesystem free ranges trimmed while allocation held exclusively\r\n",
        );
    } else if fs.trim().is_ok() {
        return Err(b"unexpected discard support in the mutation adapter");
    }
    {
        let mut mount = crate::access::Mount::new(&mut fs, false);
        crate::storage_setup::prepare(&mut mount, NOW)?;
    }
    {
        let mut mount = crate::access::Mount::new(&mut fs, false);
        let mut maintenance = crate::storage_setup::Maintenance::new();
        if maintenance.run(&mut mount, u64::from(NOW), false)?
            != crate::storage_setup::MaintenanceResult::Busy
        {
            return Err(b"busy storage maintenance ran unexpectedly");
        }
        maintenance.run(&mut mount, u64::from(NOW), true)?;
        if maintenance.run(&mut mount, u64::from(NOW) + 1, true)?
            != crate::storage_setup::MaintenanceResult::Throttled
        {
            return Err(b"storage maintenance throttle failed");
        }
        crate::storage_setup::verify_record_contents(&mut mount)?;
    }
    fs.remove(b"system/accounts/storage-probe", NOW)?;
    fs.sync()?;
    drop(fs);
    {
        let mut readonly = ext4::write::Filesystem::open_read_only(&mut cached)?;
        if !readonly.is_read_only() || readonly.len(b"SYSVOID.TXT")? != 8193 {
            return Err(b"native read-only remount failed");
        }
        let mut mount = crate::access::Mount::new(&mut readonly, false);
        crate::storage_setup::verify(&mut mount)?;
        let mut system = mount.access(&administrator);
        if system.create(b"readonly-probe", false, 0o600, NOW).is_ok() {
            return Err(b"native session weakened a read-only filesystem");
        }
    }
    drop(cached);
    check_scratch(io, scratch, &[0x69; 512])?;
    serial::write(
        b"sysVoid: journaled create mkdir grow rename read truncate unlink rmdir passed\r\n",
    );
    Ok(())
}

#[cfg(all(
    feature = "file-syscall-self-test",
    not(feature = "exception-self-test")
))]
pub fn verify_files(
    frames: &mut FrameAllocator,
    bar: Option<usize>,
    image: &[u8],
    timer: bool,
    display: Option<crate::framebuffer::Framebuffer>,
    #[cfg(feature = "usb-input-self-test")] input: Option<crate::usb::Controller>,
) {
    let Some(base) = bar else {
        serial::write(b"sysVoid: missing file-test NVMe controller\r\n");
        crate::halt();
    };
    let registers = Registers(base);
    let result = run_storage_probe(
        &registers,
        frames,
        Some(FileTest {
            image,
            timer,
            display,
            #[cfg(feature = "usb-input-self-test")]
            input,
        }),
    );
    let stopped = registers.disable();
    if stopped.is_ok() {
        serial::write(b"sysVoid: file-call NVMe controller quiesced\r\n");
    }
    if let Err(reason) = result.and(stopped) {
        serial::write(b"sysVoid: file syscall test failed: ");
        serial::write(reason);
        serial::write(b"\r\n");
        crate::halt();
    }
    if !crate::kernel_stack::verify() {
        serial::write(b"sysVoid: file-call stack guard failed\r\n");
        crate::halt();
    }
    #[cfg(not(feature = "account-ui-self-test"))]
    serial::write(b"sysVoid: ring-3 file calls finished with task cleanup and quiesced NVMe\r\n");
    #[cfg(feature = "account-ui-self-test")]
    serial::write(b"sysVoid: graphical account workflow finished and NVMe quiesced\r\n");
}
#[cfg(all(
    feature = "file-syscall-self-test",
    not(feature = "exception-self-test")
))]
fn verify_file_calls(
    io: &mut BlockIo<'_>,
    root: gpt::Partition,
    partitions: gpt::Partitions,
    trim_limit: Option<u32>,
    frames: &mut FrameAllocator,
    image: &[u8],
    timer: bool,
    _display: Option<crate::framebuffer::Framebuffer>,
    #[cfg(feature = "usb-input-self-test")] input: Option<crate::usb::Controller>,
) -> Result<(), &'static [u8]> {
    #[cfg(all(feature = "win32-disk-self-test", not(feature = "win32-desktop-self-test")))]
    return verify_win32_disk(io, root, partitions, trim_limit, frames, timer);
    #[cfg(any(not(feature = "win32-disk-self-test"), feature = "win32-desktop-self-test"))]
    {
    let scratch = write_fixture_partition(partitions)?;
    check_scratch(io, scratch, &[0x69; 512])?;
    let mut device = MountedNvme {
        io,
        partition: root,
        trim_limit,
    };
    let mut cached = crate::block_cache::Cached::new(&mut device);
    let mut fs = ext4::write::Filesystem::open(&mut cached)?;
    const NOW: u32 = 1_796_342_400;
    {
        let mut mount = crate::access::Mount::new(&mut fs, false);
        crate::storage_setup::verify_record_roundtrip(&mut mount, NOW)?;
    }
    #[cfg(feature = "account-ui-self-test")]
    {
        let _ = (image, timer);
        let mut display = _display.ok_or(&b"account UI requires a framebuffer"[..])?;
        let mut mount = crate::access::Mount::new(&mut fs, false);
        return crate::account_ui_boot::run(
            &mut mount,
            frames,
            &mut display,
            NOW,
            image,
            timer,
            #[cfg(feature = "usb-input-self-test")]
            input,
        );
    }
    #[cfg(not(feature = "account-ui-self-test"))]
    {
        fs.create(b"calls", true, 0, 0, 0o777, NOW)?;
        for (path, uid) in [(b"calls/user1.dat", 1000), (b"calls/user2.dat", 1001)] {
            fs.create(path, false, uid, uid, 0o600, NOW)?;
            fs.write_at(path, 0, b"seeddata", NOW)?;
        }
        {
            let mut mount = crate::access::Mount::new(&mut fs, false);
            #[cfg(feature = "accounts-self-test")]
            crate::account_boot::run(&mut mount, frames, image, timer, NOW)?;
            #[cfg(not(feature = "accounts-self-test"))]
            {
                let identities = [
                    (1, crate::access::Credentials::new(1000, 1000, &[], 0o077)?),
                    (2, crate::access::Credentials::new(1001, 1001, &[], 0o077)?),
                ];
                let mut service = crate::file_calls::Files::new(&mut mount, &identities, NOW)?;
                service.update_time(NOW);
                crate::userspace::run_with_service(frames, image, timer, &mut service)?;
                if service.successes[..16].iter().any(|&n| n == 0)
                    || service.faults < 8
                    || service.rejected < 4
                    || service.closed_tasks != 2
                    || service.maintenance_checks != 1
                    || service.handles_remaining() != 0
                {
                    return Err(b"incomplete guest file-call coverage or task cleanup");
                }
                #[cfg(feature = "file-fault-recovery-self-test")]
                serial::write(b"sysVoid: faulted task file handles and orphan reclaimed; peer cleanup verified\r\n");
            }
        }
        for path in [
            b"calls/user1.dat",
            b"calls/user2.dat",
            b"calls/move1.dat",
            b"calls/move2.dat",
        ] {
            if fs.metadata(path).is_ok() {
                return Err(b"guest file namespace cleanup failed");
            }
        }
        fs.remove(b"calls", NOW)?;
        {
            let mut mount = crate::access::Mount::new(&mut fs, false);
            crate::storage_setup::prepare(&mut mount, NOW)?;
        }
        {
            let mut mount = crate::access::Mount::new(&mut fs, false);
            let mut maintenance = crate::storage_setup::Maintenance::new();
            if maintenance.run(&mut mount, u64::from(NOW), false)?
                != crate::storage_setup::MaintenanceResult::Busy
            {
                return Err(b"busy storage maintenance ran unexpectedly");
            }
            maintenance.run(&mut mount, u64::from(NOW), true)?;
            if maintenance.run(&mut mount, u64::from(NOW) + 1, true)?
                != crate::storage_setup::MaintenanceResult::Throttled
            {
                return Err(b"storage maintenance throttle failed");
            }
            crate::storage_setup::verify_record_contents(&mut mount)?;
        }
        fs.remove(b"system/accounts/storage-probe", NOW)?;
        fs.sync()?;
        drop(fs);
        ext4::write::Filesystem::open_read_only(&mut cached)?;
        drop(cached);
        check_scratch(io, scratch, &[0x69; 512])?;
        Ok(())
    }
    }
}

#[cfg(all(feature = "win32-disk-self-test", not(feature = "exception-self-test")))]
fn verify_win32_disk(
    io: &mut BlockIo<'_>, root: gpt::Partition, partitions: gpt::Partitions,
    trim_limit: Option<u32>, frames: &mut FrameAllocator, timer: bool,
) -> Result<(), &'static [u8]> {
    let scratch = write_fixture_partition(partitions)?;
    check_scratch(io, scratch, &[0x69; 512])?;
    let mut device = MountedNvme { io, partition: root, trim_limit };
    let mut cached = crate::block_cache::Cached::new(&mut device);
    const NOW: u32 = 1_796_342_400;
    const DATA: &[u8] = b"sysVoid file\n";
    let admin = crate::access::Credentials::new(0,0,&[],0)?;
    {
        let mut fs = ext4::write::Filesystem::open(&mut cached)?;
        {
            let mut mount = crate::access::Mount::new(&mut fs, false);
            crate::storage_setup::prepare(&mut mount, NOW)?;
            let mut system = mount.access(&admin);
            // New disposable image only. Refuse pre-existing drive contents.
            for path in [b"win32" as &[u8], b"win32/windows", b"win32/windows/system32",
                b"win32/program files", b"win32/programdata", b"win32/users", b"win32/temp"] {
                system.create(path, true, 0o755, NOW)?;
            }
            system.create(b"win32/readme.txt", false, 0o644, NOW)?;
            if system.write_at(b"win32/readme.txt",0,DATA,NOW)? != DATA.len() {
                return Err(b"Win32 disk seed short write");
            }
        }
        fs.sync()?;
    }
    {
        let mut fs = ext4::write::Filesystem::open_read_only(&mut cached)?;
        let mut mount = crate::access::Mount::new(&mut fs, true);
        crate::storage_setup::verify(&mut mount)?;
        let identities = [
            (0x4601, crate::access::Credentials::new(1000,1000,&[],0o077)?),
            (0x4602, crate::access::Credentials::new(1001,1001,&[],0o077)?),
        ];
        // The original PE tasks are non-root and may only open the translated
        // read-only namespace. Raw native file syscalls are refused by dispatch.
        let mut service = crate::file_calls::Files::new(&mut mount,&identities,NOW)?;
        crate::userspace::run_win32_files(frames,timer,&mut service)?;
        if service.handles_remaining() != 0 || service.closed_tasks != 2
            || service.successes[0] != 2 || service.successes[1] != 6 || service.successes[4] != 1 {
            return Err(b"Win32 disk service counts or cleanup mismatch");
        }
        drop(service);
        let mut system = mount.access(&admin);
        let mut bytes = [0; DATA.len()];
        if system.read(b"win32/readme.txt",0,&mut bytes)? != DATA.len() || bytes != DATA
            || system.create(b"win32/readonly-probe",false,0o600,NOW).is_ok() {
            return Err(b"Win32 disk remount or read-only guard failed");
        }
    }
    #[cfg(feature = "win32-write-self-test")]
    {
        {
            let mut fs = ext4::write::Filesystem::open(&mut cached)?;
            {
                let mut mount = crate::access::Mount::new(&mut fs, false);
                let mut system = mount.access(&admin);
                for (path, uid) in [(b"win32/users/user1" as &[u8],1000), (b"win32/users/user2",1001)] {
                    system.create(path,true,0o700,NOW)?;
                    system.chown(path,uid,uid,NOW)?;
                }
                let identities = [
                    (0x4701, crate::access::Credentials::new(1000,1000,&[],0o077)?),
                    (0x4702, crate::access::Credentials::new(1001,1001,&[],0o077)?),
                ];
                let mut service = crate::file_calls::Files::new(&mut mount,&identities,NOW)?;
                crate::userspace::run_win32_write(frames,timer,&mut service)?;
                if service.handles_remaining() != 0 || service.closed_tasks != 2
                    || service.successes[2] != 2 || service.successes[11] != 2
                    || service.successes[1] != 4 || service.successes[4] != 6
                    || service.successes[0] != 4
                    || service.successes[3] != 6 || service.successes[9] != 2 {
                    return Err(b"Win32 write service counts or cleanup mismatch");
                }
            }
            fs.sync()?;
        }
        {
            let mut fs = ext4::write::Filesystem::open_read_only(&mut cached)?;
            let mut mount = crate::access::Mount::new(&mut fs,true);
            let mut system = mount.access(&admin);
            for (path, uid, id) in [(b"win32/users/user1/app/data.bin" as &[u8],1000,0x4701u32),
                (b"win32/users/user2/app/data.bin",1001,0x4702u32)] {
                let m = system.metadata(path)?;
                let mut bytes = [0;4];
                if m.uid != uid || m.gid != uid || m.mode != 0o600 || m.size != 4
                    || system.read(path,0,&mut bytes)? != 4 || bytes != id.to_le_bytes() {
                    return Err(b"Win32 persisted private file mismatch");
                }
            }
            for path in [b"win32/windows/denied" as &[u8], b"win32/users/user1/denied", b"win32/users/user2/denied",
                b"win32/users/user1/app/temp.bin", b"win32/users/user1/app/moved.bin",
                b"win32/users/user2/app/temp.bin", b"win32/users/user2/app/moved.bin"] {
                if !matches!(system.metadata(path), Err(e) if e == b"ext4 path entry is missing") {
                    return Err(b"Win32 write confinement failed");
                }
            }
        }
        serial::write(b"sysVoid: Win32 private directory creation exclusive file writes and remount readback verified\r\n");
    }
    #[cfg(feature = "win32-registry-disk-self-test")]
    {
        use crate::win32_registry::{Hive,MAX_SNAPSHOT};
        use crate::win32_registry_storage as registry;
        // Provision an empty hive once, then reopen it before guest execution.
        {
            let mut fs=ext4::write::Filesystem::open(&mut cached)?;
            {
                let mut mount=crate::access::Mount::new(&mut fs,false);
                registry::prepare(&mut mount,NOW)?;
                let mut bytes=[0;MAX_SNAPSHOT];
                for i in 0..2 {
                    let hive=Hive::new(1000+i as u32).map_err(|_| &b"registry initial hive refused"[..])?;
                    let n=hive.encode_snapshot(&mut bytes).map_err(|_| &b"registry initial snapshot refused"[..])?;
                    registry::publish(&mut mount,i,&bytes[..n],NOW)?;
                }
            }
            fs.sync()?;
        }
        drop(cached);
        cached=crate::block_cache::Cached::new(&mut device);
        let initial={
            let mut fs=ext4::write::Filesystem::open_read_only(&mut cached)?;
            let mut mount=crate::access::Mount::new(&mut fs,true);
            registry::verify_private(&mut mount)?;
            [registry::load(&mut mount,0)?,registry::load(&mut mount,1)?]
        };
        {
            let mut service=crate::win32_registry_calls::Fixture::restored(initial);
            crate::userspace::run_registry_probe(frames,timer,&mut service,
                include_bytes!("../target/pe-fixture/win32/registry.exe"),0x4801)?;
            // Successful session completion automatically checkpoints both hives.
            // Each publication is atomic at the native journaled rename boundary.
            let mut fs=ext4::write::Filesystem::open(&mut cached)?;
            {
                let mut mount=crate::access::Mount::new(&mut fs,false);
                let mut bytes=[0;MAX_SNAPSHOT];
                for i in 0..2 {
                    let n=service.snapshot(i,&mut bytes)?;
                    // A malformed new snapshot cannot replace the prior hive.
                    if registry::publish(&mut mount,i,b"invalid",NOW).is_ok() {
                        return Err(b"registry accepted invalid update");
                    }
                    let old=registry::load(&mut mount,i)?;
                    if old.snapshot_size()>=n {return Err(b"registry initial snapshot lost");}
                    registry::publish(&mut mount,i,&bytes[..n],NOW)?;
                    bytes.fill(0);
                }
            }
            fs.sync()?;
        }
        drop(cached);
        cached=crate::block_cache::Cached::new(&mut device);
        let hives={
            let mut fs=ext4::write::Filesystem::open_read_only(&mut cached)?;
            let mut mount=crate::access::Mount::new(&mut fs,true);
            registry::verify_private(&mut mount)?;
            [registry::load(&mut mount,0)?,registry::load(&mut mount,1)?]
        };
        let mut restored=crate::win32_registry_calls::Fixture::restored(hives);
        crate::userspace::run_registry_probe(frames,timer,&mut restored,
            include_bytes!("../target/pe-fixture/win32/registry-restore.exe"),0x4901)?;
        serial::write(b"sysVoid: registry session checkpoint replaced existing hives; invalid update preserved old snapshot\r\n");
        serial::write(b"sysVoid: registry snapshots persisted on NVMe; fresh cache remount and PE restoration verified\r\n");
    }
    #[cfg(feature = "win32-install-self-test")]
    {
        use crate::win32_install as installer;
        {
            let mut fs=ext4::write::Filesystem::open(&mut cached)?;
            {
                let mut mount=crate::access::Mount::new(&mut fs,false);
                installer::install(&mut mount,NOW)?;
                if installer::install(&mut mount,NOW).is_ok(){return Err(b"installer replaced existing bundle");}
                for uid in [1000,1001]{
                    let credentials=crate::access::Credentials::new(uid,uid,&[],0o077)?;
                    let mut guest=mount.access(&credentials);
                    if guest.write_at(installer::PARENT_PATH,0,b"X",NOW).is_ok()
                        || guest.remove(installer::CHILD_PATH,NOW).is_ok(){
                        return Err(b"unprivileged install mutation accepted");
                    }
                }
            }
            fs.sync()?;
        }
        drop(cached);
        cached=crate::block_cache::Cached::new(&mut device);
        let mut parent=[0;installer::MAX_EXE];
        let mut child=[0;installer::MAX_EXE];
        let (pn,cn)={
            let mut fs=ext4::write::Filesystem::open_read_only(&mut cached)?;
            let mut mount=crate::access::Mount::new(&mut fs,true);
            installer::load(&mut mount,&mut parent,&mut child)?
        };
        crate::userspace::run_win32_spawn(frames,timer,&parent[..pn],&child[..cn])?;
        serial::write(b"sysVoid: protected PE bundle installed persisted and executed from NVMe bytes\r\n");
    }
    drop(cached);
    check_scratch(io, scratch, &[0x69; 512])?;
    serial::write(b"sysVoid: Win32 C drive provisioned flushed remounted and read by isolated PE tasks\r\n");
    Ok(())
}
