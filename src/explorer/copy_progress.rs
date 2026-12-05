//! Foreground copy control. The filesystem remains exclusively borrowed.
use super::*;
#[derive(Clone, Copy, Debug)]
pub struct CopyProgress {
    pub completed: u64,
    pub total: u64,
    pub cancelling: bool,
    pub scanning: bool,
    pub items: u64,
    pub total_items: u64,
}
impl CopyProgress {
    pub const fn new(completed: u64, total: u64) -> Self {
        Self {
            completed,
            total,
            cancelling: false,
            scanning: false,
            items: 0,
            total_items: 0,
        }
    }
    pub fn scan(items: u64) -> Self {
        Self {
            scanning: true,
            items,
            ..Self::new(0, 0)
        }
    }
    pub fn percent(self) -> usize {
        if self.scanning {
            return 0;
        }
        let total = u128::from(self.total) + u128::from(self.total_items) * 4096;
        let completed = u128::from(self.completed) + u128::from(self.items) * 4096;
        if total == 0 {
            100
        } else {
            (completed * 100 / total).min(100) as usize
        }
    }
    pub fn cancel_hit(x: usize, y: usize) -> bool {
        (100..360).contains(&x) && (700..744).contains(&y)
    }
}
fn number(c: &mut impl Canvas, x: usize, y: usize, mut value: u64) {
    let mut bytes = [0; 20];
    let mut at = bytes.len();
    loop {
        at -= 1;
        bytes[at] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    text(c, x, y, &bytes[at..], 2, crate::ui::INK);
}
pub fn render_progress(c: &mut impl Canvas, progress: CopyProgress, initial: bool) {
    if initial {
        c.rect(60, 90, 1800, 850, crate::ui::LINE);
        c.rect(62, 92, 1796, 846, crate::ui::PAPER);
        text(
            c,
            100,
            125,
            if progress.scanning {
                b"CHECKING FOLDER"
            } else {
                b"COPYING ITEMS"
            },
            3,
            crate::ui::INK,
        );
        text(
            c,
            100,
            215,
            if progress.scanning {
                b"ITEMS CHECKED"
            } else {
                b"COPIED BYTES"
            },
            2,
            crate::ui::MUTED,
        );
        text(
            c,
            100,
            875,
            b"Cancel stops the transfer and keeps your originals.",
            2,
            crate::ui::TEAL,
        );
    }
    if progress.cancelling {
        c.rect(100, 120, 1500, 60, crate::ui::PAPER);
        text(c, 100, 125, b"CANCELLING COPY", 3, crate::ui::INK);
    }
    c.rect(100, 250, 1000, 30, crate::ui::PAPER);
    number(
        c,
        100,
        250,
        if progress.scanning {
            progress.items
        } else {
            progress.completed
        },
    );
    if !progress.scanning {
        text(c, 360, 250, b"/", 2, crate::ui::MUTED);
        number(c, 400, 250, progress.total);
        if progress.total_items != 0 {
            c.rect(100, 280, 1000, 24, crate::ui::PAPER);
            text(c, 100, 280, b"ITEMS", 2, crate::ui::MUTED);
            number(c, 200, 280, progress.items);
            text(c, 460, 280, b"/", 2, crate::ui::MUTED);
            number(c, 500, 280, progress.total_items);
        }
    }
    c.rect(100, 310, 1680, 44, crate::ui::SELECT);
    c.rect(
        102,
        312,
        1676 * progress.percent() / 100,
        40,
        crate::ui::TEAL,
    );
    c.rect(100, 390, 200, 30, crate::ui::PAPER);
    if progress.scanning {
        text(c, 100, 390, b"CHECKING...", 2, crate::ui::MUTED);
    } else {
        number(c, 100, 390, progress.percent() as u64);
        text(c, 150, 390, b"%", 2, crate::ui::MUTED);
    }
    c.rect(100, 700, 260, 44, crate::ui::SELECT);
    text(
        c,
        112,
        715,
        if progress.cancelling {
            b"PLEASE WAIT"
        } else {
            b"Cancel"
        },
        2,
        crate::ui::INK,
    );
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folder_progress_handles_scanning_and_empty_items() {
        assert_eq!(CopyProgress::scan(100).percent(), 0);
        let mut p = CopyProgress {
            items: 1,
            total_items: 2,
            ..CopyProgress::new(0, 0)
        };
        assert_eq!(p.percent(), 50);
        p.items = 2;
        assert_eq!(p.percent(), 100);
        let p = CopyProgress {
            items: u64::MAX,
            total_items: u64::MAX,
            ..CopyProgress::new(u64::MAX, u64::MAX)
        };
        assert_eq!(p.percent(), 100);
    }
    #[test]
    fn percentage_handles_large_sizes_and_empty_files() {
        assert_eq!(CopyProgress::new(u64::MAX, u64::MAX).percent(), 100);
        assert_eq!(CopyProgress::new(u64::MAX / 2, u64::MAX).percent(), 49);
        assert_eq!(CopyProgress::new(0, 0).percent(), 100);
        assert_eq!(CopyProgress::new(1, 3).percent(), 33);
        assert_eq!(CopyProgress::new(4, 3).percent(), 100);
        assert!(CopyProgress::cancel_hit(150, 720));
        assert!(!CopyProgress::cancel_hit(150, 680));
    }
}
