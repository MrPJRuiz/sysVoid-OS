//! Shared allocation-free desktop theme and embedded antialiased Inter font.
use crate::account_screen::Canvas;
pub const PAPER: [u8; 3] = [250, 249, 246];
pub const SIDE: [u8; 3] = [241, 240, 236];
pub const INK: [u8; 3] = [46, 55, 58];
pub const MUTED: [u8; 3] = [104, 115, 116];
pub const TEAL: [u8; 3] = [43, 109, 112];
pub const SELECT: [u8; 3] = [220, 234, 231];
pub const LINE: [u8; 3] = [225, 226, 220];
const FONT: &[u8] = include_bytes!("../assets/ui/inter.atlas");
const SIZES: [usize; 7] = [14, 16, 18, 20, 24, 28, 36];
fn record(size: usize, b: u8) -> (usize, usize) {
    let font = SIZES.iter().position(|&s| s == size).unwrap_or(2);
    let b = if (32..127).contains(&b) { b } else { b'?' };
    let at = 11 + (font * 95 + usize::from(b - 32)) * 5;
    (
        u32::from_le_bytes(FONT[at..at + 4].try_into().unwrap()) as usize + 11 + 7 * 95 * 5,
        usize::from(FONT[at + 4]),
    )
}
pub fn width(bytes: &[u8], size: usize) -> usize {
    bytes.iter().map(|&b| record(size, b).1).sum()
}
pub fn label(
    c: &mut impl Canvas,
    x: usize,
    y: usize,
    bytes: &[u8],
    size: usize,
    color: [u8; 3],
    max: usize,
) {
    let mut left = x;
    for &b in bytes {
        let (mut at, advance) = record(size, b);
        if left.saturating_add(advance) > x.saturating_add(max) {
            break;
        }
        let mut pixel = 0;
        while pixel < 48 * 48 {
            let run = usize::from(FONT[at]);
            let alpha = u32::from(FONT[at + 1]);
            at += 2;
            for p in pixel..pixel + run {
                if alpha != 0 {
                    let (px, py) = (left + p % 48, y + p / 48);
                    let bg = c.get(px, py).unwrap_or(PAPER);
                    let rgb = core::array::from_fn(|i| {
                        ((u32::from(color[i]) * alpha + u32::from(bg[i]) * (255 - alpha) + 127)
                            / 255) as u8
                    });
                    c.put(px, py, rgb);
                }
            }
            pixel += run;
        }
        left += advance;
    }
}
pub fn text(c: &mut impl Canvas, x: usize, y: usize, bytes: &[u8], scale: usize, color: [u8; 3]) {
    label(
        c,
        x,
        y,
        bytes,
        match scale {
            0 | 1 => 14,
            2 => 18,
            3 => 24,
            _ => 28,
        },
        color,
        c.size().0.saturating_sub(x),
    );
}
pub fn rounded(
    c: &mut impl Canvas,
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    r: usize,
    color: [u8; 3],
) {
    let r = r.min(w / 2).min(h / 2);
    for row in 0..h {
        let dy = if row < r {
            r - row
        } else if row >= h - r {
            row + 1 - (h - r)
        } else {
            0
        };
        let mut inset = 0;
        while inset < r && (r - inset) * (r - inset) + dy * dy > r * r {
            inset += 1;
        }
        c.rect(x + inset, y + row, w - 2 * inset, 1, color);
    }
}
pub fn button(c: &mut impl Canvas, x: usize, y: usize, w: usize, bytes: &[u8], primary: bool) {
    rounded(c, x, y, w, 40, 9, if primary { TEAL } else { SIDE });
    label(
        c,
        x + 13,
        y + 8,
        bytes,
        18,
        if primary { PAPER } else { INK },
        w.saturating_sub(24),
    );
}
pub fn folder(c: &mut impl Canvas, x: usize, y: usize, size: usize) {
    rounded(c, x + 3, y, size * 4 / 9, size / 4, 6, [193, 145, 70]);
    rounded(c, x, y + size / 8, size, size * 2 / 3, 7, [210, 160, 81]);
    rounded(c, x, y + size / 4, size, size * 5 / 9, 7, [229, 186, 113]);
    c.rect(
        x + 7,
        y + size / 4 + 2,
        size.saturating_sub(14),
        2,
        [244, 208, 147],
    );
}
pub fn document(c: &mut impl Canvas, x: usize, y: usize, size: usize) {
    rounded(
        c,
        x + size / 6,
        y,
        size * 2 / 3,
        size * 4 / 5,
        5,
        [220, 228, 227],
    );
    for n in 0..3 {
        c.rect(
            x + size / 3,
            y + size / 4 + n * size / 8,
            size / 3,
            2,
            [116, 146, 146],
        );
    }
}
pub fn trash(c: &mut impl Canvas, x: usize, y: usize, color: [u8; 3]) {
    rounded(c, x + 5, y + 7, 18, 23, 3, color);
    c.rect(x + 2, y + 3, 24, 3, color);
    c.rect(x + 10, y, 8, 3, color);
    for dx in [10, 16] {
        c.rect(x + dx, y + 12, 2, 12, SIDE);
    }
}
pub fn grid(c: &mut impl Canvas, x: usize, y: usize, color: [u8; 3]) {
    for row in 0..3 {
        for col in 0..3 {
            rounded(c, x + col * 9, y + row * 9, 5, 5, 1, color);
        }
    }
}
pub fn wallpaper(c: &mut impl Canvas) {
    let (w, h) = c.size();
    // Decode once per repaint; a 3840x2160 source is expanded into clipped spans.
    for (i, rgb) in
        crate::splash::decode(include_bytes!("../assets/ui/wallpaper.qoi"), 3840 * 2160).enumerate()
    {
        let (sx, sy) = (i % 3840, i / 3840);
        let (x, y) = (sx * w / 3840, sy * h / 2160);
        c.rect(x, y, (sx + 1) * w / 3840 - x, (sy + 1) * h / 2160 - y, rgb);
    }
}
pub fn taskbar(c: &mut impl Canvas, active_files: bool) {
    let (w, h) = c.size();
    c.rect(0, h - 72, w, 72, [38, 48, 53]);
    grid(c, 27, h - 48, [235, 239, 236]);
    label(c, 68, h - 49, b"Applications", 20, [239, 241, 238], 170);
    c.rect(245, h - 52, 1, 32, [82, 94, 96]);
    folder(c, 275, h - 52, 40);
    label(c, 330, h - 49, b"Files", 20, PAPER, 80);
    if active_files {
        rounded(c, 276, h - 7, 113, 3, 1, [140, 192, 185]);
    }
    document(c, 430, h - 52, 36);
    label(c, 477, h - 49, b"Settings", 20, PAPER, 120);
    trash(c, 625, h - 51, [191, 205, 201]);
    label(c, w - 340, h - 49, b"Offline", 16, [189, 206, 203], 85);
    let (time, date) = crate::wall_clock::display();
    label(c, w - 217, h - 58, &time, 18, PAPER, 140);
    label(c, w - 217, h - 32, &date, 14, [196, 208, 206], 145);
}
pub fn settings_indicator(c: &mut impl Canvas) {
    let (_, h) = c.size();
    rounded(c, 430, h - 7, 165, 3, 1, [140, 192, 185]);
}
pub fn taskbar_settings(c: &mut impl Canvas) {
    taskbar(c, false);
    settings_indicator(c);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn embedded_font_is_bounded_and_proportional() {
        assert_eq!(&FONT[..4], b"SVF1");
        for size in SIZES {
            for b in 32..127 {
                let (mut at, advance) = record(size, b);
                assert!(advance > 0 && advance < 48);
                let mut count = 0;
                while count < 2304 {
                    assert!(FONT[at] > 0);
                    count += usize::from(FONT[at]);
                    at += 2;
                }
                assert_eq!(count, 2304);
            }
        }
        assert!(width(b"WWW", 18) > width(b"iii", 18));
    }
}
