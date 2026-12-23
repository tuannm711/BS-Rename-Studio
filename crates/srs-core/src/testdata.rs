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
