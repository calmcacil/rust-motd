use crate::domain::{MediaResult, ServiceKind};
use serde::de::{Deserialize, Deserializer, Error, SeqAccess, Visitor};
use serde_json::Value;
use std::fmt;

// Fold the potentially large response arrays as they arrive, retaining only
// the totals and a single record rather than every session or movie.
#[derive(Default)]
struct Records {
    count: i64,
    available: i64,
}

impl<'de> Deserialize<'de> for Records {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_seq(Self::default())
    }
}

impl<'de> Visitor<'de> for Records {
    type Value = Self;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("an array of records")
    }

    fn visit_seq<A: SeqAccess<'de>>(mut self, mut seq: A) -> Result<Self, A::Error> {
        while let Some(record) = seq.next_element::<Value>()? {
            self.count += 1;
            // Radarr counts malformed records, but not null, absent or false.
            if record.is_null() {
                continue;
            }
            if !record.is_object()
                || !matches!(record["isAvailable"], Value::Null | Value::Bool(false))
            {
                self.available += 1;
            }
        }
        Ok(self)
    }
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Missing {
    total_records: Option<i64>,
    records: Option<Records>,
}

#[derive(serde::Deserialize)]
struct Requests {
    pending: Option<i64>,
}

struct Sessions;

fn playback(session: &Value) -> Option<(bool, i64)> {
    let session = session.as_object()?;
    let method = match session.get("PlayState") {
        None | Some(Value::Null) => None,
        Some(state) => state.as_object()?.get("PlayMethod"),
    };
    let transcode = match method {
        None | Some(Value::Null) => false,
        Some(method) => method.as_str()?.eq_ignore_ascii_case("Transcode"),
    };
    let rate = match session.get("TranscodingInfo") {
        None | Some(Value::Null) => None,
        Some(info) => info.as_object()?.get("Bitrate"),
    };
    let bitrate = match rate {
        None | Some(Value::Null) => 0,
        Some(rate) => rate.as_i64()?.max(0),
    };
    Some((transcode, bitrate))
}

impl<'de> Visitor<'de> for Sessions {
    type Value = MediaResult;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("an array of Jellyfin sessions")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<MediaResult, A::Error> {
        let mut active = 0;
        let mut transcodes = 0;
        let mut bitrate = 0i128;
        while let Some(session) = seq.next_element::<Value>()? {
            if session.is_null() {
                continue;
            }
            let (transcode, rate) =
                playback(&session).ok_or_else(|| A::Error::custom("invalid session"))?;
            if !session["NowPlayingItem"].is_null() {
                active += 1;
                transcodes += i64::from(transcode);
                bitrate += i128::from(rate);
            }
        }
        Ok(MediaResult::Streams {
            active,
            transcodes,
            mbps: (bitrate > 0).then_some(bitrate as f64 / 1_000_000.0),
        })
    }
}

pub(super) fn decode(kind: ServiceKind, body: &[u8]) -> Option<MediaResult> {
    if kind == ServiceKind::Jellyfin {
        let mut decoder = serde_json::Deserializer::from_slice(body);
        let sessions = decoder.deserialize_seq(Sessions).ok()?;
        decoder.end().ok()?;
        return Some(sessions);
    }
    // Serde can deserialize positional arrays into structs; these APIs require objects.
    if body.iter().find(|b| !b.is_ascii_whitespace()) != Some(&b'{') {
        return None;
    }
    match kind {
        ServiceKind::Sonarr | ServiceKind::Radarr => {
            let missing: Missing = serde_json::from_slice(body).ok()?;
            let records = missing.records.unwrap_or_default();
            if kind == ServiceKind::Sonarr {
                Some(MediaResult::Episodes(
                    missing
                        .total_records
                        .filter(|&n| n > 0)
                        .unwrap_or(records.count),
                ))
            } else {
                Some(MediaResult::Movies(records.available))
            }
        }
        ServiceKind::Seerr => {
            let requests: Requests = serde_json::from_slice(body).ok()?;
            Some(MediaResult::Requests(requests.pending.unwrap_or_default()))
        }
        _ => None,
    }
}
