//! PDF document information dictionary via lopdf.

use crate::lang::{tr, trs};
use super::{MetaValue, Sink};
use lopdf::{Document, Object};
use std::path::Path;

fn decode(bytes: &[u8]) -> String {
    if bytes.len() >= 2 && bytes[0] == 0xFE && bytes[1] == 0xFF {
        let units: Vec<u16> = bytes[2..].chunks(2).filter(|c| c.len() == 2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
        return String::from_utf16_lossy(&units);
    }
    if bytes.len() >= 3 && bytes[0] == 0xEF && bytes[1] == 0xBB && bytes[2] == 0xBF {
        return String::from_utf8_lossy(&bytes[3..]).into_owned();
    }
    // PDFDocEncoding is Latin-1 for the printable range we care about.
    bytes.iter().map(|b| *b as char).collect()
}

pub(super) fn read(path: &Path, s: &mut Sink) -> Result<(), String> {
    let doc = Document::load(path).map_err(|e| trs(format!("Không đọc được PDF: {e}"), format!("Cannot read the PDF: {e}")))?;
    if doc.is_encrypted() {
        return Err(tr("PDF được mã hoá — không đọc được thông tin tài liệu", "Encrypted PDF — the document information cannot be read").into());
    }
    let src = "PDF Info";
    let pages = doc.get_pages().len();
    if pages > 0 {
        s.push("Pdf.Pages", "Pages", "PDF Page tree", MetaValue::Int(pages as i64));
    }
    let info = match doc.trailer.get(b"Info") {
        Ok(Object::Reference(id)) => doc.get_object(*id).ok().and_then(|o| o.as_dict().ok()),
        Ok(Object::Dictionary(d)) => Some(d),
        _ => None,
    };
    let Some(info) = info else { return Ok(()) };
    for (key, raw) in [("Pdf.Title", "Title"), ("Pdf.Author", "Author"), ("Pdf.Subject", "Subject"), ("Pdf.Producer", "Producer")] {
        if let Ok(Object::String(b, _)) = info.get(raw.as_bytes()) {
            s.push(key, raw, src, MetaValue::Text(decode(b)));
        }
    }
    if let Ok(Object::String(b, _)) = info.get(b"CreationDate") {
        if let Some(v) = crate::template::parse_datetime_loose(&decode(b)) {
            s.push("Pdf.Created", "CreationDate", src, v);
        }
    }
    Ok(())
}
