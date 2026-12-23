//! Images: EXIF via kamadak-exif (JPEG, TIFF, HEIF, PNG, WebP and TIFF-based RAW),
//! pixel size via imagesize.

use crate::lang::trs;
use super::{MetaOptions, MetaValue, Sink};
use exif::{In, Tag, Value};
use std::path::Path;

fn ascii(v: &Value) -> Option<String> {
    match v {
        Value::Ascii(parts) => {
            let s: Vec<String> = parts.iter().map(|b| String::from_utf8_lossy(b).trim_end_matches('\0').trim().to_string()).collect();
            let s = s.join(" ").trim().to_string();
            if s.is_empty() { None } else { Some(s) }
        }
        _ => None,
    }
}

fn rational(v: &Value) -> Option<f64> {
    match v {
        Value::Rational(r) if !r.is_empty() && r[0].denom != 0 => Some(r[0].to_f64()),
        Value::SRational(r) if !r.is_empty() && r[0].denom != 0 => Some(r[0].to_f64()),
        _ => v.get_uint(0).map(|u| u as f64),
    }
}

fn date(exif: &exif::Exif, tag: Tag, offset_tag: Tag) -> Option<MetaValue> {
    let f = exif.get_field(tag, In::PRIMARY)?;
    let Value::Ascii(parts) = &f.value else { return None };
    let first = parts.first()?;
    let mut dt = exif::DateTime::from_ascii(first).ok()?;
    if let Some(off) = exif.get_field(offset_tag, In::PRIMARY) {
        if let Value::Ascii(o) = &off.value {
            if let Some(ob) = o.first() {
                let _ = dt.parse_offset(ob);
            }
        }
    }
    let d = chrono::NaiveDate::from_ymd_opt(dt.year as i32, dt.month as u32, dt.day as u32)?;
    let t = d.and_hms_nano_opt(dt.hour as u32, dt.minute as u32, dt.second as u32, dt.nanosecond.unwrap_or(0))?;
    Some(MetaValue::DateTime { dt: t, offset_min: dt.offset.map(|o| o as i32) })
}

fn gps(exif: &exif::Exif, tag: Tag, ref_tag: Tag) -> Option<f64> {
    let f = exif.get_field(tag, In::PRIMARY)?;
    let Value::Rational(r) = &f.value else { return None };
    if r.len() < 3 || r.iter().any(|x| x.denom == 0) {
        return None;
    }
    let mut v = r[0].to_f64() + r[1].to_f64() / 60.0 + r[2].to_f64() / 3600.0;
    if let Some(rf) = exif.get_field(ref_tag, In::PRIMARY).and_then(|f| ascii(&f.value)) {
        if rf.starts_with('S') || rf.starts_with('W') {
            v = -v;
        }
    }
    Some((v * 1e6).round() / 1e6)
}

pub(super) fn read(path: &Path, s: &mut Sink, opts: MetaOptions) -> Result<(), String> {
    if let Ok(sz) = imagesize::size(path) {
        s.push("Image.Width", "PixelWidth", "imagesize", MetaValue::Int(sz.width as i64));
        s.push("Image.Height", "PixelHeight", "imagesize", MetaValue::Int(sz.height as i64));
    }
    let file = std::fs::File::open(path).map_err(|e| trs(format!("Không mở được file: {e}"), format!("Cannot open the file: {e}")))?;
    let mut br = std::io::BufReader::new(file);
    let exif = match exif::Reader::new().read_from_container(&mut br) {
        Ok(e) => e,
        Err(exif::Error::NotFound(_)) => return Ok(()), // no EXIF block is normal (PNG, screenshots…)
        Err(e) => {
            if s.fields.is_empty() {
                return Err(trs(format!("EXIF hỏng hoặc không đọc được: {e}"), format!("Damaged or unreadable EXIF: {e}")));
            }
            return Ok(());
        }
    };
    let src = "EXIF";
    if let Some(v) = date(&exif, Tag::DateTimeOriginal, Tag::OffsetTimeOriginal) {
        s.push("Exif.DateTaken", "DateTimeOriginal", src, v);
    }
    if let Some(v) = date(&exif, Tag::DateTimeDigitized, Tag::OffsetTimeDigitized) {
        s.push("Exif.DateDigitized", "DateTimeDigitized", src, v);
    }
    if let Some(v) = date(&exif, Tag::DateTime, Tag::OffsetTime) {
        s.push("Exif.DateModified", "DateTime", src, v);
    }
    for (key, tag, raw) in [
        ("Exif.CameraMake", Tag::Make, "Make"),
        ("Exif.CameraModel", Tag::Model, "Model"),
        ("Exif.LensModel", Tag::LensModel, "LensModel"),
    ] {
        if let Some(v) = exif.get_field(tag, In::PRIMARY).and_then(|f| ascii(&f.value)) {
            s.push(key, raw, src, MetaValue::Text(v));
        }
    }
    if let Some(f) = exif.get_field(Tag::PhotographicSensitivity, In::PRIMARY) {
        if let Some(u) = f.value.get_uint(0) {
            s.push("Exif.Iso", "PhotographicSensitivity", src, MetaValue::Int(u as i64));
        }
    }
    if let Some(v) = exif.get_field(Tag::FNumber, In::PRIMARY).and_then(|f| rational(&f.value)) {
        s.push("Exif.FNumber", "FNumber", src, MetaValue::Float(v));
    }
    if let Some(f) = exif.get_field(Tag::ExposureTime, In::PRIMARY) {
        if let Value::Rational(r) = &f.value {
            if let Some(x) = r.first() {
                if x.denom != 0 {
                    let text = if x.num < x.denom && x.num != 0 {
                        format!("1-{}", (x.denom as f64 / x.num as f64).round() as i64)
                    } else {
                        crate::template::trim_float(x.to_f64())
                    };
                    s.push("Exif.ExposureTime", "ExposureTime", src, MetaValue::Text(text));
                }
            }
        }
    }
    if let Some(v) = exif.get_field(Tag::FocalLength, In::PRIMARY).and_then(|f| rational(&f.value)) {
        s.push("Exif.FocalLength", "FocalLength", src, MetaValue::Float(v));
    }
    if let Some(u) = exif.get_field(Tag::Orientation, In::PRIMARY).and_then(|f| f.value.get_uint(0)) {
        s.push("Exif.Orientation", "Orientation", src, MetaValue::Int(u as i64));
    }
    if !s.fields.iter().any(|f| f.key == "Image.Width") {
        if let Some(u) = exif.get_field(Tag::PixelXDimension, In::PRIMARY).and_then(|f| f.value.get_uint(0)) {
            s.push("Image.Width", "PixelXDimension", src, MetaValue::Int(u as i64));
        }
        if let Some(u) = exif.get_field(Tag::PixelYDimension, In::PRIMARY).and_then(|f| f.value.get_uint(0)) {
            s.push("Image.Height", "PixelYDimension", src, MetaValue::Int(u as i64));
        }
    }
    if opts.allow_gps {
        if let Some(v) = gps(&exif, Tag::GPSLatitude, Tag::GPSLatitudeRef) {
            s.push("Exif.GpsLat", "GPSLatitude", src, MetaValue::Float(v));
        }
        if let Some(v) = gps(&exif, Tag::GPSLongitude, Tag::GPSLongitudeRef) {
            s.push("Exif.GpsLon", "GPSLongitude", src, MetaValue::Float(v));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::metadata::{read, tests::entry, MetaOptions, ReadStatus};

    #[test]
    fn reads_exif_from_jpeg() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("IMG_1.jpg");
        std::fs::write(&p, crate::testdata::jpeg_with_exif("2024:05:01 08:30:00", "Canon", "EOS R6")).unwrap();
        let rec = read(&entry(p), MetaOptions::default());
        assert_eq!(rec.status, ReadStatus::Ok);
        let get = |k: &str| rec.get(k).map(|v| v.display()).unwrap_or_default();
        assert_eq!(get("Exif.CameraMake"), "Canon");
        assert_eq!(get("Exif.CameraModel"), "EOS R6");
        assert!(get("Exif.DateTaken").starts_with("2024-05-01"), "{}", get("Exif.DateTaken"));
        assert_eq!(get("Image.Width"), "32");
    }
}
