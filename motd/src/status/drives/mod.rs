mod source;
mod wire;

use crate::domain::{DriveReport, DriveRow};
use jiff::{SignedDuration, Timestamp};
use motd_protocol::drives::{Object, Snapshot, VERSION};

pub fn read_snapshot() -> Result<DriveReport, String> {
    let now = Timestamp::now();
    let data = source::read()?;
    let Object(snapshot): Object<Snapshot> =
        serde_json::from_str(&data).map_err(|_| "snapshot JSON is malformed or unsupported")?;
    if snapshot.schema_version != VERSION || snapshot.drives.is_empty() {
        return Err("snapshot schema is invalid".into());
    }

    let observed = super::observation(&snapshot.observed_at)
        .filter(|_| snapshot.observed_at.ends_with('Z'))
        .ok_or("snapshot timestamp is invalid")?;
    let age = now.duration_since(observed);
    if age < SignedDuration::from_secs(-300) {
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

    let observed_at = observed.to_string();
    if age > SignedDuration::from_secs(36 * 3600) {
        Ok(DriveReport::Stale { observed_at })
    } else {
        Ok(DriveReport::Fresh {
            observed_at,
            drives,
        })
    }
}
