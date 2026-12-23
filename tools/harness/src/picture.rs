//! The pictures the windowed client saves (`client/src/png.c`), read back to look for a colour in them: 8-bit RGB
//! rows with no filter, in stored deflate blocks. Any other PNG is refused, and nothing is inflated.

use std::fs;
use std::path::Path;

pub type Rgb = [u8; 3];

const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
/// 8 bits a channel, RGB, and the only compression, filter and interlace methods the client writes.
const FORMAT: [u8; 5] = [8, 2, 0, 0, 0];
/// The zlib header of a stream before its deflate blocks, and the checksum after them.
const ZLIB_HEADER_BYTES: usize = 2;
const ZLIB_CHECKSUM_BYTES: usize = 4;

#[derive(Debug)]
pub struct Picture {
    width: usize,
    height: usize,
    /// Top row first.
    pixels: Vec<Rgb>,
}

/// Takes `count` bytes off the front of `bytes`.
fn take<'a>(bytes: &mut &'a [u8], count: usize) -> Result<&'a [u8], String> {
    let (taken, rest) = bytes.split_at_checked(count).ok_or("it ends short")?;
    *bytes = rest;
    Ok(taken)
}

fn take_be32(bytes: &mut &[u8]) -> Result<usize, String> {
    let taken = take(bytes, 4)?.try_into().expect("4 bytes");
    usize::try_from(u32::from_be_bytes(taken)).map_err(|error| error.to_string())
}

/// What the stored deflate blocks of a zlib stream hold.
fn stored(mut zlib: &[u8]) -> Result<Vec<u8>, String> {
    take(&mut zlib, ZLIB_HEADER_BYTES)?;
    let mut rows = Vec::with_capacity(zlib.len());
    loop {
        let head = take(&mut zlib, 5)?;
        let last = match head[0] {
            0 => false,
            1 => true,
            _ => return Err("its pixels are compressed, which the client's are not".to_owned()),
        };
        let (count, check) = (u16::from_le_bytes([head[1], head[2]]), u16::from_le_bytes([head[3], head[4]]));
        if count != !check {
            return Err("a block's length does not match its check".to_owned());
        }
        rows.extend_from_slice(take(&mut zlib, usize::from(count))?);
        if last {
            break;
        }
    }
    if zlib.len() == ZLIB_CHECKSUM_BYTES {
        Ok(rows)
    } else {
        Err("its pixels do not end with their checksum".to_owned())
    }
}

impl Picture {
    pub fn read(path: &Path) -> Result<Self, String> {
        let bytes = fs::read(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        Self::parse(&bytes).map_err(|why| format!("{} is no picture of the client's: {why}", path.display()))
    }

    fn parse(mut bytes: &[u8]) -> Result<Self, String> {
        if take(&mut bytes, SIGNATURE.len())? != SIGNATURE {
            return Err("it is no PNG".to_owned());
        }
        let mut size = None;
        let mut zlib = Vec::new();
        loop {
            let count = take_be32(&mut bytes)?;
            let kind = take(&mut bytes, 4)?;
            let mut data = take(&mut bytes, count)?;
            take(&mut bytes, 4)?;
            match kind {
                b"IHDR" => {
                    size = Some((take_be32(&mut data)?, take_be32(&mut data)?));
                    if data != FORMAT {
                        return Err(format!("its format is {data:?}, not 8-bit RGB"));
                    }
                }
                b"IDAT" => zlib.extend_from_slice(data),
                b"IEND" => break,
                _ => {}
            }
        }
        let (width, height) = size.filter(|&(width, height)| width > 0 && height > 0).ok_or("it has no size")?;
        let rows = stored(&zlib)?;
        let row_bytes = 1 + width * 3;
        if rows.len() != row_bytes * height {
            return Err(format!("it holds {} bytes for {width} by {height} pixels", rows.len()));
        }
        let mut pixels = Vec::with_capacity(width * height);
        for row in rows.chunks_exact(row_bytes) {
            if row[0] != 0 {
                return Err(format!("a row has filter {}, which the client writes none of", row[0]));
            }
            pixels.extend_from_slice(row[1..].as_chunks::<3>().0);
        }
        Ok(Self { width, height, pixels })
    }

    /// The pixel in the middle, where the eyes look.
    pub fn middle(&self) -> Rgb {
        self.pixels[self.height / 2 * self.width + self.width / 2]
    }

    /// How many pixels are exactly `colour`.
    pub fn count(&self, colour: Rgb) -> usize {
        self.pixels.iter().filter(|&&pixel| pixel == colour).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(kind: [u8; 4], data: &[u8]) -> Vec<u8> {
        let count = u32::try_from(data.len()).expect("a short chunk");
        [&count.to_be_bytes()[..], &kind, data, &[0; 4]].concat()
    }

    fn block(last: bool, bytes: &[u8]) -> Vec<u8> {
        let count = u16::try_from(bytes.len()).expect("a short block");
        [&[u8::from(last)][..], &count.to_le_bytes(), &(!count).to_le_bytes(), bytes].concat()
    }

    fn png(format: &[u8], blocks: &[u8]) -> Vec<u8> {
        let size = [0, 0, 0, 3, 0, 0, 0, 2];
        let zlib = [&[0x78, 1][..], blocks, &[0; 4]].concat();
        [SIGNATURE, &chunk(*b"IHDR", &[&size[..], format].concat()), &chunk(*b"IDAT", &zlib), &chunk(*b"IEND", &[])]
            .concat()
    }

    /// Three by two: red but for the middle of the lower row.
    const ROWS: [u8; 20] = [0, 9, 0, 0, 9, 0, 0, 9, 0, 0, 0, 9, 0, 0, 1, 2, 3, 9, 0, 0];

    #[test]
    fn a_picture_is_read_over_its_blocks_and_its_middle_and_colours_told() {
        let blocks = [block(false, &ROWS[..7]), block(true, &ROWS[7..])].concat();
        let picture = Picture::parse(&png(&FORMAT, &blocks)).expect("the client's form");
        assert_eq!((picture.width, picture.height), (3, 2));
        assert_eq!(picture.middle(), [1, 2, 3]);
        assert_eq!((picture.count([9, 0, 0]), picture.count([1, 2, 3]), picture.count([9, 0, 1])), (5, 1, 0));
    }

    #[test]
    fn any_other_file_is_refused() {
        let refused = |bytes: &[u8]| Picture::parse(bytes).expect_err("refused");
        let whole = png(&FORMAT, &block(true, &ROWS));
        assert!(refused(b"GIF89a, and more").contains("no PNG"));
        assert!(refused(&whole[..whole.len() - 13]).contains("ends short"));
        assert!(refused(&png(&[8, 6, 0, 0, 0], &block(true, &ROWS))).contains("not 8-bit RGB"));
        assert!(refused(&png(&FORMAT, &block(true, &ROWS[..19]))).contains("19 bytes for 3 by 2"));
        let mut filtered = ROWS;
        filtered[10] = 1;
        assert!(refused(&png(&FORMAT, &block(true, &filtered))).contains("filter 1"));
        let mut compressed = block(true, &ROWS);
        compressed[0] = 5;
        assert!(refused(&png(&FORMAT, &compressed)).contains("compressed"));
    }
}
