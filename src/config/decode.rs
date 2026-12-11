use crate::domain::*;
use crate::io::clean;
use serde::de::{Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use std::fmt;

// A JSON map would discard repeated keys before we can apply them in source order.
enum Value {
    Object(Vec<(String, Value)>),
    Array(Vec<Value>),
    Text(String),
    Bool(bool),
    Number,
    Null,
}

impl<'de> Deserialize<'de> for Value {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(Ordered)
    }
}

struct Ordered;

impl<'de> Visitor<'de> for Ordered {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a JSON value")
    }
    fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Value, M::Error> {
        let mut fields = Vec::new();
        while let Some((key, value)) = map.next_entry::<String, Value>()? {
            fields.push((key.to_lowercase().replace('\u{017f}', "s"), value));
        }
        Ok(Value::Object(fields))
    }
    fn visit_seq<S: SeqAccess<'de>>(self, mut seq: S) -> Result<Value, S::Error> {
        let mut items = Vec::new();
        while let Some(item) = seq.next_element()? {
            items.push(item);
        }
        Ok(Value::Array(items))
    }
    fn visit_unit<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }
    fn visit_str<E>(self, text: &str) -> Result<Value, E> {
        Ok(Value::Text(text.into()))
    }
    fn visit_bool<E>(self, b: bool) -> Result<Value, E> {
        Ok(Value::Bool(b))
    }
    fn visit_i64<E>(self, _: i64) -> Result<Value, E> {
        Ok(Value::Number)
    }
    fn visit_u64<E>(self, _: u64) -> Result<Value, E> {
        Ok(Value::Number)
    }
    fn visit_f64<E>(self, _: f64) -> Result<Value, E> {
        Ok(Value::Number)
    }
}

impl Value {
    fn fields(self, key: &str) -> Result<Vec<(String, Self)>, String> {
        match self {
            Self::Object(fields) => Ok(fields),
            Self::Null => Ok(vec![]),
            _ => Err(format!("{key} must be a JSON object")),
        }
    }

    fn string(self, key: &str, target: &mut String) -> Result<(), String> {
        match self {
            Self::Text(value) => *target = value,
            Self::Null => (),
            _ => return Err(format!("{key} must be a string")),
        }
        Ok(())
    }

    fn boolean(self, key: &str, target: &mut bool) -> Result<(), String> {
        match self {
            Self::Bool(value) => *target = value,
            Self::Null => (),
            _ => return Err(format!("{key} must be a boolean")),
        }
        Ok(())
    }
}

fn unknown(key: &str) -> String {
    format!("json: unknown field {:?}", clean(key))
}

pub(super) fn decode(data: &[u8]) -> Result<Settings, String> {
    let mut decoder = serde_json::Deserializer::from_slice(data);
    let Value::Object(fields) = Value::deserialize(&mut decoder).map_err(|e| e.to_string())? else {
        return Err("config file must contain a JSON object".into());
    };
    decoder
        .end()
        .map_err(|_| "config file must contain a single JSON object")?;
    for (key, value) in &fields {
        if key == "system"
            && let Value::Object(system) = value
            && system.iter().any(|(k, _)| k == "compose_dir")
        {
            return Err("system.compose_dir was removed; configure system.container_status.socket_path for motd-status-agent".into());
        }
    }

    let mut settings = Settings::default();
    for (key, value) in fields {
        match key.as_str() {
            "system" => system(&mut settings.system, value)?,
            "services" => {
                for (family, items) in value.fields(&key)? {
                    let kind = ServiceKind::ALL
                        .into_iter()
                        .find(|kind| kind.name().eq_ignore_ascii_case(&family))
                        .ok_or_else(|| unknown(&family))?;
                    let entries = match items {
                        Value::Null => None,
                        Value::Array(items) => {
                            Some(items.into_iter().map(service).collect::<Result<_, _>>()?)
                        }
                        _ => return Err(format!("services.{family} must be an array or null")),
                    };
                    settings.services.insert(kind, entries);
                }
            }
            _ => return Err(unknown(&key)),
        }
    }
    Ok(settings)
}

fn system(system: &mut SystemSettings, input: Value) -> Result<(), String> {
    for (key, value) in input.fields("system")? {
        match key.as_str() {
            "tank_mount" => value.string(&key, &mut system.tank_mount)?,
            "drive_health" => value.boolean(&key, &mut system.drive_health)?,
            "network" => {
                for (field, value) in value.fields(&key)? {
                    if field != "interface" {
                        return Err(unknown(&field));
                    }
                    value.string(&field, &mut system.network.interface)?;
                }
            }
            "container_status" if matches!(value, Value::Null) => system.container_status = None,
            "container_status" => {
                let status = system.container_status.get_or_insert_default();
                for (field, value) in value.fields(&key)? {
                    match field.as_str() {
                        "socket_path" => value.string(&field, &mut status.socket_path)?,
                        "max_age" => value.string(&field, &mut status.max_age)?,
                        _ => return Err(unknown(&field)),
                    }
                }
            }
            _ => return Err(unknown(&key)),
        }
    }
    Ok(())
}

fn service(input: Value) -> Result<ServiceEntry, String> {
    let mut entry = ServiceEntry::default();
    for (key, value) in input.fields("service entry")? {
        match key.as_str() {
            "name" => value.string(&key, &mut entry.name)?,
            "url" => value.string(&key, &mut entry.url)?,
            "token" => value.string(&key, &mut entry.token)?,
            "api_key" => value.string(&key, &mut entry.api_key)?,
            "enabled" => value.boolean(&key, &mut entry.enabled)?,
            _ => return Err(unknown(&key)),
        }
    }
    Ok(entry)
}
