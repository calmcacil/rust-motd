use crate::domain::DriveRow;
use motd_protocol::drives::Row;
impl TryFrom<Row> for DriveRow {
    type Error = &'static str;

    fn try_from(
        Row {
            label,
            state,
            reason,
        }: Row,
    ) -> Result<Self, Self::Error> {
        if !(1..=32).contains(&label.len())
            || label.starts_with(' ')
            || label.ends_with(' ')
            || !label.bytes().all(|b| (b' '..=b'~').contains(&b))
        {
            return Err("snapshot contains an invalid label");
        }
        if state != reason.state() {
            return Err("snapshot contains an invalid state/reason pair");
        }
        Ok(Self {
            label,
            state,
            reason: reason.reason().into(),
        })
    }
}
