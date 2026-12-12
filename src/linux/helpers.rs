use rustix::event::{PollFd, PollFlags, poll};
use rustix::fs::{OFlags, fcntl_getfl, fcntl_setfl};
use rustix::process::{
    Pid, PidfdFlags, Signal, getpid, getppid, kill_process_group, pidfd_open,
    set_parent_process_death_signal,
};
use std::io::{self, ErrorKind, Read};
use std::os::fd::AsFd;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

const PATH: &str = "/usr/bin:/usr/sbin:/bin:/sbin";
const LIMIT: usize = 10 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(2);

pub(super) enum Helper {
    Figlet,
    Vnstat,
    Who,
}

pub(super) struct TrustedPath(PathBuf);

impl Helper {
    pub(super) fn resolve(self) -> io::Result<TrustedPath> {
        let name = match self {
            Self::Figlet => "figlet",
            Self::Vnstat => "vnstat",
            Self::Who => "who",
        };
        std::env::split_paths(PATH)
            .map(|dir| dir.join(name))
            .find(|path| {
                path.metadata()
                    .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
            })
            .map(TrustedPath)
            .ok_or_else(|| io::Error::new(ErrorKind::NotFound, "not found in trusted directories"))
    }
}

pub(super) fn run(path: &TrustedPath, args: &[&str]) -> io::Result<Vec<u8>> {
    let deadline = Instant::now() + TIMEOUT;
    let mut command = Command::new(&path.0);
    command
        .args(args)
        .env("PATH", PATH)
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());

    let parent = getpid();
    // SAFETY: Only Linux syscalls and allocation-free error conversion between fork and exec.
    unsafe {
        command.pre_exec(move || {
            set_parent_process_death_signal(Some(Signal::KILL))?;
            if getppid() != Some(parent) {
                return Err(ErrorKind::Interrupted.into());
            }
            Ok(())
        });
    }
    let mut child = command.spawn()?;
    match capture(&mut child, deadline) {
        Ok((status, output)) if status.success() => Ok(output),
        Ok((status, _)) => Err(io::Error::other(status.to_string())),
        Err(error) => {
            // The group leader has not been reaped, so its PID cannot be reused.
            if let Some(group) = Pid::from_raw(child.id() as i32) {
                let _ = kill_process_group(group, Signal::KILL);
            }
            let _ = child.kill();
            child.wait()?;
            Err(error)
        }
    }
}

fn capture(child: &mut Child, deadline: Instant) -> io::Result<(ExitStatus, Vec<u8>)> {
    let mut stdout = child.stdout.take().expect("stdout was piped");
    fcntl_setfl(&stdout, fcntl_getfl(&stdout)? | OFlags::NONBLOCK)?;
    let mut output = Vec::new();
    let mut buffer = [0; 16384];
    loop {
        remaining(deadline)?;
        match stdout.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => {
                if output.len() + n > LIMIT {
                    return Err(io::Error::new(
                        ErrorKind::InvalidData,
                        "output exceeds 10 MiB",
                    ));
                }
                output.extend_from_slice(&buffer[..n]);
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) if e.kind() == ErrorKind::WouldBlock => wait_readable(&stdout, deadline)?,
            Err(e) => return Err(e),
        }
    }
    // A helper can close stdout long before it exits. Keep the same deadline for both.
    if let Some(status) = child.try_wait()? {
        return Ok((status, output));
    }
    let pidfd = pidfd_open(Pid::from_child(child), PidfdFlags::empty()).ok();
    loop {
        if let Some(fd) = &pidfd {
            wait_readable(fd, deadline)?;
        } else {
            // Older kernels and some sandboxes do not support pidfds.
            std::thread::sleep(remaining(deadline)?.min(Duration::from_millis(2)));
        }
        if let Some(status) = child.try_wait()? {
            return Ok((status, output));
        }
    }
}

fn remaining(deadline: Instant) -> io::Result<Duration> {
    deadline
        .checked_duration_since(Instant::now())
        .ok_or_else(|| io::Error::new(ErrorKind::TimedOut, "timed out after 2 seconds"))
}

fn wait_readable(fd: &impl AsFd, deadline: Instant) -> io::Result<()> {
    let mut fds = [PollFd::new(fd, PollFlags::IN)];
    loop {
        let timeout = remaining(deadline)?
            .try_into()
            .expect("bounded by two seconds");
        match poll(&mut fds, Some(&timeout)) {
            Ok(0) | Err(rustix::io::Errno::INTR) => continue,
            Ok(_) => return Ok(()),
            Err(e) => return Err(e.into()),
        }
    }
}
