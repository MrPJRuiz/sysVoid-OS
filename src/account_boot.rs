//! Opt-in disposable native account fixture. Never used by a normal preview.
use crate::{
    access::Mount,
    accounts::{Entropy, Service, WORK_BLOCKS},
    ext4::write::Device,
    memory::{FrameAllocator, PAGE_SIZE},
    serial,
};
use zeroize::Zeroize;
struct FixtureEntropy(u64);
impl Entropy for FixtureEntropy {
    fn fill(&mut self, out: &mut [u8]) -> Result<(), &'static [u8]> {
        // Deliberately deterministic test input; not a deployed entropy source.
        for byte in out {
            self.0 = self.0.wrapping_add(1);
            *byte = (self.0 % 251 + 1) as u8;
        }
        Ok(())
    }
}
pub(crate) fn with_workspace<T>(
    frames: &mut FrameAllocator,
    operation: impl FnOnce(&mut [argon2::Block]) -> Result<T, &'static [u8]>,
) -> Result<T, &'static [u8]> {
    let checkpoint = frames.checkpoint();
    let result = (|| {
        let pages = WORK_BLOCKS * size_of::<argon2::Block>() / PAGE_SIZE;
        let mut first = 0;
        let mut count = 0;
        while count < pages {
            let address = frames
                .allocate()
                .ok_or(&b"account workspace allocation failed"[..])?
                .address() as usize;
            if count == 0 || address != first + count * PAGE_SIZE {
                first = address;
                count = 0;
            }
            count += 1;
        }
        // Exclusively owned conventional frames are identity mapped here. The
        // operation's result cannot borrow its temporary password workspace.
        let pointer = core::ptr::without_provenance_mut::<argon2::Block>(first);
        unsafe {
            core::ptr::write_bytes(pointer, 0, WORK_BLOCKS);
        }
        let workspace = unsafe { core::slice::from_raw_parts_mut(pointer, WORK_BLOCKS) };
        let answer = operation(workspace);
        for block in workspace {
            block.zeroize();
        }
        answer
    })();
    // The closure allocates no other frames or DMA mappings.
    unsafe {
        frames.rewind(checkpoint);
    }
    result
}
#[cfg_attr(feature = "account-ui-self-test", allow(dead_code))]
pub fn run<D: Device>(
    mount: &mut Mount<'_, '_, D>,
    frames: &mut FrameAllocator,
    image: &[u8],
    timer: bool,
    now: u32,
) -> Result<(), &'static [u8]> {
    let (mut accounts, alice, bob) = with_workspace(frames, |workspace| {
        let mut entropy = FixtureEntropy(0);
        let mut accounts = Service::open(mount, &mut entropy)?;
        const PASSWORD: &[u8] = b"native fixture passphrase";
        accounts.setup(b"alice", PASSWORD, &mut entropy, workspace, now)?;
        let alice = accounts.login(b"alice", PASSWORD, workspace, 1)?;
        accounts.create(
            &alice,
            b"bob",
            PASSWORD,
            false,
            &mut entropy,
            workspace,
            now,
        )?;
        let bob = accounts.login(b"bob", PASSWORD, workspace, 2)?;
        Ok((accounts, alice, bob))
    })?;
    accounts.with_tasks(&[(1, &alice), (2, &bob)], |mount, identities| {
        let mut files = crate::file_calls::Files::new(mount, identities, now)?;
        files.update_time(now);
        crate::userspace::run_with_service(frames, image, timer, &mut files)?;
        if files.successes[..16].iter().any(|&n| n == 0)
            || files.faults < 8
            || files.rejected < 4
            || files.closed_tasks != 2
            || files.maintenance_checks != 1
            || files.handles_remaining() != 0
        {
            return Err(b"incomplete authenticated file-call coverage");
        }
        Ok(())
    })?;
    accounts.logout(alice)?;
    accounts.logout(bob)?;
    serial::write(b"sysVoid: local account setup Argon2id login and task identities verified\r\n");
    Ok(())
}
