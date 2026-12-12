use crate::domain::DriveRow;
use serde::de::{MapAccess, Visitor, value::MapAccessDeserializer};
use serde::{Deserialize, Deserializer};
use std::{fmt, marker::PhantomData};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Snapshot {
    pub schema_version: u8,
    pub observed_at: String,
    pub drives: Vec<Object<Row>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Row {
    label: String,
    state: String,
    reason: String,
}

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
        match (state.as_str(), reason.as_str()) {
            ("healthy", "passed")
            | ("warning", "ata_prefail_now" | "nvme_advisory")
            | ("failed", "overall_failed" | "nvme_critical")
            | (
                "unknown",
                "missing" | "identity_mismatch" | "access_denied" | "sleeping" | "unsupported"
                | "timeout" | "invalid_response" | "probe_error",
            ) => Ok(Self {
                label,
                state,
                reason,
            }),
            _ => Err("snapshot contains an invalid state/reason pair"),
        }
    }
}

// Derived structs also accept positional arrays. The v1 wire format requires objects.
pub(super) struct Object<T>(pub T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ObjectVisitor<T>(PhantomData<T>);

        impl<'de, T: Deserialize<'de>> Visitor<'de> for ObjectVisitor<T> {
            type Value = Object<T>;

            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a JSON object")
            }

            fn visit_map<M: MapAccess<'de>>(self, map: M) -> Result<Self::Value, M::Error> {
                T::deserialize(MapAccessDeserializer::new(map)).map(Object)
            }
        }

        deserializer.deserialize_map(ObjectVisitor(PhantomData))
    }
}
