pub const WIDTH: usize = 1920;
pub const HEIGHT: usize = 1080;

const IMAGE: &[u8] = include_bytes!("../assets/boot-splash.qoi");

pub fn pixels() -> impl Iterator<Item = [u8; 3]> {
    // QOI RGB header (magic, big-endian dimensions, channels, colorspace).
    assert_eq!(&IMAGE[..13], b"qoif\x00\x00\x07\x80\x00\x00\x04\x38\x03");
    decode(IMAGE, WIDTH * HEIGHT)
}

pub fn decode(image: &'static [u8], pixels: usize) -> impl Iterator<Item = [u8; 3]> {
    let mut data = image[14..image.len() - 8].iter().copied();
    let mut index = [[0u8; 4]; 64];
    let mut pixel = [0u8, 0, 0, 255];
    let mut remaining_run = 0;

    core::iter::from_fn(move || {
        if remaining_run > 0 {
            remaining_run -= 1;
        } else {
            let chunk = data.next()?;
            match chunk {
                0xfe => {
                    pixel[0] = data.next()?;
                    pixel[1] = data.next()?;
                    pixel[2] = data.next()?;
                }
                0xff => pixel = [data.next()?, data.next()?, data.next()?, data.next()?],
                0x00..=0x3f => pixel = index[usize::from(chunk)],
                0x40..=0x7f => {
                    let dr = ((chunk >> 4) & 3).wrapping_sub(2);
                    let dg = ((chunk >> 2) & 3).wrapping_sub(2);
                    let db = (chunk & 3).wrapping_sub(2);
                    pixel[0] = pixel[0].wrapping_add(dr);
                    pixel[1] = pixel[1].wrapping_add(dg);
                    pixel[2] = pixel[2].wrapping_add(db);
                }
                0x80..=0xbf => {
                    let dg = (chunk & 63).wrapping_sub(32);
                    let differences = data.next()?;
                    let dr = dg.wrapping_add((differences >> 4).wrapping_sub(8));
                    let db = dg.wrapping_add((differences & 15).wrapping_sub(8));
                    pixel[0] = pixel[0].wrapping_add(dr);
                    pixel[1] = pixel[1].wrapping_add(dg);
                    pixel[2] = pixel[2].wrapping_add(db);
                }
                _ => remaining_run = chunk & 63,
            }
            let [r, g, b, a] = pixel.map(usize::from);
            index[(r * 3 + g * 5 + b * 7 + a * 11) % 64] = pixel;
        }
        Some([pixel[0], pixel[1], pixel[2]])
    })
    .take(pixels)
}
