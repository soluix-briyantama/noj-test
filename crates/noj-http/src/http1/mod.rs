//! HTTP/1.1 transport implementation (scaffold; full transport built in E19).
#![allow(clippy::disallowed_types)]

/// Raw HTTP/1.1 transport; disallowed outside `noj-http` via `clippy.toml`.
#[derive(Debug, Default)]
pub struct Http1Transport;
