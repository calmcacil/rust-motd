use serde::de::{MapAccess, Visitor, value::MapAccessDeserializer};
use serde::{Deserialize, Deserializer, Serialize};
use std::{fmt, marker::PhantomData};

pub const VERSION: u8 = 1;
pub const MAX_BYTES: u64 = 65536;
use Verdict::*;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub schema_version: u8,
    pub observed_at: String,
    pub drives: Vec<Object<Row>>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    pub label: String,
    pub state: String,
    #[serde(deserialize_with = "reason")]
    pub reason: Verdict,
}

// JSON unit variants also accept {"passed":null}; v1 requires a string.
fn reason<'de, D: Deserializer<'de>>(input: D) -> Result<Verdict, D::Error> {
    use serde::de::IntoDeserializer;
    Verdict::deserialize(String::deserialize(input)?.into_deserializer())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Passed,
    OverallFailed,
    NvmeCritical,
    AtaPrefailNow,
    NvmeAdvisory,
    Missing,
    IdentityMismatch,
    AccessDenied,
    Sleeping,
    Unsupported,
    Timeout,
    InvalidResponse,
    ProbeError,
}

impl Verdict {
    pub fn state(&self) -> &'static str {
        match self {
            Passed => "healthy",
            OverallFailed | NvmeCritical => "failed",
            AtaPrefailNow | NvmeAdvisory => "warning",
            Missing | IdentityMismatch | AccessDenied | Sleeping | Unsupported | Timeout
            | InvalidResponse | ProbeError => "unknown",
        }
    }

    pub fn reason(&self) -> &'static str {
        match self {
            Passed => "passed",
            OverallFailed => "overall_failed",
            NvmeCritical => "nvme_critical",
            AtaPrefailNow => "ata_prefail_now",
            NvmeAdvisory => "nvme_advisory",
            Missing => "missing",
            IdentityMismatch => "identity_mismatch",
            AccessDenied => "access_denied",
            Sleeping => "sleeping",
            Unsupported => "unsupported",
            Timeout => "timeout",
            InvalidResponse => "invalid_response",
            ProbeError => "probe_error",
        }
    }
}

// Derived structs also accept positional arrays. The v1 wire format requires objects.
#[derive(Serialize)]
#[serde(transparent)]
pub struct Object<T>(pub T);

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
