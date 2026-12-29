//! Timeout and cancellation helpers for connect, TLS handshake, and read/write phases (#500).

use std::future::Future;
use std::io::ErrorKind;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

use noj_core::api::HttpTransportError;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_util::sync::CancellationToken;

/// Computes the remaining deadline duration for a multi-step connect budget (`0` = unlimited).
pub fn remaining_budget(
    started: Instant,
    budget_ms: u32,
) -> Result<Option<Duration>, HttpTransportError> {
    if budget_ms == 0 {
        return Ok(None);
    }
    let total = Duration::from_millis(u64::from(budget_ms));
    match total.checked_sub(started.elapsed()) {
        Some(rem) if !rem.is_zero() => Ok(Some(rem)),
        _ => Err(HttpTransportError::ConnectTimeout),
    }
}

/// Runs `fut` with an optional timeout and immediate cancellation via `CancellationToken`.
pub async fn with_timeout_and_cancel<F, T>(
    fut: F,
    timeout: Option<Duration>,
    timeout_err: HttpTransportError,
    cancel: &CancellationToken,
) -> Result<T, HttpTransportError>
where
    F: Future<Output = Result<T, HttpTransportError>>,
{
    if cancel.is_cancelled() {
        return Err(HttpTransportError::Cancelled);
    }
    match timeout {
        Some(dur) => {
            tokio::select! {
                biased;
                _ = cancel.cancelled() => Err(HttpTransportError::Cancelled),
                res = tokio::time::timeout(dur, fut) => match res {
                    Ok(inner) => inner,
                    Err(_) => Err(timeout_err),
                },
            }
        }
        None => {
            tokio::select! {
                biased;
                _ = cancel.cancelled() => Err(HttpTransportError::Cancelled),
                res = fut => res,
            }
        }
    }
}

/// Resolves `host:port` under the connect timeout budget and cancellation token.
pub async fn resolve_host(
    host: &str,
    port: u16,
    started: Instant,
    connect_timeout_ms: u32,
    cancel: &CancellationToken,
) -> Result<Vec<SocketAddr>, HttpTransportError> {
    let budget = remaining_budget(started, connect_timeout_ms)?;
    let target = (host, port);
    let addrs = with_timeout_and_cancel(
        async move {
            tokio::net::lookup_host(target)
                .await
                .map(|iter| iter.collect::<Vec<_>>())
                .map_err(|e| HttpTransportError::Dns(e.to_string()))
        },
        budget,
        HttpTransportError::ConnectTimeout,
        cancel,
    )
    .await?;

    if addrs.is_empty() {
        return Err(HttpTransportError::Dns(format!(
            "no addresses resolved for {host}:{port}"
        )));
    }
    Ok(addrs)
}

/// Connects a TCP stream to the resolved addresses under the connect timeout budget.
pub async fn connect_tcp(
    addrs: &[SocketAddr],
    started: Instant,
    connect_timeout_ms: u32,
    cancel: &CancellationToken,
) -> Result<TcpStream, HttpTransportError> {
    let mut last_err: Option<std::io::Error> = None;
    for &addr in addrs {
        let budget = remaining_budget(started, connect_timeout_ms)?;
        match with_timeout_and_cancel(
            async move {
                TcpStream::connect(addr).await.map_err(|e| {
                    if e.kind() == ErrorKind::ConnectionRefused {
                        HttpTransportError::ConnectionRefused(e.to_string())
                    } else {
                        HttpTransportError::Io(e.to_string())
                    }
                })
            },
            budget,
            HttpTransportError::ConnectTimeout,
            cancel,
        )
        .await
        {
            Ok(stream) => return Ok(stream),
            Err(HttpTransportError::Cancelled) => return Err(HttpTransportError::Cancelled),
            Err(HttpTransportError::ConnectTimeout) => {
                return Err(HttpTransportError::ConnectTimeout);
            }
            Err(HttpTransportError::ConnectionRefused(msg)) => {
                last_err = Some(std::io::Error::new(ErrorKind::ConnectionRefused, msg));
            }
            Err(HttpTransportError::Io(msg)) => {
                last_err = Some(std::io::Error::other(msg));
            }
            Err(other) => return Err(other),
        }
    }

    match last_err {
        Some(e) if e.kind() == ErrorKind::ConnectionRefused => {
            Err(HttpTransportError::ConnectionRefused(e.to_string()))
        }
        Some(e) => Err(HttpTransportError::Io(e.to_string())),
        None => Err(HttpTransportError::Dns("no addresses to connect".into())),
    }
}

/// Performs a single `AsyncRead::read` bounded by `read_timeout_ms` (`0` = unlimited) and `cancel`.
pub async fn read_with_timeout<R: AsyncRead + Unpin>(
    stream: &mut R,
    buf: &mut [u8],
    read_timeout_ms: u32,
    cancel: &CancellationToken,
) -> Result<usize, HttpTransportError> {
    let timeout = (read_timeout_ms > 0).then(|| Duration::from_millis(u64::from(read_timeout_ms)));
    with_timeout_and_cancel(
        async move {
            stream
                .read(buf)
                .await
                .map_err(|e| HttpTransportError::Io(e.to_string()))
        },
        timeout,
        HttpTransportError::ReadTimeout,
        cancel,
    )
    .await
}

/// Writes `data` completely and optionally flushes, cancellable via `cancel`.
pub async fn write_all_cancellable<W: AsyncWrite + Unpin>(
    stream: &mut W,
    data: &[u8],
    cancel: &CancellationToken,
) -> Result<(), HttpTransportError> {
    with_timeout_and_cancel(
        async move {
            stream
                .write_all(data)
                .await
                .map_err(|e| HttpTransportError::Io(e.to_string()))
        },
        None,
        HttpTransportError::Io("write timed out".into()),
        cancel,
    )
    .await
}

/// Flushes an `AsyncWrite` stream, cancellable via `cancel`.
pub async fn flush_cancellable<W: AsyncWrite + Unpin>(
    stream: &mut W,
    cancel: &CancellationToken,
) -> Result<(), HttpTransportError> {
    with_timeout_and_cancel(
        async move {
            stream
                .flush()
                .await
                .map_err(|e| HttpTransportError::Io(e.to_string()))
        },
        None,
        HttpTransportError::Io("flush timed out".into()),
        cancel,
    )
    .await
}
