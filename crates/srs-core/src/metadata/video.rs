//! Video container reader (no external tools): ISO-BMFF (MP4/MOV/M4V/3GP),
//! Matroska/WebM (EBML) and AVI (RIFF). Reads only header structures.

use crate::lang::{tr, trs};
use super::{MetaValue, Sink};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

const MAX_BOX: u64 = 64 * 1024 * 1024;

pub(super) fn read(path: &Path, s: &mut Sink) -> Result<(), String> {
    let mut f = File::open(path).map_err(|e| trs(format!("Không mở được file: {e}"), format!("Cannot open the file: {e}")))?;
    let mut head = [0u8; 12];
    let n = f.read(&mut head).map_err(|e| e.to_string())?;
    if n < 12 {
        return Err(tr("File video quá ngắn", "The video file is too short").into());
    }
    f.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    if &head[0..4] == b"RIFF" && &head[8..12] == b"AVI " {
        return avi(&mut f, s);
    }
    if head[0..4] == [0x1A, 0x45, 0xDF, 0xA3] {
        return mkv(&mut f, s);
    }
    if &head[4..8] == b"ftyp" || &head[4..8] == b"moov" || &head[4..8] == b"wide" || &head[4..8] == b"mdat" || &head[4..8] == b"free" {
        return mp4(&mut f, s);
    }
    Err(tr("Chưa hỗ trợ đọc thông số của định dạng video này", "This video format is not supported").into())
}

// ---------------------------------------------------------------- MP4 / MOV

fn be_u32(b: &[u8], o: usize) -> Option<u32> {
    b.get(o..o + 4).map(|x| u32::from_be_bytes([x[0], x[1], x[2], x[3]]))
}
fn be_u64(b: &[u8], o: usize) -> Option<u64> {
    b.get(o..o + 8).map(|x| u64::from_be_bytes([x[0], x[1], x[2], x[3], x[4], x[5], x[6], x[7]]))
}

/// Iterate child boxes of a buffer: (type, payload).
fn boxes(buf: &[u8]) -> Vec<([u8; 4], &[u8])> {
    let mut out = Vec::new();
    let mut o = 0usize;
    while o + 8 <= buf.len() {
        let size = be_u32(buf, o).unwrap_or(0) as u64;
        let mut t = [0u8; 4];
        t.copy_from_slice(&buf[o + 4..o + 8]);
        let (hdr, size) = match size {
            1 => match be_u64(buf, o + 8) {
                Some(s) => (16u64, s),
                None => break,
            },
            0 => (8, (buf.len() - o) as u64),
            s => (8, s),
        };
        if size < hdr || o as u64 + size > buf.len() as u64 {
            break;
        }
        out.push((t, &buf[o + hdr as usize..o + size as usize]));
        o += size as usize;
    }
    out
}

fn mac_epoch(secs: u64) -> Option<MetaValue> {
    if secs == 0 {
        return None;
    }
    let unix = secs as i64 - 2_082_844_800;
    let dt = chrono::DateTime::from_timestamp(unix, 0)?;
    Some(MetaValue::DateTime { dt: dt.naive_utc(), offset_min: Some(0) })
}

fn mp4(f: &mut File, s: &mut Sink) -> Result<(), String> {
    let len = f.metadata().map_err(|e| e.to_string())?.len();
    let mut pos = 0u64;
    let mut moov: Option<Vec<u8>> = None;
    while pos + 8 <= len {
        f.seek(SeekFrom::Start(pos)).map_err(|e| e.to_string())?;
        let mut h = [0u8; 16];
        let got = f.read(&mut h).map_err(|e| e.to_string())?;
        if got < 8 {
            break;
        }
        let size32 = u32::from_be_bytes([h[0], h[1], h[2], h[3]]) as u64;
        let (hdr, size) = match size32 {
            1 if got >= 16 => (16, u64::from_be_bytes([h[8], h[9], h[10], h[11], h[12], h[13], h[14], h[15]])),
            0 => (8, len - pos),
            s => (8, s),
        };
        if size < hdr {
            break;
        }
        if &h[4..8] == b"moov" {
            let body = size - hdr;
            if body > MAX_BOX {
                return Err(tr("Hộp moov quá lớn", "The moov box is too large").into());
            }
            let mut buf = vec![0u8; body as usize];
            f.seek(SeekFrom::Start(pos + hdr)).map_err(|e| e.to_string())?;
            f.read_exact(&mut buf).map_err(|e| trs(format!("moov bị cắt cụt: {e}"), format!("The moov box is cut short: {e}")))?;
            moov = Some(buf);
            break;
        }
        pos += size;
    }
    let moov = moov.ok_or(tr("Không tìm thấy hộp moov (file chưa ghi xong hoặc hỏng)", "No moov box (unfinished or damaged file)"))?;
    let src = "MP4/MOV";
    for (t, p) in boxes(&moov) {
        if &t == b"mvhd" {
            let v = p.first().copied().unwrap_or(0);
            let (created, timescale, duration) = if v == 1 {
                (be_u64(p, 4), be_u32(p, 20), be_u64(p, 24))
            } else {
                (be_u32(p, 4).map(|x| x as u64), be_u32(p, 12), be_u32(p, 16).map(|x| x as u64))
            };
            if let (Some(ts), Some(d)) = (timescale, duration) {
                if ts > 0 && d > 0 && d != u32::MAX as u64 {
                    s.push("Video.Duration", "mvhd.duration", src, MetaValue::Duration(d as f64 / ts as f64));
                }
            }
            if let Some(v) = created.and_then(mac_epoch) {
                s.push("Video.Created", "mvhd.creation_time", src, v);
            }
        }
    }
    for (t, trak) in boxes(&moov) {
        if &t != b"trak" {
            continue;
        }
        let kids = boxes(trak);
        let mdia = kids.iter().find(|(t, _)| t == b"mdia").map(|(_, p)| *p);
        let Some(mdia) = mdia else { continue };
        let mk = boxes(mdia);
        let is_video = mk.iter().any(|(t, p)| t == b"hdlr" && p.get(8..12) == Some(b"vide"));
        if !is_video {
            continue;
        }
        if let Some((_, tkhd)) = kids.iter().find(|(t, _)| t == b"tkhd") {
            if tkhd.len() >= 8 {
                let w = be_u32(tkhd, tkhd.len() - 8).unwrap_or(0) >> 16;
                let h = be_u32(tkhd, tkhd.len() - 4).unwrap_or(0) >> 16;
                if w > 0 && h > 0 {
                    s.push("Video.Width", "tkhd.width", src, MetaValue::Int(w as i64));
                    s.push("Video.Height", "tkhd.height", src, MetaValue::Int(h as i64));
                }
            }
        }
        // fps = samples / (duration / timescale)
        let mdhd = mk.iter().find(|(t, _)| t == b"mdhd").map(|(_, p)| *p);
        let stts = mk
            .iter()
            .find(|(t, _)| t == b"minf")
            .and_then(|(_, p)| boxes(p).into_iter().find(|(t, _)| t == b"stbl"))
            .and_then(|(_, p)| boxes(p).into_iter().find(|(t, _)| t == b"stts"))
            .map(|(_, p)| p);
        if let (Some(md), Some(st)) = (mdhd, stts) {
            let v = md.first().copied().unwrap_or(0);
            let (ts, dur) = if v == 1 { (be_u32(md, 20), be_u64(md, 24)) } else { (be_u32(md, 12), be_u32(md, 16).map(|x| x as u64)) };
            let count = be_u32(st, 4).unwrap_or(0) as usize;
            let mut samples = 0u64;
            for i in 0..count.min(100_000) {
                samples += be_u32(st, 8 + i * 8).unwrap_or(0) as u64;
            }
            if let (Some(ts), Some(dur)) = (ts, dur) {
                if ts > 0 && dur > 0 && samples > 0 {
                    let fps = samples as f64 * ts as f64 / dur as f64;
                    s.push("Video.Fps", "stts", src, MetaValue::Float((fps * 100.0).round() / 100.0));
                }
            }
        }
        break;
    }
    Ok(())
}

// ---------------------------------------------------------------- Matroska

fn read_vint(f: &mut File, keep_marker: bool) -> Option<(u64, usize)> {
    let mut b = [0u8; 1];
    f.read_exact(&mut b).ok()?;
    let first = b[0];
    if first == 0 {
        return None;
    }
    let len = first.leading_zeros() as usize + 1;
    if len > 8 {
        return None;
    }
    let mut v = if keep_marker { first as u64 } else { (first as u64) & ((1u64 << (8 - len)) - 1) };
    let mut all_ones = v == (1u64 << (8 - len)) - 1;
    for _ in 1..len {
        f.read_exact(&mut b).ok()?;
        v = (v << 8) | b[0] as u64;
        all_ones &= b[0] == 0xFF;
    }
    if !keep_marker && all_ones {
        return Some((u64::MAX, len)); // unknown size
    }
    Some((v, len))
}

fn read_body(f: &mut File, size: u64) -> Option<Vec<u8>> {
    if size > 16 * 1024 * 1024 {
        return None;
    }
    let mut buf = vec![0u8; size as usize];
    f.read_exact(&mut buf).ok()?;
    Some(buf)
}

fn uint(b: &[u8]) -> u64 {
    b.iter().take(8).fold(0u64, |a, x| (a << 8) | *x as u64)
}

fn float(b: &[u8]) -> Option<f64> {
    match b.len() {
        4 => Some(f32::from_be_bytes([b[0], b[1], b[2], b[3]]) as f64),
        8 => Some(f64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])),
        _ => None,
    }
}

/// Parse EBML elements from a memory buffer.
fn elems(buf: &[u8]) -> Vec<(u64, &[u8])> {
    let mut out = Vec::new();
    let mut o = 0usize;
    let vint = |b: &[u8], o: usize, keep: bool| -> Option<(u64, usize)> {
        let first = *b.get(o)?;
        if first == 0 {
            return None;
        }
        let len = first.leading_zeros() as usize + 1;
        if len > 8 || o + len > b.len() {
            return None;
        }
        let mut v = if keep { first as u64 } else { (first as u64) & ((1u64 << (8 - len)) - 1) };
        for i in 1..len {
            v = (v << 8) | b[o + i] as u64;
        }
        Some((v, len))
    };
    while o < buf.len() {
        let Some((id, il)) = vint(buf, o, true) else { break };
        let Some((size, sl)) = vint(buf, o + il, false) else { break };
        let start = o + il + sl;
        let end = start.saturating_add(size as usize);
        if end > buf.len() {
            break;
        }
        out.push((id, &buf[start..end]));
        o = end;
    }
    out
}

fn mkv(f: &mut File, s: &mut Sink) -> Result<(), String> {
    let len = f.metadata().map_err(|e| e.to_string())?.len();
    let bad = || tr("Cấu trúc Matroska không hợp lệ", "Invalid Matroska structure").to_string();
    // EBML header
    let (id, _) = read_vint(f, true).ok_or_else(bad)?;
    if id != 0x1A45DFA3 {
        return Err(bad());
    }
    let (sz, _) = read_vint(f, false).ok_or_else(bad)?;
    f.seek(SeekFrom::Current(sz as i64)).map_err(|_| bad())?;
    let (id, _) = read_vint(f, true).ok_or_else(bad)?;
    if id != 0x18538067 {
        return Err(bad());
    }
    let (seg_size, _) = read_vint(f, false).ok_or_else(bad)?;
    let seg_start = f.stream_position().map_err(|_| bad())?;
    let seg_end = if seg_size == u64::MAX { len } else { (seg_start + seg_size).min(len) };
    let src = "Matroska";
    let mut scale = 1_000_000u64;
    let mut got_info = false;
    let mut got_tracks = false;
    while f.stream_position().map_err(|_| bad())? < seg_end && !(got_info && got_tracks) {
        let Some((id, _)) = read_vint(f, true) else { break };
        let Some((size, _)) = read_vint(f, false) else { break };
        match id {
            0x1549A966 => {
                let body = read_body(f, size).ok_or_else(bad)?;
                let mut dur = None;
                for (eid, b) in elems(&body) {
                    match eid {
                        0x2AD7B1 => scale = uint(b).max(1),
                        0x4489 => dur = float(b),
                        0x4461 if b.len() == 8 => {
                            let ns = i64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
                            let unix = 978_307_200 + ns / 1_000_000_000;
                            if let Some(dt) = chrono::DateTime::from_timestamp(unix, 0) {
                                s.push("Video.Created", "DateUTC", src, MetaValue::DateTime { dt: dt.naive_utc(), offset_min: Some(0) });
                            }
                        }
                        _ => {}
                    }
                }
                if let Some(d) = dur {
                    s.push("Video.Duration", "Duration", src, MetaValue::Duration(d * scale as f64 / 1e9));
                }
                got_info = true;
            }
            0x1654AE6B => {
                let body = read_body(f, size).ok_or_else(bad)?;
                for (eid, te) in elems(&body) {
                    if eid != 0xAE {
                        continue;
                    }
                    let kids = elems(te);
                    let is_video = kids.iter().any(|(k, b)| *k == 0x83 && uint(b) == 1);
                    if !is_video {
                        continue;
                    }
                    if let Some((_, v)) = kids.iter().find(|(k, _)| *k == 0xE0) {
                        for (k, b) in elems(v) {
                            match k {
                                0xB0 => s.push("Video.Width", "PixelWidth", src, MetaValue::Int(uint(b) as i64)),
                                0xBA => s.push("Video.Height", "PixelHeight", src, MetaValue::Int(uint(b) as i64)),
                                _ => {}
                            }
                        }
                    }
                    if let Some((_, b)) = kids.iter().find(|(k, _)| *k == 0x23E383) {
                        let ns = uint(b);
                        if ns > 0 {
                            s.push("Video.Fps", "DefaultDuration", src, MetaValue::Float((1e9 / ns as f64 * 100.0).round() / 100.0));
                        }
                    }
                    break;
                }
                got_tracks = true;
            }
            0x1F43B675 => break, // clusters: media data, stop
            _ => {
                if size == u64::MAX {
                    break;
                }
                f.seek(SeekFrom::Current(size as i64)).map_err(|_| bad())?;
            }
        }
    }
    if !got_info && !got_tracks {
        return Err(bad());
    }
    Ok(())
}

// ---------------------------------------------------------------- AVI

fn avi(f: &mut File, s: &mut Sink) -> Result<(), String> {
    let mut buf = vec![0u8; 64 * 1024];
    let n = f.read(&mut buf).map_err(|e| e.to_string())?;
    buf.truncate(n);
    let pos = buf.windows(4).position(|w| w == b"avih").ok_or(tr("Không thấy khối avih", "No avih block"))?;
    let p = &buf[pos + 8..];
    let le = |o: usize| p.get(o..o + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]));
    let (Some(us), Some(frames), Some(w), Some(h)) = (le(0), le(16), le(32), le(36)) else {
        return Err(tr("Khối avih bị cắt cụt", "The avih block is cut short").into());
    };
    let src = "AVI";
    if w > 0 && h > 0 {
        s.push("Video.Width", "avih.dwWidth", src, MetaValue::Int(w as i64));
        s.push("Video.Height", "avih.dwHeight", src, MetaValue::Int(h as i64));
    }
    if us > 0 {
        s.push("Video.Fps", "avih.dwMicroSecPerFrame", src, MetaValue::Float((1e6 / us as f64 * 100.0).round() / 100.0));
        if frames > 0 {
            s.push("Video.Duration", "avih.dwTotalFrames", src, MetaValue::Duration(frames as f64 * us as f64 / 1e6));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metadata::Sink;

    fn bx(t: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut v = ((body.len() + 8) as u32).to_be_bytes().to_vec();
        v.extend_from_slice(t);
        v.extend_from_slice(body);
        v
    }

    #[test]
    fn minimal_mp4() {
        // mvhd v0: ver/flags, created, modified, timescale=1000, duration=65000
        let mut mvhd = vec![0u8; 4];
        mvhd.extend((3_786_000_000u32).to_be_bytes());
        mvhd.extend(0u32.to_be_bytes());
        mvhd.extend(1000u32.to_be_bytes());
        mvhd.extend(65_000u32.to_be_bytes());
        mvhd.extend(vec![0u8; 80]);
        let mut tkhd = vec![0u8; 76];
        tkhd.extend((1920u32 << 16).to_be_bytes());
        tkhd.extend((1080u32 << 16).to_be_bytes());
        let mut hdlr = vec![0u8; 8];
        hdlr.extend(b"vide");
        hdlr.extend(vec![0u8; 13]);
        let mut mdhd = vec![0u8; 12];
        mdhd.extend(30000u32.to_be_bytes());
        mdhd.extend(30030u32.to_be_bytes()); // 1.001 s
        mdhd.extend(vec![0u8; 4]);
        let mut stts = vec![0u8; 4];
        stts.extend(1u32.to_be_bytes());
        stts.extend(30u32.to_be_bytes());
        stts.extend(1001u32.to_be_bytes());
        let stbl = bx(b"stbl", &bx(b"stts", &stts));
        let minf = bx(b"minf", &stbl);
        let mut mdia_body = bx(b"mdhd", &mdhd);
        mdia_body.extend(bx(b"hdlr", &hdlr));
        mdia_body.extend(minf);
        let mut trak_body = bx(b"tkhd", &tkhd);
        trak_body.extend(bx(b"mdia", &mdia_body));
        let mut moov_body = bx(b"mvhd", &mvhd);
        moov_body.extend(bx(b"trak", &trak_body));
        let mut file = bx(b"ftyp", b"isom\0\0\0\0isom");
        file.extend(bx(b"mdat", &[0u8; 32]));
        file.extend(bx(b"moov", &moov_body));
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("t.mp4");
        std::fs::write(&p, file).unwrap();
        let mut s = Sink { fields: vec![] };
        read(&p, &mut s).unwrap();
        let get = |k: &str| s.fields.iter().find(|f| f.key == k).map(|f| f.value.clone());
        assert_eq!(get("Video.Width"), Some(MetaValue::Int(1920)));
        assert_eq!(get("Video.Height"), Some(MetaValue::Int(1080)));
        assert_eq!(get("Video.Duration"), Some(MetaValue::Duration(65.0)));
        assert_eq!(get("Video.Fps"), Some(MetaValue::Float(29.97)));
        assert!(matches!(get("Video.Created"), Some(MetaValue::DateTime { offset_min: Some(0), .. })));
    }

    #[test]
    fn minimal_avi() {
        let mut v = b"RIFF\0\0\0\0AVI LIST\0\0\0\0hdrlavih\x38\0\0\0".to_vec();
        let mut avih = vec![0u8; 56];
        avih[0..4].copy_from_slice(&40_000u32.to_le_bytes()); // 25 fps
        avih[16..20].copy_from_slice(&250u32.to_le_bytes());
        avih[32..36].copy_from_slice(&640u32.to_le_bytes());
        avih[36..40].copy_from_slice(&480u32.to_le_bytes());
        v.extend(avih);
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("t.avi");
        std::fs::write(&p, v).unwrap();
        let mut s = Sink { fields: vec![] };
        read(&p, &mut s).unwrap();
        assert!(s.fields.iter().any(|f| f.key == "Video.Duration" && f.value == MetaValue::Duration(10.0)));
        assert!(s.fields.iter().any(|f| f.key == "Video.Fps" && f.value == MetaValue::Float(25.0)));
    }

    #[test]
    fn minimal_mkv() {
        fn el(id: &[u8], body: &[u8]) -> Vec<u8> {
            let mut v = id.to_vec();
            v.push(0x80 | body.len() as u8);
            v.extend_from_slice(body);
            v
        }
        let mut info = el(&[0x2A, 0xD7, 0xB1], &[0x0F, 0x42, 0x40]);
        info.extend(el(&[0x44, 0x89], &12_000.0f64.to_be_bytes()));
        let mut video = el(&[0xB0], &[0x05, 0x00]);
        video.extend(el(&[0xBA], &[0x02, 0xD0]));
        let mut te = el(&[0x83], &[1]);
        te.extend(el(&[0xE0], &video));
        let tracks = el(&[0xAE], &te);
        let mut seg = el(&[0x15, 0x49, 0xA9, 0x66], &info);
        seg.extend(el(&[0x16, 0x54, 0xAE, 0x6B], &tracks));
        let mut file = el(&[0x1A, 0x45, 0xDF, 0xA3], &[0x42, 0x82, 0x84, b'w', b'e', b'b', b'm']);
        file.extend(el(&[0x18, 0x53, 0x80, 0x67], &seg));
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("t.mkv");
        std::fs::write(&p, file).unwrap();
        let mut s = Sink { fields: vec![] };
        read(&p, &mut s).unwrap();
        assert!(s.fields.iter().any(|f| f.key == "Video.Width" && f.value == MetaValue::Int(1280)));
        assert!(s.fields.iter().any(|f| f.key == "Video.Height" && f.value == MetaValue::Int(720)));
        assert!(s.fields.iter().any(|f| f.key == "Video.Duration" && f.value == MetaValue::Duration(12.0)));
    }
}
