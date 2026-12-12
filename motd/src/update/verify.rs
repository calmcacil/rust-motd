use super::release::Release;
use ed25519_dalek::{Signature, VerifyingKey};
use semver::Version;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs::{File, Permissions};
use std::io::{self, Error, Read, Seek, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub(super) fn stage(release: &Release, path: &Path) -> io::Result<()> {
    let (name, machine) = match std::env::consts::ARCH {
        "x86_64" => ("motd-linux-amd64", 62),
        "aarch64" => ("motd-linux-arm64", 183),
        _ => return Err(Error::other("unsupported update architecture")),
    };
    let binary = release.asset(name)?;
    let expected = verified_digest(release, name)?;
    let mut file = File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    let mut hash = Sha256::new();
    release
        .fetch(binary, 100 << 20, |chunk| {
            file.write_all(chunk)?;
            hash.update(chunk);
            Ok(())
        })
        .map_err(|e| Error::other(format!("download {name}: {e}")))?;
    if hash.finalize()[..] != expected {
        return Err(Error::other(format!("SHA-256 mismatch for {name}")));
    }
    let mut header = [0; 64];
    file.rewind()?;
    file.read_exact(&mut header)
        .map_err(|_| Error::other("truncated ELF header"))?;
    if &header[..7] != b"\x7fELF\x02\x01\x01" || header[18..20] != [machine, 0] {
        return Err(Error::other(format!("wrong ELF architecture for {name}")));
    }
    file.set_permissions(Permissions::from_mode(0o755))?;
    file.sync_all()?;
    drop(file);
    check_version(path, &release.version)
}

fn verified_digest(release: &Release, name: &str) -> io::Result<[u8; 32]> {
    let key = option_env!("MOTD_PUBLIC_KEY_HEX")
        .and_then(hex32)
        .and_then(|b| VerifyingKey::from_bytes(&b).ok())
        .filter(|key| !key.is_weak())
        .ok_or_else(|| Error::other("missing or invalid embedded release verification key"))?;
    let manifest = release.asset("checksums.txt")?;
    let signature = release.asset("checksums.txt.sig")?;
    let mut bytes = Vec::new();
    let mut sig = Vec::new();
    release
        .fetch(manifest, (64 << 10) - 1, |b| bytes.write_all(b))
        .map_err(|e| Error::other(format!("download checksums.txt: {e}")))?;
    release
        .fetch(signature, 64, |b| sig.write_all(b))
        .map_err(|e| Error::other(format!("download checksums.txt.sig: {e}")))?;
    Signature::from_slice(&sig)
        .and_then(|s| key.verify_strict(&bytes, &s))
        .map_err(|_| Error::other("checksums.txt signature verification failed"))?;
    let text = std::str::from_utf8(&bytes).map_err(|_| Error::other("invalid checksums.txt"))?;
    let mut seen = HashSet::new();
    let mut selected = None;
    for line in text.lines() {
        let (sum, rest) = line
            .split_once(' ')
            .ok_or_else(|| Error::other("invalid checksum entry"))?;
        let sum = hex32(sum).ok_or_else(|| Error::other("invalid SHA-256 checksum"))?;
        let file = rest
            .strip_prefix([' ', '*'])
            .ok_or_else(|| Error::other("invalid checksum marker"))?;
        if matches!(file, "" | "." | "..")
            || !file
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            || !seen.insert(file)
        {
            return Err(Error::other("invalid or duplicate checksum filename"));
        }
        if file == name {
            selected = Some(sum);
        }
    }
    selected.ok_or_else(|| Error::other(format!("missing checksum for {name}")))
}

fn hex32(text: &str) -> Option<[u8; 32]> {
    if text.len() != 64 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut bytes = [0; 32];
    for (i, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(bytes)
}

fn check_version(path: &Path, version: &Version) -> io::Result<()> {
    let mut child = Command::new(path)
        .arg("-v")
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| Error::other(format!("run staged -v: {e}")))?;
    let deadline = Instant::now() + Duration::from_secs(2);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Error::other("staged -v failed or timed out"));
            }
        }
    };
    let mut line = String::new();
    child
        .stdout
        .ok_or_else(|| Error::other("missing staged -v output"))?
        .take(256)
        .read_to_string(&mut line)?;
    let date = line
        .strip_prefix(&format!("MOTD Script v{version} (Built "))
        .and_then(|s| s.strip_suffix(")\n"));
    if !status.success() || !date.is_some_and(|s| !s.is_empty() && !s.contains(char::is_control)) {
        return Err(Error::other(format!(
            "staged -v did not report version {version}"
        )));
    }
    Ok(())
}
