//! Persistent weekly discard policy. A privileged caller supplies trusted UTC
//! seconds and invokes this during an idle maintenance window.
use super::*;
const DIRECTORY_PATH: &[u8] = b".sysvoid";
const STATE: &[u8] = b".sysvoid/trim-state";
const STAGING: &[u8] = b".sysvoid/trim-pending";
const INTERVAL: u64 = 7 * 24 * 60 * 60;
const MAGIC: &[u8; 8] = b"SVTRIM01";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrimOutcome {
    Unsupported,
    NotDue,
    Completed { blocks: u64 },
}
impl<D: Device> Filesystem<'_, D> {
    fn maintenance_metadata(&mut self, path: &[u8], directory: bool) -> Result<Option<Metadata>> {
        match self.metadata(path) {
            Ok(metadata) => {
                if metadata.uid != 0
                    || metadata.has_attributes
                    || metadata.gid != 0
                    || metadata.directory != directory
                    || metadata.mode != if directory { 0o700 } else { 0o600 }
                    || (!directory && metadata.links != 1)
                {
                    return Err(b"unsafe filesystem maintenance state ownership or type");
                }
                Ok(Some(metadata))
            }
            Err(error) if error == NOT_FOUND => Ok(None),
            Err(error) => Err(error),
        }
    }
    /// Run discard when no successful run exists or a full week has elapsed.
    /// Flush discard before publishing the timestamp through journaled rename.
    /// A backward clock skips work; an interruption may repeat a safe discard.
    /// This policy does not create a timer or authorize an unprivileged caller.
    pub fn trim_if_due(&mut self, now: u64) -> Result<TrimOutcome> {
        self.begin()?;
        if self.read_only {
            return Err(b"filesystem mount is read-only");
        }
        if !self.dev.supports_discard() {
            return Ok(TrimOutcome::Unsupported);
        }
        let timestamp = now.min(u64::from(u32::MAX)) as u32;
        if self.maintenance_metadata(DIRECTORY_PATH, true)?.is_none() {
            self.create(DIRECTORY_PATH, true, 0, 0, 0o700, timestamp)?;
        }
        if let Some(metadata) = self.maintenance_metadata(STATE, false)? {
            let mut state = [0; 24];
            if metadata.size != state.len() as u64
                || self.read(STATE, 0, &mut state)? != state.len()
                || &state[..8] != MAGIC
                || state[16..20] != [0; 4]
                || crc32c(!0, &state[..20]) != dword(&state, 20)
            {
                return Err(b"invalid filesystem maintenance timestamp");
            }
            let last = u64::from_le_bytes(state[8..16].try_into().unwrap());
            if now < last || now - last < INTERVAL {
                return Ok(TrimOutcome::NotDue);
            }
        }
        // Validate the staging name before issuing a device command as well.
        if self.maintenance_metadata(STAGING, false)?.is_some() {
            self.remove(STAGING, timestamp)?;
        }
        let blocks = self.trim()?;
        let mut state = [0; 24];
        state[..8].copy_from_slice(MAGIC);
        state[8..16].copy_from_slice(&now.to_le_bytes());
        let checksum = crc32c(!0, &state[..20]);
        put32(&mut state, 20, checksum);
        self.create(STAGING, false, 0, 0, 0o600, timestamp)?;
        self.write_at(STAGING, 0, &state, timestamp)?;
        self.rename(STAGING, STATE, timestamp)?;
        Ok(TrimOutcome::Completed { blocks })
    }
}
