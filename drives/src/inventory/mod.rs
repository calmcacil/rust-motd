use std::collections::HashSet;
use std::fs::File;
use std::io::{self, ErrorKind, Read};
use std::os::unix::fs::{FileTypeExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use anyhow::{Context, ensure};
use nix::fcntl::OFlag;
use serde::Deserialize;

use crate::verdict::Verdict::{self, *};

const CONFIG_LIMIT: u64 = 65536;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    drives: Vec<Drive>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Drive {
    id: String,
    pub label: String,
    kind: Kind,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Kind {
    Ata,
    Nvme,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Ata => "ata",
            Self::Nvme => "nvme",
        }
    }
}

fn config() -> anyhow::Result<Vec<Drive>> {
    let file = File::options()
        .read(true)
        .custom_flags((OFlag::O_NOFOLLOW | OFlag::O_NONBLOCK).bits())
        .open("/etc/motd-drive-health/config.json")
        .context("open configuration")?;
    let meta = file.metadata().context("stat configuration")?;
    ensure!(meta.is_file(), "configuration must be a regular file");
    ensure!(meta.uid() == 0, "configuration must be owned by root");
    ensure!(
        meta.mode() & 0o022 == 0,
        "configuration must not be writable by group or others"
    );
    ensure!(
        meta.len() <= CONFIG_LIMIT,
        "configuration exceeds 65536 bytes"
    );
    let mut data = Vec::new();
    file.take(CONFIG_LIMIT + 1)
        .read_to_end(&mut data)
        .context("read configuration")?;
    ensure!(
        data.len() as u64 <= CONFIG_LIMIT,
        "configuration exceeds 65536 bytes"
    );
    // Serde also accepts positional arrays for structs. Require JSON objects here.
    let shape: serde_json::Value = serde_json::from_slice(&data).map_err(parse_error)?;
    ensure!(
        shape["drives"]
            .as_array()
            .is_some_and(|list| (1..=32).contains(&list.len())
                && list.iter().all(serde_json::Value::is_object)),
        "configuration: expected 1-32 drive objects"
    );
    // Decode the original bytes so duplicate fields are rejected.
    let Config { drives } = serde_json::from_slice(&data).map_err(parse_error)?;
    let mut ids = HashSet::new();
    let mut labels = HashSet::new();
    for (i, drive) in drives.iter().enumerate() {
        let label = &drive.label;
        ensure!(
            (1..=32).contains(&label.len())
                && label.trim() == label
                && label.bytes().all(|b| (32..=126).contains(&b)),
            "configuration: drives[{i}]: invalid label"
        );
        ensure!(
            drive.valid_id(),
            "configuration: drives[{i}]: invalid whole-device id for kind"
        );
        ensure!(
            ids.insert(&drive.id),
            "configuration: drives[{i}]: duplicate id"
        );
        ensure!(
            labels.insert(label),
            "configuration: drives[{i}]: duplicate label"
        );
    }
    Ok(drives)
}

fn parse_error(err: serde_json::Error) -> anyhow::Error {
    anyhow::anyhow!(
        "invalid configuration at line {}, column {}",
        err.line(),
        err.column()
    )
}

fn model_serial(value: &str) -> bool {
    value
        .rsplit_once('_')
        .is_some_and(|(model, serial)| !model.is_empty() && !serial.is_empty())
}

impl Drive {
    fn valid_id(&self) -> bool {
        let id = &self.id;
        if id.len() > 255
            || !id.bytes().all(|b| b.is_ascii_graphic() && b != b'/')
            || id
                .rsplit_once("-part")
                .is_some_and(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        {
            return false;
        }
        let Some((scheme, rest)) = id.split_once('-') else {
            return false;
        };
        if scheme != self.kind.name() {
            return false;
        }
        if self.kind == Kind::Ata {
            return model_serial(rest);
        }
        if let Some(hex) = rest.strip_prefix("eui.") {
            return matches!(hex.len(), 16 | 32) && hex.bytes().all(|b| b.is_ascii_hexdigit());
        }
        if let Some(hex) = rest.strip_prefix("nguid.") {
            return hex.len() == 32 && hex.bytes().all(|b| b.is_ascii_hexdigit());
        }
        !rest.starts_with("uuid.")
            && !rest.starts_with("nvme.")
            && rest.rsplit_once('_').is_some_and(|(prefix, n)| {
                model_serial(prefix) && n.parse::<u32>().is_ok_and(|v| v != 0 && v.to_string() == n)
            })
    }

    fn resolve(&self, owners: &mut Owners) -> Result<Device, Verdict> {
        let path = Path::new("/dev/disk/by-id")
            .join(&self.id)
            .canonicalize()
            .map_err(device_error)?;
        if path.parent() != Some(Path::new("/dev")) {
            return Err(Unsupported);
        }
        let meta = path.symlink_metadata().map_err(device_error)?;
        if !meta.file_type().is_block_device() {
            return Err(Unsupported);
        }
        let number = meta.rdev();
        if !owners.numbers.insert(number) {
            owners.duplicate = true;
        }
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or(Unsupported)?;
        let block = Path::new("/sys/class/block").join(name);
        block.symlink_metadata().map_err(topology_error)?;
        match block.join("partition").symlink_metadata() {
            Ok(_) => return Err(Unsupported),
            Err(e) if e.kind() == ErrorKind::NotFound => (),
            Err(_) => return Err(ProbeError),
        }
        let link = block
            .join("device")
            .canonicalize()
            .map_err(topology_error)?;
        let identity = match self.kind {
            Kind::Ata => {
                verify_ata(&link)?;
                Identity::Ata(link)
            }
            Kind::Nvme => {
                let controller = controller(&block, name, &link)?;
                if !owners.controllers.insert(controller.clone()) {
                    owners.duplicate = true;
                }
                let nsid = sysfs(&block.join("nsid"))
                    .map_err(|_| ProbeError)?
                    .trim()
                    .parse::<u32>()
                    .ok()
                    .filter(|n| *n > 0)
                    .ok_or(ProbeError)?;
                if self.wwid_hex().is_some() {
                    let wwid = sysfs(&block.join("wwid")).map_err(|_| ProbeError)?;
                    if wwid.trim().is_empty() {
                        return Err(ProbeError);
                    }
                    if self.id.strip_prefix("nvme-") != Some(wwid.trim()) {
                        return Err(IdentityMismatch);
                    }
                } else if !self.id.ends_with(&format!("_{nsid}")) {
                    return Err(IdentityMismatch);
                }
                Identity::Nvme { controller, nsid }
            }
        };
        Ok(Device {
            path,
            number,
            identity,
        })
    }

    fn wwid_hex(&self) -> Option<&str> {
        self.id
            .strip_prefix("nvme-eui.")
            .or_else(|| self.id.strip_prefix("nvme-nguid."))
    }
}

#[derive(Default)]
struct Owners {
    numbers: HashSet<u64>,
    controllers: HashSet<PathBuf>,
    duplicate: bool,
}

pub(crate) struct Entry {
    pub drive: Drive,
    pub device: Result<Device, Verdict>,
}

pub(crate) fn load() -> anyhow::Result<Vec<Entry>> {
    let mut owners = Owners::default();
    let mut entries = Vec::new();
    for drive in config()? {
        let device = drive.resolve(&mut owners);
        ensure!(
            !owners.duplicate,
            "configuration: duplicate whole device or NVMe controller"
        );
        entries.push(Entry { drive, device });
    }
    Ok(entries)
}

#[derive(PartialEq, Eq)]
pub(crate) struct Device {
    pub path: PathBuf,
    number: u64,
    identity: Identity,
}

#[derive(PartialEq, Eq)]
enum Identity {
    Ata(PathBuf),
    Nvme { controller: PathBuf, nsid: u32 },
}

#[derive(Deserialize)]
pub(crate) struct Namespace {
    id: Option<u32>,
    eui64: Option<String>,
    nguid: Option<String>,
}

impl Device {
    pub fn kind(&self) -> Kind {
        match self.identity {
            Identity::Ata(_) => Kind::Ata,
            Identity::Nvme { .. } => Kind::Nvme,
        }
    }

    pub fn recheck(&self, drive: &Drive) -> Result<(), Verdict> {
        if drive.resolve(&mut Owners::default())? != *self {
            return Err(IdentityMismatch);
        }
        Ok(())
    }

    pub fn verify(
        &self,
        drive: &Drive,
        kind: &str,
        model: &str,
        serial: &str,
        namespace: Option<&Namespace>,
    ) -> Result<(), Verdict> {
        if kind.is_empty() {
            return Err(InvalidResponse);
        }
        if kind != self.kind().name() {
            return Err(Unsupported);
        }
        if serial.trim().is_empty() {
            return Err(InvalidResponse);
        }
        let serial = encode(serial);
        match self.identity {
            Identity::Ata(_) => {
                if model.trim().is_empty() {
                    return Err(InvalidResponse);
                }
                if drive.id != format!("ata-{}_{serial}", encode(model)) {
                    return Err(IdentityMismatch);
                }
            }
            Identity::Nvme { nsid, .. } => {
                if namespace.and_then(|ns| ns.id).is_some_and(|id| id != nsid) {
                    return Err(IdentityMismatch);
                }
                if let Some(expected) = drive.wwid_hex() {
                    let reported = namespace.and_then(|ns| {
                        if expected.len() == 32 {
                            ns.nguid.as_deref()
                        } else {
                            ns.eui64.as_deref()
                        }
                    });
                    if let Some(value) = reported {
                        let hex = value.replace(['-', ':', ' ', '_'], "");
                        if !hex.is_empty()
                            && hex.bytes().all(|b| b.is_ascii_hexdigit())
                            && !expected.eq_ignore_ascii_case(&hex)
                        {
                            return Err(IdentityMismatch);
                        }
                    }
                } else if !drive.id.ends_with(&format!("_{serial}_{nsid}")) {
                    return Err(IdentityMismatch);
                }
            }
        }
        Ok(())
    }
}

fn encode(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("_")
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"#+-.:=@_".contains(&b) {
                b as char
            } else {
                '_'
            }
        })
        .collect()
}

fn device_error(err: io::Error) -> Verdict {
    match err.kind() {
        ErrorKind::NotFound => Missing,
        ErrorKind::PermissionDenied => AccessDenied,
        _ => ProbeError,
    }
}

fn topology_error(err: io::Error) -> Verdict {
    if err.kind() == ErrorKind::NotFound {
        Unsupported
    } else {
        ProbeError
    }
}

fn sysfs(path: &Path) -> io::Result<String> {
    let mut value = String::new();
    File::open(path)?.take(4097).read_to_string(&mut value)?;
    if value.len() > 4096 {
        return Err(ErrorKind::InvalidData.into());
    }
    value.truncate(value.trim_end_matches(['\0', '\n']).len());
    Ok(value)
}

fn verify_ata(link: &Path) -> Result<(), Verdict> {
    let native = link.ancestors().take(6).any(|path| {
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        let port = name
            .strip_prefix("ata")
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        (port
            && Path::new("/sys/class/ata_port")
                .join(name)
                .join("device")
                .canonicalize()
                .is_ok_and(|p| p == path))
            || path
                .join("driver")
                .canonicalize()
                .is_ok_and(|p| p.ends_with("libata"))
    });
    if !native {
        return Err(Unsupported);
    }
    match sysfs(&link.join("vendor")) {
        Ok(v) if v.trim().eq_ignore_ascii_case("ATA") => Ok(()),
        Ok(_) => Err(Unsupported),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(_) => Err(ProbeError),
    }
}

fn controller(block: &Path, name: &str, link: &Path) -> Result<PathBuf, Verdict> {
    let rest = name.strip_prefix("nvme").unwrap_or(name);
    if rest
        .trim_start_matches(|c: char| c.is_ascii_digit())
        .starts_with('c')
    {
        return Err(Unsupported);
    }
    let class = block.canonicalize().map_err(topology_error)?;
    if !class.ends_with(name) {
        return Err(Unsupported);
    }
    for path in class.ancestors().skip(1).take(3) {
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if name.starts_with("nvme")
            && !name.starts_with("nvme-subsys")
            && Path::new("/sys/class/nvme")
                .join(name)
                .canonicalize()
                .is_ok_and(|p| p == path)
        {
            if !link.starts_with(path) {
                return Err(Unsupported);
            }
            return Ok(path.to_owned());
        }
    }
    Err(Unsupported)
}
