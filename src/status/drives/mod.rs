mod source;
mod wire;

use crate::domain::{DriveReport, DriveRow};
use chrono::{DateTime, TimeDelta, Utc};
use wire::{Object, Snapshot};

pub fn read_snapshot() -> Result<DriveReport, String> {
    let now = Utc::now();
    let data = source::read()?;
    let Object(snapshot): Object<Snapshot> =
        serde_json::from_str(&data).map_err(|_| "snapshot JSON is malformed or unsupported")?;
    if snapshot.schema_version != 1 || snapshot.drives.is_empty() {
        return Err("snapshot schema is invalid".into());
    }

    let observed = parse_time(&snapshot.observed_at)?;
    if observed > now + TimeDelta::minutes(5) {
        return Err("snapshot timestamp is in the future".into());
    }

    let mut drives = snapshot
        .drives
        .into_iter()
        .map(|Object(row)| DriveRow::try_from(row))
        .collect::<Result<Vec<_>, _>>()?;
    drives.sort_unstable_by(|a, b| a.label.cmp(&b.label));
    if drives.windows(2).any(|pair| pair[0].label == pair[1].label) {
        return Err("snapshot contains duplicate labels".into());
    }

    let time = observed.format("%Y-%m-%dT%H:%M:%S%.9f").to_string();
    let observed_at = format!("{}Z", time.trim_end_matches('0').trim_end_matches('.'));
    if now - observed > TimeDelta::hours(36) {
        Ok(DriveReport::Stale { observed_at })
    } else {
        Ok(DriveReport::Fresh {
            observed_at,
            drives,
        })
    }
}

fn parse_time(value: &str) -> Result<DateTime<Utc>, &'static str> {
    const INVALID: &str = "snapshot timestamp is invalid";
    if value.as_bytes().get(10) != Some(&b'T') || !value.ends_with('Z') {
        return Err(INVALID);
    }
    let time = DateTime::parse_from_rfc3339(value).map_err(|_| INVALID)?;
    // The producer's RFC3339Nano format does not accept leap seconds.
    if time.timestamp_subsec_nanos() >= 1_000_000_000 {
        return Err(INVALID);
    }
    Ok(time.to_utc())
}
