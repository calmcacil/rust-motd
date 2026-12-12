use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{UnixListener, UnixStream};
use tokio::task::JoinSet;
use tokio::time::{Instant, timeout};

use crate::{
    bandwidth,
    protocol::{CollectError, Workload},
};

const MAX_CLIENTS: usize = 32;
const REQUEST_LIMIT: usize = 8192;
const RESPONSE_LIMIT: usize = 1024 * 1024;

pub(crate) async fn run(
    listener: UnixListener,
    home: PathBuf,
    shutdown: impl Future<Output = ()>,
) -> io::Result<()> {
    tokio::pin!(shutdown);
    let mut clients = JoinSet::new();
    let mut rejected = JoinSet::new();
    let result = loop {
        tokio::select! {
            biased;
            _ = &mut shutdown => break Ok(()),
            Some(result) = clients.join_next() => {
                if result.is_err() { eprintln!("status handler failed"); }
            }
            Some(_) = rejected.join_next() => (),
            connection = listener.accept() => {
                let stream = match connection {
                    Ok((stream, _)) => stream,
                    Err(e) => break Err(e),
                };
                if clients.len() < MAX_CLIENTS {
                    let home = home.clone();
                    clients.spawn(async move { handle(stream, Some(&home)).await });
                } else if rejected.len() < MAX_CLIENTS {
                    rejected.spawn(handle(stream, None));
                }
            }
        }
    };
    drop(listener);
    clients.shutdown().await;
    rejected.shutdown().await;
    result
}

async fn handle(mut stream: UnixStream, home: Option<&Path>) {
    // One request per connection: the header deadline also bounds reads and idle time.
    let response = match timeout(Duration::from_secs(2), read_request(&mut stream)).await {
        Ok(Ok(want_bandwidth)) => match home {
            Some(home) => {
                let deadline = Instant::now() + Duration::from_millis(750);
                let mut extra = [0];
                tokio::select! {
                    biased;
                    read = stream.read(&mut extra) => match read {
                        Ok(1) => Err(Failure::BadRequest),
                        _ => return,
                    },
                    result = collect(home, deadline, want_bandwidth) => result,
                }
            }
            None => Err(Failure::Busy),
        },
        Ok(Err(error)) => Err(error),
        Err(_) => return,
    };
    let (status, body) = match response {
        Ok(body) => ("200 OK", body),
        Err(error) => error.response(),
    };
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = timeout(Duration::from_secs(3), async {
        stream.write_all(header.as_bytes()).await?;
        stream.write_all(&body).await
    })
    .await;
}

async fn collect(home: &Path, deadline: Instant, want_bandwidth: bool) -> Result<Vec<u8>, Failure> {
    let (workloads, bandwidth) = tokio::join!(crate::quadlet::collect(home, deadline), async {
        if want_bandwidth {
            bandwidth::collect(deadline).await
        } else {
            None
        }
    });
    snapshot(workloads.map_err(Failure::Collection)?, bandwidth)
}

async fn read_request(stream: &mut UnixStream) -> Result<bool, Failure> {
    let mut bytes = [0; REQUEST_LIMIT];
    let mut used = 0;
    while used < bytes.len() {
        let n = stream
            .read(&mut bytes[used..])
            .await
            .map_err(|_| Failure::BadRequest)?;
        if n == 0 {
            break;
        }
        let start = used.saturating_sub(3);
        used += n;
        if bytes[start..used].windows(4).any(|w| w == b"\r\n\r\n") {
            return validate(&bytes[..used]);
        }
    }
    Err(Failure::BadRequest)
}

fn validate(bytes: &[u8]) -> Result<bool, Failure> {
    // The shortest header is four bytes ("X:\r\n").
    let mut headers = vec![httparse::EMPTY_HEADER; bytes.len() / 4];
    let mut request = httparse::Request::new(&mut headers);
    if request.parse(bytes) != Ok(httparse::Status::Complete(bytes.len()))
        || bytes
            .windows(2)
            .any(|pair| pair[1] == b'\n' && pair[0] != b'\r')
    {
        return Err(Failure::BadRequest);
    }
    if request.method != Some("GET") {
        return Err(Failure::Method);
    }
    let path = request.path.ok_or(Failure::BadRequest)?;
    if path.split('?').next() != Some("/v1/status") {
        return Err(Failure::NotFound);
    }
    if path.contains('?') || request.version != Some(1) {
        return Err(Failure::BadRequest);
    }
    let mut host = false;
    let mut length = false;
    let mut bandwidth = false;
    for header in request.headers.iter() {
        if header.name.eq_ignore_ascii_case("Host") {
            if host
                || header.value.is_empty()
                || header
                    .value
                    .iter()
                    .any(|b| !b.is_ascii_graphic() || b"/?#@,\\".contains(b))
            {
                return Err(Failure::BadRequest);
            }
            host = true;
        } else if header.name.eq_ignore_ascii_case("Content-Length") {
            if length || header.value.is_empty() || header.value.iter().any(|&b| b != b'0') {
                return Err(Failure::BadRequest);
            }
            length = true;
        } else if header.name.eq_ignore_ascii_case("X-Motd-Bandwidth") {
            bandwidth = header.value == b"1";
        } else if header.name.eq_ignore_ascii_case("Transfer-Encoding") {
            return Err(Failure::BadRequest);
        }
    }
    if !host {
        return Err(Failure::BadRequest);
    }
    Ok(bandwidth)
}

#[derive(Serialize)]
struct Snapshot {
    protocol_version: u8,
    observed_at: String,
    workloads: Vec<Workload>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bandwidth: Option<bandwidth::History>,
}

fn snapshot(
    mut workloads: Vec<Workload>,
    bandwidth: Option<bandwidth::History>,
) -> Result<Vec<u8>, Failure> {
    let observed_at = OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .map_err(|_| Failure::Collection(CollectError::Internal))?;
    workloads.sort_unstable_by(|a, b| a.name.cmp(&b.name));
    if workloads.iter().any(|w| w.name.trim().is_empty())
        || workloads.windows(2).any(|w| w[0].name == w[1].name)
    {
        return Err(Failure::Collection(CollectError::Internal));
    }
    let mut snapshot = Snapshot {
        protocol_version: 1,
        observed_at,
        workloads,
        bandwidth,
    };
    let mut body = vec![0; RESPONSE_LIMIT];
    let mut remaining = &mut body[..RESPONSE_LIMIT - 1];
    if serde_json::to_writer(&mut remaining, &snapshot).is_err() {
        snapshot.bandwidth.take().ok_or(Failure::TooLarge)?;
        remaining = &mut body[..RESPONSE_LIMIT - 1];
        serde_json::to_writer(&mut remaining, &snapshot).map_err(|_| Failure::TooLarge)?;
    }
    let len = RESPONSE_LIMIT - remaining.len();
    body[len - 1] = b'\n';
    body.truncate(len);
    Ok(body)
}

enum Failure {
    BadRequest,
    NotFound,
    Method,
    Collection(CollectError),
    TooLarge,
    Busy,
}

impl Failure {
    fn response(self) -> (&'static str, Vec<u8>) {
        let (status, code, message) = match self {
            Self::BadRequest => ("400 Bad Request", "bad_request", "invalid HTTP request"),
            Self::NotFound => ("404 Not Found", "not_found", "status endpoint not found"),
            Self::Method => (
                "405 Method Not Allowed",
                "method_not_allowed",
                "method is not allowed",
            ),
            Self::Collection(CollectError::PermissionDenied) => (
                "403 Forbidden",
                "permission_denied",
                "permission denied while collecting workload status",
            ),
            Self::Collection(CollectError::RuntimeUnavailable) => (
                "503 Service Unavailable",
                "runtime_unavailable",
                "workload runtime is unavailable",
            ),
            Self::Collection(CollectError::Timeout) => (
                "504 Gateway Timeout",
                "collection_timeout",
                "workload status collection timed out",
            ),
            Self::TooLarge => (
                "500 Internal Server Error",
                "response_too_large",
                "workload status response is too large",
            ),
            Self::Busy | Self::Collection(CollectError::Internal) => (
                if matches!(self, Self::Busy) {
                    "503 Service Unavailable"
                } else {
                    "500 Internal Server Error"
                },
                "internal_error",
                "internal status collection error",
            ),
        };
        if matches!(self, Self::Collection(_) | Self::TooLarge) {
            eprintln!("collection failed code={code}");
        }
        let body = format!(
            "{{\"protocol_version\":1,\"error\":{{\"code\":\"{code}\",\"message\":\"{message}\"}}}}\n"
        );
        (status, body.into_bytes())
    }
}
