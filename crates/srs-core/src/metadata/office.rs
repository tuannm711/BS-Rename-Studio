//! Office Open XML (docx/xlsx/pptx) core and app properties.

use crate::lang::trs;
use super::{MetaValue, Sink};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::io::Read;
use std::path::Path;

fn read_part(zip: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Option<String> {
    let mut f = zip.by_name(name).ok()?;
    if f.size() > 4 * 1024 * 1024 {
        return None;
    }
    let mut s = String::new();
    f.read_to_string(&mut s).ok()?;
    Some(s)
}

/// (local element name, text) pairs of the leaf elements.
fn leaves(xml: &str) -> Vec<(String, String)> {
    let mut r = Reader::from_str(xml);
    let mut out = Vec::new();
    let mut stack: Vec<String> = Vec::new();
    let mut text = String::new();
    loop {
        match r.read_event() {
            Ok(Event::Start(e)) => {
                stack.push(String::from_utf8_lossy(e.local_name().as_ref()).into_owned());
                text.clear();
            }
            Ok(Event::Text(t)) => {
                if let Ok(u) = t.unescape() {
                    text.push_str(&u);
                }
            }
            Ok(Event::End(_)) => {
                if let Some(name) = stack.pop() {
                    if !text.trim().is_empty() {
                        out.push((name, text.trim().to_string()));
                    }
                    text.clear();
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}

pub(super) fn read(path: &Path, s: &mut Sink) -> Result<(), String> {
    let f = std::fs::File::open(path).map_err(|e| trs(format!("Không mở được file: {e}"), format!("Cannot open the file: {e}")))?;
    let mut zip = zip::ZipArchive::new(f).map_err(|e| trs(format!("Không phải gói Office hợp lệ: {e}"), format!("Not a valid Office file: {e}")))?;
    if let Some(core) = read_part(&mut zip, "docProps/core.xml") {
        let src = "docProps/core.xml";
        for (name, text) in leaves(&core) {
            match name.as_str() {
                "title" => s.push("Office.Title", "dc:title", src, MetaValue::Text(text)),
                "creator" => s.push("Office.Author", "dc:creator", src, MetaValue::Text(text)),
                "subject" => s.push("Office.Subject", "dc:subject", src, MetaValue::Text(text)),
                "keywords" => s.push("Office.Keywords", "cp:keywords", src, MetaValue::Text(text)),
                "lastModifiedBy" => s.push("Office.LastModifiedBy", "cp:lastModifiedBy", src, MetaValue::Text(text)),
                "created" => {
                    if let Some(v) = crate::template::parse_datetime_loose(&text) {
                        s.push("Office.Created", "dcterms:created", src, v)
                    }
                }
                "modified" => {
                    if let Some(v) = crate::template::parse_datetime_loose(&text) {
                        s.push("Office.Modified", "dcterms:modified", src, v)
                    }
                }
                _ => {}
            }
        }
    }
    if let Some(app) = read_part(&mut zip, "docProps/app.xml") {
        let src = "docProps/app.xml";
        for (name, text) in leaves(&app) {
            match name.as_str() {
                "Company" => s.push("Office.Company", "Company", src, MetaValue::Text(text)),
                "Pages" | "Slides" => {
                    if let Ok(n) = text.parse::<i64>() {
                        s.push("Office.Pages", &name, src, MetaValue::Int(n))
                    }
                }
                _ => {}
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn reads_core_props() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.docx");
        let f = std::fs::File::create(&p).unwrap();
        let mut z = zip::ZipWriter::new(f);
        let o: zip::write::SimpleFileOptions = zip::write::SimpleFileOptions::default();
        z.start_file("docProps/core.xml", o).unwrap();
        z.write_all(br#"<?xml version="1.0"?><cp:coreProperties xmlns:cp="x" xmlns:dc="y" xmlns:dcterms="z"><dc:title>B&#225;o c&#225;o</dc:title><dc:creator>Lan</dc:creator><dcterms:created>2025-03-01T08:00:00Z</dcterms:created></cp:coreProperties>"#).unwrap();
        z.start_file("docProps/app.xml", o).unwrap();
        z.write_all(br#"<Properties><Pages>12</Pages><Company>ACME</Company></Properties>"#).unwrap();
        z.finish().unwrap();
        let mut s = Sink { fields: vec![] };
        read(&p, &mut s).unwrap();
        let get = |k: &str| s.fields.iter().find(|f| f.key == k).map(|f| f.value.clone());
        assert_eq!(get("Office.Title"), Some(MetaValue::Text("Báo cáo".into())));
        assert_eq!(get("Office.Author"), Some(MetaValue::Text("Lan".into())));
        assert_eq!(get("Office.Pages"), Some(MetaValue::Int(12)));
        assert!(matches!(get("Office.Created"), Some(MetaValue::DateTime { offset_min: Some(0), .. })));
    }
}
