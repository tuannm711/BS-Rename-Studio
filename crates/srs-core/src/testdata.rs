//! Small, valid sample files for tests and for the demo generator
//! (`cargo run -p srs-core --example make_demo`). Not used by the app itself.

use exif::{Field, In, Tag, Value};

/// A tiny JPEG (header-only, 32×16) carrying an EXIF block with
/// DateTimeOriginal ("YYYY:MM:DD HH:MM:SS"), camera make and model.
pub fn jpeg_with_exif(date_taken: &str, make: &str, model: &str) -> Vec<u8> {
    let f_date = Field { tag: Tag::DateTimeOriginal, ifd_num: In::PRIMARY, value: Value::Ascii(vec![date_taken.as_bytes().to_vec()]) };
    let f_make = Field { tag: Tag::Make, ifd_num: In::PRIMARY, value: Value::Ascii(vec![make.as_bytes().to_vec()]) };
    let f_model = Field { tag: Tag::Model, ifd_num: In::PRIMARY, value: Value::Ascii(vec![model.as_bytes().to_vec()]) };
    let f_iso = Field { tag: Tag::PhotographicSensitivity, ifd_num: In::PRIMARY, value: Value::Short(vec![200]) };
    let mut w = exif::experimental::Writer::new();
    w.push_field(&f_date);
    w.push_field(&f_make);
    w.push_field(&f_model);
    w.push_field(&f_iso);
    let mut tiff = std::io::Cursor::new(Vec::new());
    w.write(&mut tiff, true).expect("write exif");
    let tiff = tiff.into_inner();

    let mut out = vec![0xFF, 0xD8];
    let len = (2 + 6 + tiff.len()) as u16;
    out.extend([0xFF, 0xE1]);
    out.extend(len.to_be_bytes());
    out.extend(b"Exif\0\0");
    out.extend(&tiff);
    // SOF0: 8-bit, height 16, width 32, one component
    out.extend([0xFF, 0xC0, 0x00, 0x0B, 0x08, 0x00, 0x10, 0x00, 0x20, 0x01, 0x01, 0x11, 0x00]);
    out.extend([0xFF, 0xD9]);
    out
}

/// A real picture for [`photo`].
pub struct Photo<'a> {
    pub size: (u32, u32),
    /// Colours of the two halves.
    pub left: [u8; 3],
    pub right: [u8; 3],
    /// EXIF orientation, 1–8.
    pub orientation: u16,
    /// Colour of an embedded 160×120 preview, with black bars like a camera makes.
    pub preview: Option<[u8; 3]>,
    pub date_taken: &'a str,
    pub make: &'a str,
    pub model: &'a str,
}

impl Default for Photo<'_> {
    fn default() -> Self {
        Photo { size: (64, 48), left: [200, 120, 60], right: [60, 120, 200], orientation: 1, preview: None, date_taken: "2024:05:01 08:30:00", make: "Canon", model: "EOS R6" }
    }
}

fn jpeg(w: u32, h: u32, colour: impl Fn(u32, u32) -> [u8; 3]) -> Vec<u8> {
    let img = image::RgbImage::from_fn(w, h, |x, y| image::Rgb(colour(x, y)));
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Jpeg).expect("encode");
    out.into_inner()
}

/// A JPEG that can be decoded, with an EXIF block.
pub fn photo(p: &Photo) -> Vec<u8> {
    let (w, h) = p.size;
    let body = jpeg(w, h, |x, _| if x < w / 2 { p.left } else { p.right });
    let preview = p.preview.map(|c| {
        let tall = (160 * h / w).min(120);
        jpeg(160, 120, |_, y| if y.abs_diff(60) <= tall / 2 { c } else { [0, 0, 0] })
    });
    let text = |tag, s: &str| Field { tag, ifd_num: In::PRIMARY, value: Value::Ascii(vec![s.as_bytes().to_vec()]) };
    let fields = [
        text(Tag::DateTimeOriginal, p.date_taken),
        text(Tag::Make, p.make),
        text(Tag::Model, p.model),
        Field { tag: Tag::Orientation, ifd_num: In::PRIMARY, value: Value::Short(vec![p.orientation]) },
        Field { tag: Tag::PhotographicSensitivity, ifd_num: In::PRIMARY, value: Value::Short(vec![200]) },
    ];
    let mut wr = exif::experimental::Writer::new();
    fields.iter().for_each(|f| wr.push_field(f));
    if let Some(d) = &preview {
        wr.set_jpeg(d, In::THUMBNAIL);
    }
    let mut tiff = std::io::Cursor::new(Vec::new());
    wr.write(&mut tiff, true).expect("write exif");
    let tiff = tiff.into_inner();
    let mut out = vec![0xFF, 0xD8, 0xFF, 0xE1];
    out.extend(((2 + 6 + tiff.len()) as u16).to_be_bytes());
    out.extend(b"Exif\0\0");
    out.extend(&tiff);
    out.extend(&body[2..]);
    out
}
