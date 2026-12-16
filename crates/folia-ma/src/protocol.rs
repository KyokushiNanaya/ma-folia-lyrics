// Music Assistant wire decoding. Unknown fields are ignored and missing optional values fall back safely.

use serde_json::Value;

use crate::types::{ARTWORK_EDGE, Lyrics, PlaybackState, QueueItem, QueueSnapshot, TrackMetadata};

pub(crate) fn text(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::trim).filter(|text| !text.is_empty()).map(str::to_owned)
}

fn number(value: &Value, key: &str) -> Option<f64> {
    value.get(key).and_then(Value::as_f64).filter(|number| number.is_finite())
}

fn flag(value: &Value, key: &str) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn lyrics(metadata: &Value) -> Lyrics {
    let nonempty = |key: &str| text(metadata, key);
    Lyrics { lrc: nonempty("lrc_lyrics"), plain: nonempty("lyrics") }
}

fn image_url(value: &Value, api_base: &str) -> Option<String> {
    let image = value.get("image").filter(|image| image.is_object())?;
    if let Some(proxy_id) = text(image, "proxy_id") {
        return Some(format!("{api_base}/imageproxy/{proxy_id}?size={ARTWORK_EDGE}&fmt=jpg"));
    }
    let path = text(image, "path")?;
    (path.starts_with("https://") || path.starts_with("http://")).then_some(path)
}

fn artists(media: &Value) -> Option<String> {
    let names: Vec<&str> = media
        .get("artists")?
        .as_array()?
        .iter()
        .filter_map(|artist| artist.get("name").and_then(Value::as_str).map(str::trim))
        .filter(|name| !name.is_empty())
        .collect();
    (!names.is_empty()).then(|| names.join(" / "))
}

fn album(media: &Value) -> Option<String> {
    let album = media.get("album")?;
    album.get("name").and_then(Value::as_str).map(str::to_owned).or_else(|| album.as_str().map(str::to_owned))
}

fn duration(item: &Value, media: Option<&Value>) -> Option<f64> {
    number(item, "duration")
        .or_else(|| media.and_then(|media| number(media, "duration")))
        .filter(|duration| *duration >= 0.0)
}

/// A queue item can be a complete track or only a mapping until its metadata is resolved.
fn queue_item(item: &Value, api_base: &str) -> QueueItem {
    let media = item.get("media_item").filter(|media| media.is_object());
    let metadata = media.and_then(|media| media.get("metadata")).filter(|metadata| metadata.is_object());
    let lyrics = metadata.map(lyrics).unwrap_or_else(Lyrics::empty);
    let image_url = image_url(item, api_base).or_else(|| media.and_then(|media| image_url(media, api_base)));
    let title = media.and_then(|media| text(media, "name")).or_else(|| text(item, "name")).unwrap_or_default();
    QueueItem {
        queue_item_id: text(item, "queue_item_id").unwrap_or_default(),
        uri: media.and_then(|media| text(media, "uri")),
        title,
        artist: media.and_then(artists).unwrap_or_default(),
        album: media.and_then(album).unwrap_or_default(),
        duration: duration(item, media),
        image_url,
        lyrics,
        metadata_loaded: metadata.is_some(),
    }
}

pub(crate) fn parse_queue(value: &Value, api_base: &str) -> Option<QueueSnapshot> {
    if !value.is_object() {
        return None;
    }
    let queue_id = text(value, "queue_id")?;
    let state = PlaybackState::parse(
        value.get("state").and_then(Value::as_str).or_else(|| value.get("playback_state").and_then(Value::as_str)),
    );
    let elapsed_time = number(value, "elapsed_time").unwrap_or(0.0).max(0.0);
    let elapsed_time_last_updated = number(value, "elapsed_time_last_updated").filter(|time| *time > 0.0);
    let playback_speed = number(value, "playback_speed").filter(|speed| *speed > 0.0).unwrap_or(1.0);
    let announcement = value
        .get("extra_attributes")
        .and_then(|attributes| attributes.get("announcement_in_progress"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    Some(QueueSnapshot {
        queue_id,
        active: flag(value, "active"),
        state,
        elapsed_time,
        elapsed_time_last_updated,
        playback_speed,
        ended: flag(value, "ended"),
        announcement,
        current_item: value.get("current_item").filter(|item| item.is_object()).map(|item| queue_item(item, api_base)),
    })
}

pub(crate) fn parse_metadata(value: &Value, api_base: &str) -> Option<TrackMetadata> {
    if !value.is_object() {
        return None;
    }
    let uri = text(value, "uri")?;
    let metadata = value.get("metadata").filter(|metadata| metadata.is_object());
    Some(TrackMetadata {
        uri,
        title: text(value, "name"),
        artist: artists(value),
        album: album(value),
        image_url: image_url(value, api_base),
        lyrics: metadata.map(lyrics).unwrap_or_else(Lyrics::empty),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn reads_complete_track_and_synced_lyrics() {
        let value = json!({
            "queue_id": "living-room",
            "active": true,
            "state": "playing",
            "elapsed_time": 12.5,
            "elapsed_time_last_updated": 1_800_000_000.25,
            "playback_speed": 1.0,
            "items": 3,
            "future_field": {"ignored": true},
            "current_item": {
                "queue_item_id": "item-1",
                "name": "Not the preferred title",
                "duration": 210,
                "image": {"proxy_id": "art-1", "type": "thumb"},
                "media_item": {
                    "uri": "library://track/1",
                    "name": "A Song",
                    "duration": 211.0,
                    "artists": [{"name": "Singer"}],
                    "album": {"name": "Record"},
                    "metadata": {"lrc_lyrics": "[00:01.00]Hello", "lyrics": "Hello"}
                }
            }
        });
        let parsed = parse_queue(&value, "http://ma:8095");
        assert!(parsed.is_some());
        if let Some(queue) = parsed {
            assert_eq!(queue.state, PlaybackState::Playing);
            assert_eq!(queue.elapsed_time, 12.5);
            assert!(queue.current_item.is_some());
            if let Some(item) = queue.current_item {
                assert_eq!(item.title, "A Song");
                assert_eq!(item.artist, "Singer");
                assert_eq!(item.album, "Record");
                assert_eq!(item.queue_item_id, "item-1");
                assert_eq!(item.image_url.as_deref(), Some("http://ma:8095/imageproxy/art-1?size=512&fmt=jpg"));
                assert_eq!(item.lyrics.lrc.as_deref(), Some("[00:01.00]Hello"));
                assert!(item.metadata_loaded);
            }
        }
    }

    #[test]
    fn tolerates_mappings_unknown_states_and_null_items() {
        let value = json!({
            "queue_id": "q",
            "active": false,
            "state": "buffering-in-the-future",
            "current_item": {"queue_item_id": "i", "name": "Artist - Title", "media_item": {"uri": "radio://x"}}
        });
        let parsed = parse_queue(&value, "http://ma");
        assert!(parsed.is_some());
        if let Some(queue) = parsed {
            assert_eq!(queue.state, PlaybackState::Unknown);
            assert!(!queue.active);
            assert_eq!(queue.playback_speed, 1.0);
            assert!(queue.current_item.is_some());
            if let Some(item) = queue.current_item {
                assert_eq!(item.title, "Artist - Title");
                assert!(!item.metadata_loaded);
            }
        }
        let ended = parse_queue(&json!({"queue_id": "q", "current_item": null}), "http://ma");
        assert!(ended.is_some());
        if let Some(queue) = ended {
            assert!(queue.current_item.is_none());
        }
        assert!(parse_queue(&json!([]), "http://ma").is_none());
    }

    #[test]
    fn reads_standalone_metadata_and_marks_plain_only() {
        let value = json!({
            "uri": "library://track/2",
            "name": "Plain",
            "metadata": {"lyrics": "Only unsynchronized words", "lrc_lyrics": null}
        });
        let parsed = parse_metadata(&value, "https://ma.example");
        assert!(parsed.is_some());
        if let Some(track) = parsed {
            assert_eq!(track.lyrics.lrc, None);
            assert_eq!(track.lyrics.plain.as_deref(), Some("Only unsynchronized words"));
        }
        assert!(parse_metadata(&json!({"name": "missing uri"}), "https://ma.example").is_none());
    }
}
