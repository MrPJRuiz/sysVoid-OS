//! Foreground copy control. The filesystem remains exclusively borrowed.
use super::*;
#[derive(Clone, Copy, Debug)]
pub struct CopyProgress {
    pub completed: u64,
    pub total: u64,
    pub cancelling: bool,
}
impl CopyProgress {
    pub const fn new(completed: u64, total: u64) -> Self {
        Self {
            completed,
            total,
            cancelling: false,
        }
    }
    pub fn percent(self) -> usize {
        if self.total == 0 {
            100
        } else {
            ((u128::from(self.completed) * 100 / u128::from(self.total)).min(100)) as usize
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
    text(c, x, y, &bytes[at..], 2, [237, 235, 243]);
}
pub fn render_progress(c: &mut impl Canvas, progress: CopyProgress, initial: bool) {
    if initial {
        c.rect(60, 90, 1800, 850, [44, 29, 58]);
        c.rect(62, 92, 1796, 846, [16, 14, 23]);
        text(c, 100, 125, b"COPYING FILE", 3, [237, 235, 243]);
        text(c, 100, 215, b"COPIED BYTES", 2, [155, 148, 170]);
        text(
            c,
            100,
            875,
            b"ESC OR CANCEL STOPS THE COPY AND REMOVES THE INCOMPLETE FILE.",
            2,
            [197, 241, 82],
        );
    }
    if progress.cancelling {
        c.rect(100, 120, 1500, 60, [16, 14, 23]);
        text(c, 100, 125, b"CANCELLING COPY", 3, [237, 235, 243]);
    }
    c.rect(100, 250, 1000, 30, [16, 14, 23]);
    number(c, 100, 250, progress.completed);
    text(c, 360, 250, b"/", 2, [155, 148, 170]);
    number(c, 400, 250, progress.total);
    c.rect(100, 310, 1680, 44, [80, 42, 105]);
    c.rect(
        102,
        312,
        1676 * progress.percent() / 100,
        40,
        [197, 241, 82],
    );
    c.rect(100, 390, 200, 30, [16, 14, 23]);
    number(c, 100, 390, progress.percent() as u64);
    text(c, 150, 390, b"%", 2, [155, 148, 170]);
    c.rect(100, 700, 260, 44, [80, 42, 105]);
    text(
        c,
        112,
        715,
        if progress.cancelling {
            b"PLEASE WAIT"
        } else {
            b"CANCEL"
        },
        2,
        [237, 235, 243],
    );
}
#[cfg(test)]
mod tests {
    use super::*;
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
