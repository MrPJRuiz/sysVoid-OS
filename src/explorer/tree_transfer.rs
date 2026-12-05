//! Whole-tree preflight and private staging. No manifest grows with item count.
use super::*;
const LIMIT: &[u8] = b"folder transfer path or size limit";
const UNSUPPORTED: &[u8] = b"unsupported folder transfer entry";
struct Path {
    data: [u8; 1024],
    len: usize,
}
impl Path {
    fn new(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > 1024 {
            return Err(LIMIT);
        }
        let mut p = Self {
            data: [0; 1024],
            len: bytes.len(),
        };
        p.data[..p.len].copy_from_slice(bytes);
        Ok(p)
    }
    fn get(&self) -> &[u8] {
        &self.data[..self.len]
    }
    fn truncate(&mut self, len: usize) {
        self.data[len..self.len].zeroize();
        self.len = len;
    }
    fn push(&mut self, name: &[u8]) -> Result<()> {
        if name.is_empty()
            || name.len() > 255
            || name == b"."
            || name == b".."
            || name.contains(&0)
            || name.contains(&b'/')
        {
            return Err(UNSUPPORTED);
        }
        if self.len + name.len() + 1 > 1024
            || self.get().iter().filter(|&&b| b == b'/').count() >= 15
        {
            return Err(LIMIT);
        }
        self.data[self.len] = b'/';
        self.len += 1;
        self.data[self.len..self.len + name.len()].copy_from_slice(name);
        self.len += name.len();
        Ok(())
    }
    fn with_suffix(root: &[u8], suffix: &[u8]) -> Result<Self> {
        let mut p = Self::new(root)?;
        for name in suffix.split(|&b| b == b'/').filter(|n| !n.is_empty()) {
            p.push(name)?;
        }
        Ok(p)
    }
}
impl Drop for Path {
    fn drop(&mut self) {
        self.data.zeroize();
    }
}
#[derive(Clone, Copy)]
struct Frame {
    len: usize,
    cookie: u64,
}
/// All mutation is outside the walked source tree, so live-entry cursors remain
/// stable even while destination namespace changes advance the mount epoch.
fn walk<D: Device>(
    a: &mut Access<'_, '_, '_, D>,
    root: &[u8],
    mut visit: impl FnMut(&mut Access<'_, '_, '_, D>, &[u8], &[u8], bool, u64) -> Result<bool>,
) -> Result<bool> {
    let mut path = Path::new(root)?;
    let meta = a.metadata(root)?;
    if !visit(a, root, b"", meta.directory, meta.size)? {
        return Ok(false);
    }
    if !meta.directory {
        return Ok(true);
    }
    let mut frames = [Frame { len: 0, cookie: 0 }; 16];
    frames[0].len = root.len();
    let mut depth = 1;
    while depth != 0 {
        let frame = frames[depth - 1];
        path.truncate(frame.len);
        let mut name = [0; 255];
        let mut len = 0;
        let mut kind = 0;
        let next = a.read_dir(path.get(), frame.cookie, |e| {
            if e.name == b"." || e.name == b".." {
                return true;
            }
            if len != 0 {
                return false;
            }
            len = e.name.len();
            name[..len].copy_from_slice(e.name);
            kind = e.file_type;
            true
        })?;
        if len == 0 {
            depth -= 1;
            continue;
        }
        if next <= frame.cookie {
            return Err(b"folder transfer cursor did not advance");
        }
        if !matches!(kind, 1 | 2) {
            return Err(UNSUPPORTED);
        }
        frames[depth - 1].cookie = next;
        path.push(&name[..len])?;
        let meta = a.metadata(path.get())?;
        if meta.directory != (kind == 2) {
            return Err(b"folder transfer entry type mismatch");
        }
        if !visit(
            a,
            path.get(),
            &path.get()[root.len()..],
            meta.directory,
            meta.size,
        )? {
            return Ok(false);
        }
        if meta.directory {
            if depth == frames.len() {
                return Err(LIMIT);
            }
            frames[depth] = Frame {
                len: path.len,
                cookie: 0,
            };
            depth += 1;
        }
    }
    Ok(true)
}
#[derive(Clone, Copy)]
struct Stats {
    bytes: u64,
    items: u64,
}
fn report(stats: Stats, bytes: u64, items: u64, cancelling: bool) -> CopyProgress {
    CopyProgress {
        completed: bytes,
        total: stats.bytes,
        items,
        total_items: stats.items,
        scanning: false,
        cancelling,
    }
}
fn preflight<D: Device>(
    a: &mut Access<'_, '_, '_, D>,
    source: &[u8],
    target: &[u8],
    stage: Option<&[u8]>,
    progress: &mut impl FnMut(CopyProgress) -> Result<bool>,
) -> Result<Option<Stats>> {
    let mut stats = Stats { bytes: 0, items: 0 };
    if !progress(CopyProgress::scan(0))? {
        return Ok(None);
    }
    let complete = walk(a, source, |a, path, suffix, directory, size| {
        Path::with_suffix(target, suffix)?;
        if let Some(stage) = stage {
            Path::with_suffix(stage, suffix)?;
        }
        stats.items = stats.items.checked_add(1).ok_or(LIMIT)?;
        if !directory && stage.is_some() {
            // Authorize every source file, including empty files, before writing.
            a.read(path, 0, &mut [])?;
            if size > u64::from(u32::MAX) * 4096 {
                return Err(LIMIT);
            }
            stats.bytes = stats.bytes.checked_add(size).ok_or(LIMIT)?;
        }
        progress(CopyProgress::scan(stats.items))
    })?;
    Ok(if complete { Some(stats) } else { None })
}
/// Cleanup restarts directory enumeration after each unlink because live-entry
/// indexes shift. Depth is bounded by the validated filesystem path profile.
fn cleanup<D: Device>(
    a: &mut Access<'_, '_, '_, D>,
    path: &mut Path,
    budget: &mut u64,
    now: u32,
    stats: Stats,
    bytes: u64,
    items: u64,
    progress: &mut impl FnMut(CopyProgress) -> Result<bool>,
) -> Result<()> {
    if *budget == 0 {
        return Err(b"folder cancellation cleanup budget exhausted");
    }
    progress(report(stats, bytes, items, true))?;
    if a.metadata(path.get())?.directory {
        loop {
            let mut name = [0; 255];
            let mut len = 0;
            a.read_dir(path.get(), 0, |e| {
                if e.name == b"." || e.name == b".." {
                    return true;
                }
                len = e.name.len();
                name[..len].copy_from_slice(e.name);
                false
            })?;
            if len == 0 {
                break;
            }
            let old = path.len;
            path.push(&name[..len])?;
            cleanup(a, path, budget, now, stats, bytes, items, progress)?;
            path.truncate(old);
        }
    }
    if *budget == 0 {
        return Err(b"folder cancellation cleanup budget exhausted");
    }
    a.remove(path.get(), now)?;
    *budget -= 1;
    Ok(())
}
impl Explorer {
    pub(super) fn transfer_directory<D: Device>(
        &mut self,
        a: &mut Access<'_, '_, '_, D>,
        source: &[u8],
        target: &[u8],
        stage: Option<&[u8]>,
        now: u32,
        progress: &mut impl FnMut(CopyProgress) -> Result<bool>,
    ) -> Result<()> {
        let contains = |path: &[u8]| {
            path == source || path.starts_with(source) && path.get(source.len()) == Some(&b'/')
        };
        if contains(target) || stage.is_some_and(contains) {
            self.message = Message::InvalidDestination;
            return Ok(());
        }
        let stats = match preflight(a, source, target, stage, progress) {
            Ok(Some(s)) => s,
            Ok(None) => return self.cancel_copy(a, None, now),
            Err(e) if e == LIMIT => {
                self.message = Message::Limit;
                return Ok(());
            }
            Err(e) if e == UNSUPPORTED => {
                self.message = Message::UnsupportedOperation;
                return Ok(());
            }
            Err(e) => return self.ordinary_error(e),
        };
        if let Some(stage) = stage {
            if !progress(report(stats, 0, 0, false))? {
                return self.cancel_copy(a, None, now);
            }
            // Known pre-mutation refusals keep the session usable. After this
            // create, errors propagate without rollback of uncertain results.
            if let Err(e) = a.create(stage, true, 0o700, now) {
                return self.ordinary_move_error(e);
            }
            let mut bytes = 0;
            let mut items = 0;
            let mut data = zeroize::Zeroizing::new([0; 4096]);
            let complete = walk(a, source, |a, path, suffix, directory, size| {
                let destination = Path::with_suffix(stage, suffix)?;
                if !suffix.is_empty() {
                    a.create(
                        destination.get(),
                        directory,
                        if directory { 0o700 } else { 0o600 },
                        now,
                    )?;
                }
                if directory || size == 0 {
                    items += 1;
                    return progress(report(stats, bytes, items, false));
                }
                let mut offset = 0;
                while offset < size {
                    let count = (size - offset).min(4096) as usize;
                    data.zeroize();
                    if a.read(path, offset, &mut data[..count])? != count {
                        return Err(b"folder copy source read incomplete");
                    }
                    if a.write_at(destination.get(), offset, &data[..count], now)? != count {
                        return Err(b"folder copy destination write incomplete");
                    }
                    offset += count as u64;
                    bytes += count as u64;
                    if offset == size {
                        items += 1;
                    }
                    if !progress(report(stats, bytes, items, false))? {
                        return Ok(false);
                    }
                }
                Ok(true)
            })?;
            if !complete {
                let mut path = Path::new(stage)?;
                let mut budget = stats.items;
                cleanup(
                    a,
                    &mut path,
                    &mut budget,
                    now,
                    stats,
                    bytes,
                    items,
                    progress,
                )?;
                return self.cancel_copy(a, None, now);
            }
            if bytes != stats.bytes || items != stats.items {
                return Err(b"folder copy preflight totals changed");
            }
            a.rename(stage, target, now)?;
        } else {
            // Atomic whole-directory relocation after qualifying every new path.
            // Ordinary permission/read-only refusals have made no mutations.
            if let Err(e) = a.rename(source, target, now) {
                return self.ordinary_move_error(e);
            }
        }
        self.dialog = None;
        self.reset_pages();
        self.load(a)?;
        self.message = Message::Done;
        Ok(())
    }
    fn ordinary_move_error(&mut self, error: &'static [u8]) -> Result<()> {
        if error == b"filesystem mount is read-only" {
            self.message = Message::ReadOnly;
            Ok(())
        } else {
            self.ordinary_error(error)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn suffix_validation_prevents_overdeep_or_escaping_destinations() {
        assert!(Path::with_suffix(b"home/1000/Folder", b"/a/b.txt").is_ok());
        assert!(Path::with_suffix(b"home/1000/Folder", b"/../outside").is_err());
        assert!(Path::with_suffix(b"home/1000/Folder", b"/a\0b").is_err());
        let suffix = b"/a/a/a/a/a/a/a/a/a/a/a/a/a/a/a";
        assert!(Path::with_suffix(b"home/1000/Folder", suffix).is_err());
        assert!(Path::with_suffix(&[b'x'; 1023], b"/y").is_err());
    }
}
