//! Audio tags via lofty (ID3v1/v2, Vorbis comments, MP4 ilst, APE, RIFF INFO…).

use crate::lang::{tr, trs};
use super::{MetaValue, Sink};
use lofty::prelude::*;
use std::path::Path;

pub(super) fn read(path: &Path, s: &mut Sink) -> Result<(), String> {
    let tagged = lofty::read_from_path(path).map_err(|e| trs(format!("Không đọc được tag âm thanh: {e}"), format!("Cannot read the audio tags: {e}")))?;
    let props = tagged.properties();
    let dur = props.duration().as_secs_f64();
    if dur > 0.0 {
        s.push("Audio.Duration", "Duration", tr("Thuộc tính luồng", "Stream properties"), MetaValue::Duration(dur));
    }
    if let Some(b) = props.audio_bitrate() {
        s.push("Audio.Bitrate", "AudioBitrate", tr("Thuộc tính luồng", "Stream properties"), MetaValue::Int(b as i64));
    }
    if let Some(r) = props.sample_rate() {
        s.push("Audio.SampleRate", "SampleRate", tr("Thuộc tính luồng", "Stream properties"), MetaValue::Int(r as i64));
    }
    let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) else {
        return Ok(());
    };
    let src = format!("{:?}", tag.tag_type());
    if let Some(v) = tag.artist() {
        s.push("Audio.Artist", "Artist", &src, MetaValue::Text(v.into_owned()));
    }
    if let Some(v) = tag.get_string(&ItemKey::AlbumArtist) {
        s.push("Audio.AlbumArtist", "AlbumArtist", &src, MetaValue::Text(v.to_string()));
    }
    if let Some(v) = tag.album() {
        s.push("Audio.Album", "Album", &src, MetaValue::Text(v.into_owned()));
    }
    if let Some(v) = tag.title() {
        s.push("Audio.Title", "Title", &src, MetaValue::Text(v.into_owned()));
    }
    if let Some(v) = tag.track() {
        s.push("Audio.Track", "TrackNumber", &src, MetaValue::Int(v as i64));
    }
    if let Some(v) = tag.disk() {
        s.push("Audio.Disc", "DiscNumber", &src, MetaValue::Int(v as i64));
    }
    if let Some(v) = tag.year() {
        s.push("Audio.Year", "Year", &src, MetaValue::Int(v as i64));
    }
    if let Some(v) = tag.genre() {
        s.push("Audio.Genre", "Genre", &src, MetaValue::Text(v.into_owned()));
    }
    Ok(())
}
