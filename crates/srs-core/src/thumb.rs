//! Small previews of JPEG and PNG files.

use crate::fsops;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};
use std::io::{BufRead, BufReader, Cursor, Seek};
use std::path::Path;

/// Larger images are not decoded.
pub const MAX_PIXELS: u64 = 100_000_000;
const MAX_ALLOC: u64 = 512 << 20;

pub struct Thumb {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

/// `ext` in lower case, without the dot.
pub fn supported(ext: &str) -> bool {
    matches!(ext, "jpg" | "jpeg" | "jpe" | "jfif" | "png")
}

/// The embedded preview and the orientation, from the EXIF block.
fn exif_info(path: &Path) -> (Option<Vec<u8>>, Orientation) {
    let read = || {
        let mut r = BufReader::new(std::fs::File::open(path).ok()?);
        let e = exif::Reader::new().read_from_container(&mut r).ok()?;
        let num = |t, i| e.get_field(t, i).and_then(|f| f.value.get_uint(0));
        let small = || {
            let at = num(exif::Tag::JPEGInterchangeFormat, exif::In::THUMBNAIL)? as usize;
            let len = num(exif::Tag::JPEGInterchangeFormatLength, exif::In::THUMBNAIL)? as usize;
            Some(e.buf().get(at..at.checked_add(len)?)?.to_vec())
        };
        let turn = num(exif::Tag::Orientation, exif::In::PRIMARY).and_then(|v| Orientation::from_exif(v as u8));
        Some((small(), turn.unwrap_or(Orientation::NoTransforms)))
    };
    read().unwrap_or((None, Orientation::NoTransforms))
}

fn decode<R: BufRead + Seek>(mut r: ImageReader<R>) -> Result<DynamicImage, String> {
    let mut limits = Limits::default();
    limits.max_alloc = Some(MAX_ALLOC);
    r.limits(limits);
    let d = r.into_decoder().map_err(|e| e.to_string())?;
    let (w, h) = d.dimensions();
    if w as u64 * h as u64 > MAX_PIXELS {
        return Err(format!("{w}×{h}"));
    }
    DynamicImage::from_decoder(d).map_err(|e| e.to_string())
}

/// Cameras store previews as 4:3 with black bars around pictures of another shape.
fn without_bars(small: DynamicImage, (w, h): (usize, usize)) -> DynamicImage {
    let (sw, sh) = (small.width() as f64, small.height() as f64);
    let want = w as f64 / h.max(1) as f64;
    let (cw, ch) = if sw / sh > want { (sh * want, sh) } else { (sw, sw / want) };
    let (cw, ch) = (cw.round().max(1.0) as u32, ch.round().max(1.0) as u32);
    small.crop_imm((small.width() - cw) / 2, (small.height() - ch) / 2, cw, ch)
}

fn load_inner(path: &Path, side: u32) -> Result<Thumb, String> {
    let path = &*fsops::long_path(path);
    let (small, orientation) = exif_info(path);
    let small = small.and_then(|b| decode(ImageReader::with_format(Cursor::new(b), ImageFormat::Jpeg)).ok()).filter(|i| i.width().max(i.height()) >= side / 2);
    let mut img = match (small, imagesize::size(path)) {
        (Some(i), Ok(s)) => without_bars(i, (s.width, s.height)),
        _ => decode(ImageReader::open(path).and_then(|r| r.with_guessed_format()).map_err(|e| e.to_string())?)?,
    };
    if img.width().max(img.height()) > side {
        img = img.thumbnail(side, side);
    }
    img.apply_orientation(orientation);
    let i = img.into_rgba8();
    Ok(Thumb { width: i.width() as usize, height: i.height() as usize, rgba: i.into_raw() })
}

/// Decode `path` to at most `side` pixels on the longer side, turned the way it
/// should be shown. A damaged file is an error, never a crash.
pub fn load(path: &Path, side: u32) -> Result<Thumb, String> {
    std::panic::catch_unwind(|| load_inner(path, side)).unwrap_or_else(|_| Err("panic".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testdata::{photo, Photo};

    fn file(name: &str, bytes: &[u8]) -> (tempfile::TempDir, std::path::PathBuf) {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join(name);
        std::fs::write(&p, bytes).unwrap();
        (d, p)
    }

    fn near(t: &Thumb, x: usize, y: usize, want: [u8; 3]) -> bool {
        let i = (y * t.width + x) * 4;
        t.rgba[i..i + 3].iter().zip(want).all(|(a, b)| a.abs_diff(b) < 40)
    }

    #[test]
    fn scales_down_and_turns() {
        // left half red, right half blue, to be shown a quarter turn clockwise
        let (_d, p) = file("a.jpg", &photo(&Photo { size: (400, 200), left: [220, 30, 30], right: [30, 30, 220], orientation: 6, ..Default::default() }));
        let t = load(&p, 100).unwrap();
        assert_eq!((t.width, t.height), (50, 100));
        assert!(near(&t, 25, 10, [220, 30, 30]) && near(&t, 25, 90, [30, 30, 220]));
    }

    #[test]
    fn prefers_the_embedded_preview_and_cuts_its_bars() {
        // the preview is green so that it can be told from the picture
        let (_d, p) = file("a.jpg", &photo(&Photo { size: (300, 200), left: [220, 30, 30], right: [220, 30, 30], preview: Some([30, 200, 30]), ..Default::default() }));
        let t = load(&p, 192).unwrap();
        assert_eq!((t.width, t.height), (160, 107));
        assert!(near(&t, 80, 2, [30, 200, 30]) && near(&t, 80, 104, [30, 200, 30]), "no black bars left");
    }

    #[test]
    fn png_and_damaged_files() {
        let mut png = Vec::new();
        DynamicImage::new_rgba8(10, 20).write_to(&mut Cursor::new(&mut png), ImageFormat::Png).unwrap();
        let (_d, p) = file("a.png", &png);
        assert_eq!(load(&p, 100).map(|t| (t.width, t.height)).unwrap(), (10, 20), "never enlarged");
        let jpg = photo(&Photo::default());
        for bytes in [&png[..40], &jpg[..30], b"", b"not a picture", &crate::testdata::jpeg_with_exif("2024:05:01 08:30:00", "A", "B")] {
            let (_d, p) = file("bad.jpg", bytes);
            assert!(load(&p, 100).is_err());
        }
        assert!(load(Path::new("/no/such.jpg"), 100).is_err());
    }

    #[test]
    fn huge_pictures_are_refused_by_their_size_alone() {
        let mut png = Vec::new();
        DynamicImage::new_luma8(8, 8).write_to(&mut Cursor::new(&mut png), ImageFormat::Png).unwrap();
        // 20 000 × 20 000 in the header, with a matching checksum
        png[16..24].copy_from_slice(&[0, 0, 0x4E, 0x20, 0, 0, 0x4E, 0x20]);
        let crc = png[12..29].iter().fold(!0u32, |c, b| (0..8).fold(c ^ *b as u32, |c, _| if c & 1 == 1 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 }));
        png[29..33].copy_from_slice(&(!crc).to_be_bytes());
        let (_d, p) = file("huge.png", &png);
        assert_eq!(load(&p, 100).err().as_deref(), Some("20000×20000"));
    }
}
