//! Private per-account trash. Metadata is durable before the atomic move.
use super::*;
const MISSING: &[u8] = b"ext4 path entry is missing";
const INVALID: &[u8] = b"invalid private recycle entry";
const MAGIC: &[u8] = b"SVTRASH1";
const LIMIT: &[u8] = b"recycle purge limit reached";
struct Path {
    bytes: [u8; 1024],
    len: usize,
}
impl Path {
    fn new(home: &[u8]) -> Self {
        let mut p = Self {
            bytes: [0; 1024],
            len: home.len(),
        };
        p.bytes[..p.len].copy_from_slice(home);
        p.push(b".recycle");
        p
    }
    fn push(&mut self, name: &[u8]) {
        self.bytes[self.len] = b'/';
        self.len += 1;
        self.bytes[self.len..self.len + name.len()].copy_from_slice(name);
        self.len += name.len();
    }
    fn get(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}
impl Drop for Path {
    fn drop(&mut self) {
        self.bytes.zeroize();
    }
}
fn private<D: Device>(a: &mut Access<'_, '_, '_, D>, path: &[u8], dir: bool) -> Result<bool> {
    match a.metadata(path) {
        Ok(m) => {
            if m.uid != a.identity().0
                || m.directory != dir
                || m.mode & 0o777 != if dir { 0o700 } else { 0o600 }
                || !dir && m.links != 1
            {
                return Err(INVALID);
            }
            Ok(true)
        }
        Err(e) if e == MISSING => Ok(false),
        Err(e) => Err(e),
    }
}
fn check_slot<D: Device>(a: &mut Access<'_, '_, '_, D>, path: &[u8]) -> Result<()> {
    let mut invalid = false;
    a.read_dir(path, 0, |entry| {
        if !matches!(entry.name, b"." | b".." | b"info" | b"item") {
            invalid = true;
        }
        true
    })?;
    if invalid { Err(INVALID) } else { Ok(()) }
}
fn cleanup_error(error: &'static [u8]) -> &'static [u8] {
    match error {
        b"filesystem permission denied"
        | b"ext4 path entry is missing"
        | b"directory is not empty"
        | b"filesystem mount is read-only" => {
            b"unexpected recycle cleanup failure; recovery required"
        }
        _ => error,
    }
}
fn valid_original(path: &[u8], home: &[u8]) -> bool {
    path.len() <= 1024
        && path.starts_with(home)
        && path.get(home.len()) == Some(&b'/')
        && path.split(|&b| b == b'/').count() <= 16
        && path.split(|&b| b == b'/').all(operations::valid_name)
}
fn info<D: Device>(
    a: &mut Access<'_, '_, '_, D>,
    slot: &mut Path,
    home: &[u8],
    out: &mut [u8; 1034],
) -> Result<Option<usize>> {
    let base = slot.len;
    slot.push(b"info");
    if !private(a, slot.get(), false)? {
        slot.len = base;
        return Ok(None);
    }
    let size = a.metadata(slot.get())?.size;
    if size == 0 {
        slot.len = base;
        return Ok(None);
    }
    if !(11..=1034).contains(&size) {
        return Err(INVALID);
    }
    let n = a.read(slot.get(), 0, out)?;
    slot.len = base;
    if n != size as usize || &out[..8] != MAGIC {
        return Err(INVALID);
    }
    let len = u16::from_le_bytes([out[8], out[9]]) as usize;
    if n != len + 10 {
        return Err(INVALID);
    }
    let path = &out[10..n];
    if !valid_original(path, home) {
        return Err(INVALID);
    }
    Ok(Some(len))
}
impl Explorer {
    pub(super) fn load_bin<D: Device>(&mut self, a: &mut Access<'_, '_, '_, D>) -> Result<()> {
        self.rows.fill(Entry::EMPTY);
        self.count = 0;
        self.selected = 0;
        self.eof = true;
        let home = &self.path[..self.root];
        let mut path = Path::new(home);
        if !private(a, path.get(), true)? {
            self.epoch = a.namespace_epoch();
            self.message = Message::None;
            return Ok(());
        }
        let mut rows = [Entry::EMPTY; ROWS];
        let mut count = 0;
        let mut eof = true;
        let mut invalid = false;
        let next = a.read_dir(path.get(), self.pages[self.page], |entry| {
            if entry.name == b"." || entry.name == b".." {
                return true;
            }
            if count == ROWS {
                eof = false;
                return false;
            }
            if entry.file_type != 2
                || entry.name.len() != 8
                || !entry.name.iter().all(u8::is_ascii_hexdigit)
            {
                invalid = true;
                return false;
            }
            rows[count].name[..8].copy_from_slice(entry.name);
            rows[count].len = 8;
            count += 1;
            true
        })?;
        if invalid {
            return Err(INVALID);
        }
        let base = path.len;
        for row in &mut rows[..count] {
            path.push(&row.name[..row.len]);
            if !private(a, path.get(), true)? {
                return Err(INVALID);
            }
            check_slot(a, path.get())?;
            let mut record = zeroize::Zeroizing::new([0; 1034]);
            let length = info(a, &mut path, home, &mut record)?;
            let parent = path.len;
            path.push(b"item");
            row.kind = match a.metadata(path.get()) {
                Ok(m) => {
                    if length.is_none() {
                        return Err(INVALID);
                    }
                    if m.directory { 2 } else { 1 }
                }
                Err(e) if e == MISSING => 0,
                Err(e) => return Err(e),
            };
            path.len = parent;
            let name: &[u8] = if let Some(n) = length {
                let relative = &record[10 + home.len() + 1..10 + n];
                row.origin[..relative.len()].copy_from_slice(relative);
                row.origin_len = relative.len();
                record[10..10 + n]
                    .rsplit(|&b| b == b'/')
                    .next()
                    .ok_or(INVALID)?
            } else {
                b"Unfinished recycle entry"
            };
            row.label[..name.len()].copy_from_slice(name);
            row.label_len = name.len();
            path.len = base;
        }
        self.rows = rows;
        self.count = count;
        self.next = next;
        self.eof = eof;
        self.epoch = a.namespace_epoch();
        self.message = Message::None;
        Ok(())
    }
    pub(super) fn recycle<D: Device>(
        &mut self,
        a: &mut Access<'_, '_, '_, D>,
        entry: Entry,
        now: u32,
    ) -> Result<()> {
        let mut source = zeroize::Zeroizing::new([0; 1024]);
        if self.len + 1 + entry.len > 1024 {
            self.message = Message::Limit;
            return Ok(());
        }
        let n = self.len + 1 + entry.len;
        source[..self.len].copy_from_slice(&self.path[..self.len]);
        source[self.len] = b'/';
        source[self.len + 1..n].copy_from_slice(&entry.name[..entry.len]);
        if !valid_original(&source[..n], &self.path[..self.root]) {
            self.message = Message::UnsupportedOperation;
            return Ok(());
        }
        a.check_relocate(&source[..n])?;
        let mut slot = Path::new(&self.path[..self.root]);
        if !private(a, slot.get(), true)? {
            a.create(slot.get(), true, 0o700, now)?;
        }
        let base = slot.len;
        let mut found = false;
        for id in 1u32..=256 {
            let mut name = [b'0'; 8];
            let mut value = id;
            for b in name.iter_mut().rev() {
                *b = b"0123456789abcdef"[(value & 15) as usize];
                value >>= 4;
            }
            slot.push(&name);
            match a.metadata(slot.get()) {
                Err(e) if e == MISSING => {
                    found = true;
                    break;
                }
                Ok(_) => slot.len = base,
                Err(e) => return Err(e),
            }
        }
        if !found {
            self.message = Message::BinFull;
            return Ok(());
        }
        a.create(slot.get(), true, 0o700, now)?;
        let container = slot.len;
        slot.push(b"info");
        let mut record = zeroize::Zeroizing::new([0; 1034]);
        record[..8].copy_from_slice(MAGIC);
        record[8..10].copy_from_slice(&(n as u16).to_le_bytes());
        record[10..10 + n].copy_from_slice(&source[..n]);
        a.create(slot.get(), false, 0o600, now)?;
        if a.write_at(slot.get(), 0, &record[..10 + n], now)? != n + 10 {
            return Err(b"recycle metadata write incomplete");
        }
        slot.len = container;
        slot.push(b"item");
        // The source and its whole subtree move atomically. Unfinished containers
        // are retained for explicit cleanup, never mistaken for deleted payloads.
        a.rename(&source[..n], slot.get(), now)?;
        Ok(())
    }
    pub(super) fn bin_operation<D: Device>(
        &mut self,
        a: &mut Access<'_, '_, '_, D>,
        entry: Entry,
        restore: bool,
        now: u32,
    ) -> Result<()> {
        let home = &self.path[..self.root];
        let mut slot = Path::new(home);
        slot.push(&entry.name[..entry.len]);
        if !private(a, slot.get(), true)? {
            return Err(MISSING);
        }
        check_slot(a, slot.get())?;
        let container = slot.len;
        let mut record = zeroize::Zeroizing::new([0; 1034]);
        let original = info(a, &mut slot, home, &mut record)?;
        slot.push(b"item");
        match a.metadata(slot.get()) {
            Ok(_) if restore => {
                let n = original.ok_or(INVALID)?;
                let destination = &record[10..10 + n];
                match a.metadata(destination) {
                    Ok(_) => {
                        self.message = Message::Exists;
                        return Ok(());
                    }
                    Err(e) if e == MISSING => {}
                    Err(e) => return Err(e),
                }
                a.rename(slot.get(), destination, now)?;
            }
            Ok(_) => {
                let mut budget = 1024;
                if let Err(e) = purge(a, &mut slot.bytes, slot.len, &mut budget, now) {
                    if e == LIMIT {
                        self.message = Message::PurgeLimit;
                        return Ok(());
                    }
                    return Err(e);
                }
            }
            Err(e) if e == MISSING && !restore => {}
            Err(e) => return Err(e),
        }
        // Cleanup is after the decisive rename/unlink. Any cleanup I/O failure is
        // fatal; retry after recovery can safely remove the leftover container.
        slot.len = container;
        slot.push(b"info");
        if private(a, slot.get(), false)? {
            a.remove(slot.get(), now).map_err(cleanup_error)?;
        }
        slot.len = container;
        a.remove(slot.get(), now).map_err(cleanup_error)?;
        Ok(())
    }
}
#[cfg(not(target_os = "uefi"))]
impl Explorer {
    pub fn check_purge_budget<D: Device>(
        a: &mut Access<'_, '_, '_, D>,
        directory: &[u8],
        now: u32,
    ) -> Result<()> {
        let mut path = [0; 1024];
        path[..directory.len()].copy_from_slice(directory);
        let mut budget = 1;
        assert_eq!(
            purge(a, &mut path, directory.len(), &mut budget, now),
            Err(LIMIT)
        );
        assert_eq!(budget, 0);
        assert!(a.metadata(directory)?.directory);
        assert_eq!(
            a.read_dir(directory, 0, |e| e.name == b"." || e.name == b"..")?,
            2
        );
        let mut budget = 1;
        purge(a, &mut path, directory.len(), &mut budget, now)?;
        assert_eq!(budget, 0);
        assert!(a.metadata(directory).is_err());
        Ok(())
    }
}

fn purge<D: Device>(
    a: &mut Access<'_, '_, '_, D>,
    path: &mut [u8; 1024],
    len: usize,
    budget: &mut usize,
    now: u32,
) -> Result<()> {
    if *budget == 0 {
        return Err(LIMIT);
    }
    if a.metadata(&path[..len])?.directory {
        loop {
            let mut name = [0; 255];
            let mut size = 0;
            a.read_dir(&path[..len], 0, |entry| {
                if entry.name == b"." || entry.name == b".." {
                    return true;
                }
                size = entry.name.len();
                name[..size].copy_from_slice(entry.name);
                false
            })?;
            if size == 0 {
                break;
            }
            if len + 1 + size > path.len()
                || path[..len].iter().filter(|&&b| b == b'/').count() >= 15
            {
                return Err(LIMIT);
            }
            path[len] = b'/';
            path[len + 1..len + 1 + size].copy_from_slice(&name[..size]);
            purge(a, path, len + 1 + size, budget, now)?;
        }
    }
    if *budget == 0 {
        return Err(LIMIT);
    }
    a.remove(&path[..len], now)?;
    *budget -= 1;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stored_paths_cannot_escape_the_account_or_point_into_trash() {
        let home = b"home/1001";
        for path in [
            b"home/10010/file" as &[u8],
            b"home/1000/file",
            b"home/1001/../file",
            b"home/1001/.recycle/item",
            b"home/1001/A/.recycle/file",
            b"home/1001/file/",
            b"/home/1001/file",
        ] {
            assert!(!valid_original(path, home));
        }
        assert!(valid_original(b"home/1001/Documents/Test.txt", home));
        assert!(!valid_original(b"home/1001", home));
    }
}
