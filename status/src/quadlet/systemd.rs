use std::collections::HashMap;
use tokio::task::JoinSet;
use zbus::{Connection, OwnedObjectPath, OwnedVariant};

use super::Definition;
use crate::protocol::{CollectError, State};

const SYSTEMD: &str = "org.freedesktop.systemd1";

async fn property(
    bus: &Connection,
    path: &str,
    interface: &str,
    name: &str,
) -> zbus::Result<String> {
    let reply = bus
        .call_method(
            Some(SYSTEMD),
            path,
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &(interface, name),
        )
        .await?;
    String::try_from(reply.body().deserialize::<OwnedVariant>()?)
}

async fn unit(bus: &Connection, name: &str) -> zbus::Result<(State, bool)> {
    // GetUnit alone misses unloaded, inactive definitions. LoadUnit never starts them.
    let reply = bus
        .call_method(
            Some(SYSTEMD),
            "/org/freedesktop/systemd1",
            Some("org.freedesktop.systemd1.Manager"),
            "LoadUnit",
            &(name,),
        )
        .await?;
    let path: OwnedObjectPath = reply.body().deserialize()?;
    let (active, result) = tokio::try_join!(
        property(
            bus,
            path.as_str(),
            "org.freedesktop.systemd1.Unit",
            "ActiveState"
        ),
        property(
            bus,
            path.as_str(),
            "org.freedesktop.systemd1.Service",
            "Result"
        ),
    )?;
    let state = match (active.as_str(), result.as_str()) {
        (_, "failed") => State::Failed,
        ("inactive", "" | "success") => State::Stopped,
        ("active", _) => State::Running,
        _ => State::Unknown,
    };
    Ok((state, state == State::Stopped && result == "success"))
}

pub(super) async fn lookup(
    bus: &Connection,
    group: &[Definition],
) -> Result<HashMap<String, (State, bool)>, CollectError> {
    let mut jobs = JoinSet::new();
    for def in group {
        let bus = bus.clone();
        let name = def.unit.clone();
        jobs.spawn(async move { unit(&bus, &name).await.map(|state| (name, state)) });
    }
    let mut units = HashMap::new();
    while let Some(result) = jobs.join_next().await {
        if let Ok((name, state)) = result.map_err(|_| CollectError::Internal)? {
            units.insert(name, state);
        }
    }
    Ok(units)
}
