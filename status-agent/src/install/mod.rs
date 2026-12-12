mod files;
mod socket;
mod system;

use crate::config::{Config, default_path};
use anyhow::{Context, Result, ensure};
use files::{Entry, absolute, directory};
use nix::unistd::{Gid, Group, Uid, User};
use std::{
    env,
    fs::{self, File},
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

const SERVICE: &str = "motd-status-agent.service";
const UNIT: &str = "/etc/systemd/system/motd-status-agent.service";
const RULE: &str = "/etc/tmpfiles.d/motd-status-agent.conf";

fn lock(action: &str) -> Result<File> {
    ensure!(
        Uid::current().is_root() && Uid::effective().is_root(),
        "{action} must run as root to manage the system service"
    );
    let dir = files::trusted(Path::new("/etc/systemd/system"))?;
    dir.try_lock()
        .context("another service installation may be in progress")?;
    Ok(dir)
}

fn account_name(name: &str) -> Result<()> {
    ensure!(
        name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            && name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c)),
        "invalid account name {name:?}"
    );
    Ok(())
}

fn target(name: &str) -> Result<User> {
    account_name(name)?;
    let user = User::from_name(name)?.with_context(|| format!("unknown workload user {name:?}"))?;
    ensure!(
        user.name == name && !user.uid.is_root() && user.gid.as_raw() != 0,
        "the workload user and primary group must not be root"
    );
    absolute(&user.dir)?;
    Ok(user)
}

struct Service {
    unit: Entry,
    rule: Entry,
    config: Option<Entry>,
    state: system::State,
}

impl Service {
    fn open() -> Result<Self> {
        Ok(Self {
            unit: Entry::system(UNIT)?,
            rule: Entry::system(RULE)?,
            config: None,
            state: system::State::inspect()?,
        })
    }

    fn setting(&self, key: &str) -> Option<&str> {
        std::str::from_utf8(&self.unit.prior.as_ref()?.data)
            .ok()?
            .lines()
            .find_map(|l| l.strip_prefix(key))
    }

    fn change(&mut self, apply: impl FnOnce(&mut Self) -> Result<()>) -> Result<()> {
        let Err(err) = self.state.quiesce().and_then(|_| apply(self)) else {
            return Ok(());
        };
        let mut failures = Vec::new();
        let mut attempt = |result: Result<()>| {
            if let Err(e) = result {
                failures.push(format!("{e:#}"));
            }
        };
        attempt(system::State::inspect().and_then(|s| s.quiesce()));
        if let Some(config) = &self.config {
            attempt(config.restore());
        }
        attempt(self.rule.restore());
        attempt(self.unit.restore());
        attempt(self.state.restore());
        if failures.is_empty() {
            return Err(err.context("service change failed; prior files and activation restored"));
        }
        anyhow::bail!(
            "{err:#}; rollback incomplete: {}; restore prior config and unit, reload systemd and check systemctl status {SERVICE}",
            failures.join("; ")
        )
    }
}

pub fn install(config: Config, path: Option<PathBuf>) -> Result<()> {
    let _lock = lock("install")?;
    let user = target(&config.user)?;
    account_name(&config.group)?;
    let group = Group::from_name(&config.group)?.with_context(|| {
        format!(
            "lookup access group {:?}: create it before installing",
            config.group
        )
    })?;
    ensure!(
        group.gid.as_raw() != 0 && group.name == config.group,
        "expected an existing non-root access group"
    );
    let path = path.unwrap_or_else(|| default_path(&user.dir));
    let config_path = absolute(&path)?;
    let socket_path = absolute(&config.socket_path)?;
    let exe = env::current_exe()?;
    files::executable(&exe)?;
    ensure!(
        files::same(&exe.metadata()?, &fs::metadata("/proc/self/exe")?),
        "executable replaced during installation"
    );
    let mut service = Service::open()?;
    ensure!(
        service
            .setting("# AgentConfig=")
            .is_none_or(|prior| prior == config_path)
            && service
                .setting("# AgentSocket=")
                .is_none_or(|prior| prior == socket_path),
        "installed paths differ; replace the binary in place to upgrade"
    );
    ensure!(
        service
            .setting("User=")
            .is_none_or(|name| name == user.name),
        "service already belongs to another user"
    );
    directory(&user.dir, Some(user.uid), None)?.context("workload home is missing")?;
    let parent = directory(path.parent().unwrap(), Some(user.uid), Some(user.gid))?.unwrap();
    let entry = Entry::open(&path, parent)?;
    if let Some(old) = &entry.prior {
        let existing: Config =
            serde_json::from_slice(&old.data).context("read existing agent configuration")?;
        ensure!(
            old.meta.uid() == user.uid.as_raw()
                && existing.user == config.user
                && existing.group == config.group
                && existing.socket_path == config.socket_path
                && existing.linger == config.linger,
            "existing configuration differs; upgrade by replacing the binary, or explicitly remove the old installation"
        );
    }
    service.config = Some(entry);
    socket::prepare(&config.socket_path, user.uid, group.gid)?;
    system::preflight(&user, config.linger)?;
    let unit = system::unit(&user, &config, config_path, absolute(&exe)?);
    let rule = format!("d /run/motd-status 02750 {} {} -\n", user.name, group.name);
    service.change(|service| {
        let entry = service.config.as_mut().unwrap();
        let data = if let Some(old) = &entry.prior {
            old.data.clone()
        } else {
            let mut json = serde_json::to_vec_pretty(&config)?;
            json.push(b'\n');
            json
        };
        entry
            .write(&data, user.uid, user.gid, 0o600)
            .context("save configuration")?;
        service
            .unit
            .write(unit.as_bytes(), Uid::from_raw(0), Gid::from_raw(0), 0o644)
            .context(UNIT)?;
        service
            .rule
            .write(rule.as_bytes(), Uid::from_raw(0), Gid::from_raw(0), 0o644)
            .context(RULE)?;
        system::activate(&user, socket_path)
    })?;
    println!(
        "installed and started {SERVICE} for {} at {socket_path}",
        user.name
    );
    Ok(())
}

pub fn uninstall(user: Option<String>, path: Option<PathBuf>) -> Result<()> {
    let _lock = lock("uninstall")?;
    let mut service = Service::open()?;
    let installed = service.setting("User=").map(str::to_owned);
    let requested = user.or_else(|| installed.clone());
    let path = path.or_else(|| service.setting("# AgentConfig=").map(PathBuf::from));
    let path = match (path, requested.as_deref()) {
        (Some(path), _) => Some(path),
        (None, Some(name)) => Some(default_path(&target(name)?.dir)),
        (None, None) => None,
    };
    let mut owner = requested;
    if let Some(path) = path {
        absolute(&path)?;
        if let Some(parent) = files::config_parent(path.parent().unwrap())? {
            let entry = Entry::open(&path, parent)?;
            if let Some(saved) = &entry.prior {
                let cfg: Config = serde_json::from_slice(&saved.data)
                    .context("read selected agent configuration")?;
                if !cfg.user.is_empty() {
                    owner = Some(cfg.user);
                }
                let account = target(owner.as_deref().context("specify the workload user")?)?;
                ensure!(
                    saved.meta.uid() == account.uid.as_raw(),
                    "selected config is not owned by {}",
                    account.name
                );
                let confirmed = directory(path.parent().unwrap(), Some(account.uid), None)?
                    .context("config directory disappeared")?;
                entry.verify_parent(&confirmed)?;
            }
            service.config = Some(entry);
        }
    }
    ensure!(
        installed.is_none() || installed == owner,
        "selected owner does not match installed service"
    );
    let socket = service.setting("# AgentSocket=").map(PathBuf::from);
    service.change(|service| {
        if let Some(path) = socket
            && let Some(name) = installed
        {
            socket::cleanup(&path, target(&name)?.uid)?;
        }
        service.unit.remove()?;
        service.rule.remove()?;
        if let Some(config) = &mut service.config {
            config.remove()?;
        }
        system::reload()
    })?;
    println!(
        "agent service removed; Quadlets, Podman data, group membership, and linger were preserved"
    );
    Ok(())
}
