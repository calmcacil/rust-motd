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
            fields.push((key, value));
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
    fn mismatch(&self, path: &str, expected: &str) -> String {
        let kind = match self {
            Self::Object(_) => "object",
            Self::Array(_) => "array",
            Self::Text(_) => "string",
            Self::Bool(_) => "bool",
            Self::Number => "number",
            Self::Null => "null",
        };
        // Preserve the reference checker's public diagnostics, including type names.
        let target = match path {
            "" => "Go value".into(),
            _ if expected == "config.ServiceConfig" => format!(".{path}"),
            _ => format!("Go struct field .{path}"),
        };
        format!("json: cannot unmarshal {kind} into {target} of type {expected}")
    }

    fn fields(self, key: &str, expected: &str) -> Result<Vec<(String, Self)>, String> {
        match self {
            Self::Object(fields) => Ok(fields),
            Self::Null => Ok(vec![]),
            _ => Err(self.mismatch(key, expected)),
        }
    }

    fn string(self, key: &str, target: &mut String) -> Result<(), String> {
        match self {
            Self::Text(value) => *target = value,
            Self::Null => (),
            _ => return Err(self.mismatch(key, "string")),
        }
        Ok(())
    }

    fn boolean(self, key: &str, target: &mut bool) -> Result<(), String> {
        match self {
            Self::Bool(value) => *target = value,
            Self::Null => (),
            _ => return Err(self.mismatch(key, "bool")),
        }
        Ok(())
    }
}

fn unknown(key: &str) -> String {
    format!("json: unknown field {:?}", clean(key))
}

fn folded(key: &str) -> String {
    key.to_lowercase().replace('\u{017f}', "s")
}

fn syntax(data: &[u8], error: serde_json::Error) -> String {
    if error.is_eof() {
        return if data.trim_ascii().is_empty() {
            "EOF"
        } else {
            "unexpected EOF"
        }
        .into();
    }
    let message = error.to_string();
    let context = if message.starts_with("expected value") {
        "looking for beginning of value"
    } else if message.starts_with("key must be a string") {
        "looking for beginning of object key string"
    } else {
        return message;
    };
    let byte = data
        .split(|b| *b == b'\n')
        .nth(error.line().saturating_sub(1))
        .and_then(|line| line.get(error.column().saturating_sub(1)));
    match byte {
        Some(&b) if b.is_ascii_graphic() => {
            format!("invalid character {:?} {context}", char::from(b))
        }
        _ => message,
    }
}

pub(super) fn decode(data: &[u8]) -> Result<Settings, String> {
    let mut decoder = serde_json::Deserializer::from_slice(data);
    let fields = match Value::deserialize(&mut decoder).map_err(|e| syntax(data, e))? {
        Value::Object(fields) => fields,
        Value::Null => return Err("config file must contain a JSON object".into()),
        other => return Err(other.mismatch("", "config.Config")),
    };
    decoder
        .end()
        .map_err(|_| "config file must contain a single JSON object")?;
    for (key, value) in &fields {
        if folded(key) == "system"
            && let Value::Object(system) = value
            && system.iter().any(|(k, _)| folded(k) == "compose_dir")
        {
            return Err("system.compose_dir was removed; configure system.container_status.socket_path for motd-status-agent".into());
        }
    }

    let mut settings = Settings::default();
    for (key, value) in fields {
        match folded(&key).as_str() {
            "header" if matches!(value, Value::Null) => settings.header = None,
            "header" => {
                let header = settings.header.get_or_insert_default();
                for (field, value) in value.fields("header", "object")? {
                    match folded(&field).as_str() {
                        "style" => header.style = header_choice(value, "style")?,
                        "font" => header.font = header_choice(value, "font")?,
                        "rainbow" => match value {
                            Value::Bool(enabled) => header.rainbow = enabled,
                            _ => return Err("header.rainbow must be a boolean".into()),
                        },
                        _ => return Err(unknown(&field)),
                    }
                }
            }
            "system" => system(&mut settings.system, value)?,
            "services" => {
                for (family, items) in value.fields("services", "object")? {
                    let kind = ServiceKind::ALL
                        .into_iter()
                        .find(|kind| kind.name().eq_ignore_ascii_case(&folded(&family)))
                        .ok_or_else(|| unknown(&family))?;
                    let path = format!("services.{}", kind.name().to_ascii_lowercase());
                    let entries = match items {
                        Value::Null => None,
                        Value::Array(items) => Some(
                            items
                                .into_iter()
                                .enumerate()
                                .map(|(index, item)| service(item, &format!("{path}.{index}")))
                                .collect::<Result<_, _>>()?,
                        ),
                        _ => return Err(items.mismatch(&path, "[]config.ServiceConfig")),
                    };
                    settings.services.insert(kind, entries);
                }
            }
            _ => return Err(unknown(&key)),
        }
    }
    Ok(settings)
}

fn header_choice<T: serde::de::DeserializeOwned>(value: Value, key: &str) -> Result<T, String> {
    let Value::Text(text) = value else {
        return Err(format!("header.{key} must be a string"));
    };
    serde_json::from_value(serde_json::Value::String(text))
        .map_err(|e| format!("header.{key}: {}", clean(&e.to_string())))
}

fn system(system: &mut SystemSettings, input: Value) -> Result<(), String> {
    for (key, value) in input.fields("system", "config.SystemConfig")? {
        match folded(&key).as_str() {
            "tank_mount" => value.string("system.tank_mount", &mut system.tank_mount)?,
            "drive_health" => value.boolean("system.drive_health", &mut system.drive_health)?,
            "network" => {
                for (field, value) in value.fields("system.network", "config.NetworkConfig")? {
                    if folded(&field) != "interface" {
                        return Err(unknown(&field));
                    }
                    value.string("system.network.interface", &mut system.network.interface)?;
                }
            }
            "container_status" if matches!(value, Value::Null) => system.container_status = None,
            "container_status" => {
                let status = system.container_status.get_or_insert_default();
                for (field, value) in
                    value.fields("system.container_status", "config.ContainerStatusConfig")?
                {
                    match folded(&field).as_str() {
                        "socket_path" => value.string(
                            "system.container_status.socket_path",
                            &mut status.socket_path,
                        )?,
                        "max_age" => {
                            value.string("system.container_status.max_age", &mut status.max_age)?
                        }
                        _ => return Err(unknown(&field)),
                    }
                }
            }
            _ => return Err(unknown(&key)),
        }
    }
    Ok(())
}

fn service(input: Value, path: &str) -> Result<ServiceEntry, String> {
    let mut entry = ServiceEntry::default();
    for (key, value) in input.fields(path, "config.ServiceConfig")? {
        let field = folded(&key);
        let name = format!("{path}.{field}");
        match field.as_str() {
            "name" => value.string(&name, &mut entry.name)?,
            "url" => value.string(&name, &mut entry.url)?,
            "token" => value.string(&name, &mut entry.token)?,
            "api_key" => value.string(&name, &mut entry.api_key)?,
            "enabled" => value.boolean(&name, &mut entry.enabled)?,
            _ => return Err(unknown(&key)),
        }
    }
    Ok(entry)
}
