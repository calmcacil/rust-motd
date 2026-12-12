use super::{SERVICE, UNIT, files};
use crate::config::Config;
use anyhow::{Context, Result, ensure};
use nix::unistd::User;
use std::{
    os::unix::fs::{FileTypeExt, MetadataExt},
    path::Path,
    process::{Command, Stdio},
    thread,
    time::Duration,
};

const SYSTEMCTL: &str = "/usr/bin/systemctl";
const LOGINCTL: &str = "/usr/bin/loginctl";
const RUNUSER: &str = "/usr/sbin/runuser";
const CURL: &str = "/usr/bin/curl";
const TMPFILES: &str = "/usr/bin/systemd-tmpfiles";

fn command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    cmd.env_clear()
        .env("PATH", "/usr/sbin:/usr/bin:/sbin:/bin")
        .env("LC_ALL", "C")
        .current_dir("/")
        .stdin(Stdio::null());
    cmd
}

fn run(program: &str, args: &[&str]) -> Result<String> {
    let out = command(program)
        .args(args)
        .output()
        .with_context(|| format!("execute {program}"))?;
    ensure!(
        out.status.success(),
        "{program} {}: {}: {}",
        args.join(" "),
        out.status,
        String::from_utf8_lossy(&out.stderr).trim()
    );
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

fn as_user(user: &User) -> Command {
    let mut cmd = command(RUNUSER);
    cmd.args(["-u", &user.name, "--", "/usr/bin/env", "-i"])
        .arg(format!("HOME={}", user.dir.display()))
        .arg(format!("XDG_RUNTIME_DIR=/run/user/{}", user.uid))
        .arg(format!(
            "DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/{}/bus",
            user.uid
        ));
    cmd
}

pub fn preflight(user: &User, linger: bool) -> Result<()> {
    for tool in [RUNUSER, "/usr/bin/env", "/usr/bin/podman", CURL, TMPFILES] {
        files::executable(Path::new(tool))?;
    }
    if linger {
        files::executable(Path::new(LOGINCTL))?;
        if run(
            LOGINCTL,
            &["show-user", &user.name, "-p", "Linger", "--value"],
        )
        .as_deref()
        .ok()
            != Some("yes")
        {
            run(LOGINCTL, &["enable-linger", &user.name])?;
            eprintln!(
                "linger enabled for {}; this persists even if installation fails",
                user.name
            );
        }
    } else {
        eprintln!("without existing linger, the user manager may stop after logout");
    }
    let runtime = format!("/run/user/{}", user.uid);
    for _ in 0..20 {
        if let Some(dir) = files::directory(Path::new(&runtime), Some(user.uid), None)?
            && dir.metadata()?.uid() == user.uid.as_raw()
            && files::anchored(&dir)
                .join("bus")
                .symlink_metadata()
                .is_ok_and(|m| m.file_type().is_socket())
            && as_user(user)
                .args([SYSTEMCTL, "--user", "show-environment"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()?
                .success()
        {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(150));
    }
    anyhow::bail!(
        "user systemd manager or session bus unavailable for {}; log in or enable linger",
        user.name
    )
}

pub fn unit(user: &User, cfg: &Config, path: &str, exe: &str) -> String {
    fn quote(value: &str) -> String {
        let escaped = value
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('%', "%%");
        format!("\"{escaped}\"")
    }
    let uid = user.uid;
    let name = &user.name;
    let primary = user.gid;
    let group = &cfg.group;
    let home = quote(&format!("HOME={}", user.dir.display()));
    let exe = quote(&format!(":{exe}"));
    let config = path;
    let path = quote(path);
    let socket = cfg.socket_path.display();
    format!(
        r#"[Unit]
Description=Rootless Podman MOTD status agent
Requires=user@{uid}.service
After=user@{uid}.service
# AgentSocket={socket}
# AgentConfig={config}

[Service]
Type=simple
User={name}
Group={group}
SupplementaryGroups={primary}
Environment={home}
Environment=XDG_RUNTIME_DIR=/run/user/{uid}
Environment=DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/{uid}/bus
ExecStart={exe} serve --config {path} --user {name}
Restart=on-failure
RestartSec=2s

[Install]
WantedBy=multi-user.target
"#
    )
}

pub struct State {
    enabled: bool,
    active: bool,
}

impl State {
    pub fn inspect() -> Result<Self> {
        files::executable(Path::new(SYSTEMCTL))?;
        let show = run(
            SYSTEMCTL,
            &[
                "show",
                "-p",
                "ActiveState,UnitFileState,FragmentPath,DropInPaths",
                SERVICE,
            ],
        )?;
        let field = |key: &str| show.lines().find_map(|l| l.strip_prefix(key)).unwrap_or("");
        ensure!(
            matches!(field("FragmentPath="), "" | UNIT) && field("DropInPaths=").is_empty(),
            "unexpected service location or overrides; inspect systemctl cat {SERVICE}"
        );
        let enabled = match field("UnitFileState=") {
            "enabled" => true,
            "disabled" | "" => false,
            other => anyhow::bail!("unsupported {SERVICE} enablement: {other}"),
        };
        let active = match field("ActiveState=") {
            "active" | "activating" => true,
            "inactive" | "failed" => false,
            other => anyhow::bail!("unexpected {SERVICE} state: {other}"),
        };
        Ok(Self { enabled, active })
    }

    pub fn quiesce(&self) -> Result<()> {
        if self.active {
            run(SYSTEMCTL, &["stop", SERVICE])?;
        }
        if self.enabled {
            run(SYSTEMCTL, &["disable", SERVICE])?;
        }
        Ok(())
    }

    pub fn restore(&self) -> Result<()> {
        reload()?;
        if self.enabled {
            run(SYSTEMCTL, &["enable", SERVICE])?;
        }
        if self.active {
            run(SYSTEMCTL, &["start", SERVICE])?;
        }
        Ok(())
    }
}

pub fn reload() -> Result<()> {
    run(SYSTEMCTL, &["daemon-reload"])?;
    Ok(())
}

pub fn activate(user: &User, socket: &str) -> Result<()> {
    run(TMPFILES, &["--create", super::RULE])?;
    reload()?;
    run(SYSTEMCTL, &["enable", "--now", SERVICE])?;
    for _ in 0..20 {
        let response = as_user(user)
            .args([
                CURL,
                "--disable",
                "--silent",
                "--fail",
                "--http1.1",
                "--max-time",
                "1",
                "--max-filesize",
                "1048576",
                "--unix-socket",
                socket,
                "http://localhost/v1/status",
            ])
            .output()?;
        if response.status.success() {
            let json: serde_json::Value = serde_json::from_slice(&response.stdout)?;
            ensure!(
                json["protocol_version"] == 1 && json["workloads"].is_array(),
                "invalid v1 status reply"
            );
            let state = State::inspect()?;
            ensure!(
                state.enabled && state.active,
                "{SERVICE} is not enabled and active"
            );
            return Ok(());
        }
        thread::sleep(Duration::from_millis(150));
    }
    anyhow::bail!(
        "status query failed as {}; inspect journalctl -u {SERVICE}",
        user.name
    )
}
