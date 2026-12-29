//! Outbound HTTP/1.1 and HTTP/2 adapter behind `noj_http::port::HttpEngine`.
#![forbid(unsafe_code)]

pub mod fake;
pub mod http1;
pub mod http2;
pub mod port;
