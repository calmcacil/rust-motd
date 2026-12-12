pub use motd_protocol::status::{Health, State, Workload};

#[derive(Debug, Clone, Copy)]
pub enum CollectError {
    RuntimeUnavailable,
    PermissionDenied,
    Timeout,
    Internal,
}
