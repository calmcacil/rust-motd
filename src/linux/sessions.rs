use super::helpers::{self, Helper};
use crate::io::debug;
use std::{collections::HashSet, io, time::Duration};
use zbus::{ObjectPath, OwnedVariant, connection::Builder};

const LOGIN: &str = "org.freedesktop.login1";

async fn logins() -> zbus::Result<usize> {
    let bus = Builder::address("unix:path=/run/dbus/system_bus_socket")
        .build()
        .await?;
    let reply = bus
        .call_method(
            Some(LOGIN),
            "/org/freedesktop/login1",
            Some("org.freedesktop.login1.Manager"),
            "ListSessions",
            &(),
        )
        .await?;
    type Session<'a> = (&'a str, u32, &'a str, &'a str, ObjectPath<'a>);
    let body = reply.body();
    let sessions: Vec<Session<'_>> = body.deserialize()?;
    let mut users = HashSet::new();
    for (_, uid, _, _, path) in sessions {
        if users.contains(&uid) {
            continue;
        }
        // A lingering user manager can outlive the last interactive login.
        let reply = bus
            .call_method(
                Some(LOGIN),
                path,
                Some("org.freedesktop.DBus.Properties"),
                "Get",
                &("org.freedesktop.login1.Session", "Class"),
            )
            .await?;
        let class = String::try_from(reply.body().deserialize::<OwnedVariant>()?)?;
        if class == "user" || class.starts_with("user-") {
            users.insert(uid);
        }
    }
    Ok(users.len())
}

fn distinct_users() -> io::Result<usize> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        tokio::time::timeout(Duration::from_millis(200), logins())
            .await
            .map_err(|_| io::Error::from(io::ErrorKind::TimedOut))?
            .map_err(io::Error::other)
    })
}

pub(super) fn count(diagnostics: bool) -> Option<usize> {
    match distinct_users() {
        Ok(count) => return Some(count),
        Err(_) => debug(diagnostics, "logind unavailable; trying who"),
    }
    let output = Helper::Who
        .resolve()
        .and_then(|path| helpers::run(&path, &[]))
        .inspect_err(|e| debug(diagnostics, format_args!("who: {e}")))
        .ok()?;
    let names: HashSet<_> = output
        .split(|&b| b == b'\n')
        .filter_map(|line| {
            line.split(u8::is_ascii_whitespace)
                .find(|word| !word.is_empty())
        })
        .collect();
    Some(names.len())
}
