//! API workbench, module gating, and host bridge IPC commands (E18-S01-T03, E18-S04-T02).
use std::io::Write;
use std::path::{Component, Path};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use noj_core::api::{EngineRequest, HttpVersionPref};
use noj_core::{ActiveModules, ErrorCode};
use noj_engine::api::{ApiSendEvent, ApiSendPipeline};
use tauri::ipc::Channel;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use tokio_util::sync::CancellationToken;

use crate::dto::{ApiSendEventDto, ApiSendRequestDto, FileFilterDto, IpcError, ModulesStateDto};
use crate::state::AppState;

static SEND_SEQ: AtomicU64 = AtomicU64::new(1);

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, IpcError> + Send + 'static,
) -> Result<T, IpcError> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| IpcError::new(ErrorCode::Internal, e.to_string()))?
}

fn lock<T>(m: &Mutex<T>) -> Result<MutexGuard<'_, T>, IpcError> {
    m.lock()
        .map_err(|_| IpcError::new(ErrorCode::Internal, "state lock poisoned"))
}

fn modules_state(
    installed: ActiveModules,
    override_modules: Option<ActiveModules>,
) -> ModulesStateDto {
    let effective = override_modules
        .filter(|m| m.is_valid())
        .unwrap_or(installed);
    ModulesStateDto {
        installed,
        effective,
        override_modules,
    }
}

fn map_event(ev: ApiSendEvent) -> ApiSendEventDto {
    match ev {
        ApiSendEvent::Started { send_id } => ApiSendEventDto::Started { send_id },
        ApiSendEvent::RequestSent { wire_capture } => ApiSendEventDto::RequestSent {
            is_exact_wire: wire_capture.is_exact_wire,
            limitation_label: wire_capture.limitation_label,
            header_text: String::from_utf8_lossy(&wire_capture.header_bytes).into_owned(),
            body_preview: String::from_utf8_lossy(&wire_capture.body_preview).into_owned(),
            body_truncated: wire_capture.body_truncated,
        },
        ApiSendEvent::ResponseHead { head } => ApiSendEventDto::ResponseHead {
            status: head.status,
            reason: head.reason,
            http_version: head.http_version,
            headers: head.headers,
            header_wire_bytes: head.header_wire_bytes,
        },
        ApiSendEvent::ResponseChunk {
            bytes_len,
            preview_utf8,
        } => ApiSendEventDto::ResponseChunk {
            bytes_len,
            preview_utf8,
        },
        ApiSendEvent::Finished { summary } => ApiSendEventDto::Finished {
            status: summary.head.status,
            wire_body_bytes: summary.wire_body_bytes,
            decoded_body_bytes: summary.decoded_body_bytes,
            elapsed_ms: summary.elapsed_ms,
        },
        ApiSendEvent::Cancelled => ApiSendEventDto::Cancelled,
        ApiSendEvent::Failed { message } => ApiSendEventDto::Failed { message },
    }
}

#[tauri::command]
pub async fn app_modules_get(state: State<'_, AppState>) -> Result<ModulesStateDto, IpcError> {
    let override_modules = *lock(&state.modules_override)?;
    Ok(modules_state(state.installed_modules, override_modules))
}

#[tauri::command]
pub async fn app_modules_set(
    state: State<'_, AppState>,
    modules: Option<ActiveModules>,
) -> Result<ModulesStateDto, IpcError> {
    if let Some(m) = modules {
        if !m.is_valid() {
            return Err(IpcError::new(
                ErrorCode::InvalidArgument,
                "at least one module (web or api) must remain enabled",
            ));
        }
    }
    let mut guard = lock(&state.modules_override)?;
    *guard = modules;
    Ok(modules_state(state.installed_modules, *guard))
}

#[tauri::command]
pub async fn api_send_start(
    state: State<'_, AppState>,
    req: ApiSendRequestDto,
    on_event: Channel<ApiSendEventDto>,
) -> Result<String, IpcError> {
    let method = req.method.trim().to_string();
    let url = req.url.trim().to_string();
    if method.is_empty() {
        return Err(IpcError::new(
            ErrorCode::InvalidArgument,
            "HTTP method is empty",
        ));
    }
    if url.is_empty() {
        return Err(IpcError::new(
            ErrorCode::InvalidArgument,
            "request URL is empty",
        ));
    }

    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let seq = SEND_SEQ.fetch_add(1, Ordering::Relaxed);
    let send_id = format!("api-{now_ms}-{seq}");

    let cancel = CancellationToken::new();
    {
        let mut sends = lock(&state.api_sends)?;
        sends.insert(send_id.clone(), cancel.clone());
    }

    let engine_req = EngineRequest {
        method,
        url,
        auto_encode_url: false,
        headers: req.headers,
        body: req.body.into_bytes(),
        http_version: HttpVersionPref::AlpnDefault,
        connect_timeout_ms: req.connect_timeout_ms.unwrap_or(15_000),
        read_timeout_ms: req.read_timeout_ms.unwrap_or(30_000),
        follow_redirects: req.follow_redirects.unwrap_or(true),
        max_redirects: 10,
        verify_tls: req.verify_tls.unwrap_or(true),
        decompress: true,
    };

    let http = state.http.clone();
    let sends = state.api_sends.clone();
    let task_send_id = send_id.clone();

    tauri::async_runtime::spawn(async move {
        let pipeline = ApiSendPipeline::new(http);
        let channel = on_event;
        let _ = pipeline
            .execute(
                task_send_id.clone(),
                engine_req,
                cancel,
                Arc::new(move |ev| {
                    let _ = channel.send(map_event(ev));
                }),
            )
            .await;
        if let Ok(mut guard) = sends.lock() {
            guard.remove(&task_send_id);
        }
    });

    Ok(send_id)
}

#[tauri::command]
pub async fn api_send_cancel(
    state: State<'_, AppState>,
    send_id: String,
) -> Result<bool, IpcError> {
    let token = lock(&state.api_sends)?.remove(&send_id);
    if let Some(t) = token {
        t.cancel();
        Ok(true)
    } else {
        Ok(false)
    }
}

#[tauri::command]
pub async fn host_pick_file(
    app: AppHandle,
    title: Option<String>,
    filters: Option<Vec<FileFilterDto>>,
) -> Result<Option<String>, IpcError> {
    blocking(move || {
        let mut dialog = app.dialog().file();
        if let Some(t) = title {
            dialog = dialog.set_title(t);
        }
        if let Some(filters) = filters {
            for f in filters {
                let exts: Vec<&str> = f.extensions.iter().map(String::as_str).collect();
                dialog = dialog.add_filter(f.name, &exts);
            }
        }
        let Some(picked) = dialog.blocking_pick_file() else {
            return Ok(None);
        };
        let path = picked
            .into_path()
            .map_err(|e| IpcError::new(ErrorCode::InvalidPath, e.to_string()))?;
        Ok(Some(path.to_string_lossy().into_owned()))
    })
    .await
}

#[tauri::command]
pub async fn host_save_file(
    app: AppHandle,
    default_name: Option<String>,
    filters: Option<Vec<FileFilterDto>>,
) -> Result<Option<String>, IpcError> {
    blocking(move || {
        let mut dialog = app.dialog().file();
        if let Some(name) = default_name {
            dialog = dialog.set_file_name(name);
        }
        if let Some(filters) = filters {
            for f in filters {
                let exts: Vec<&str> = f.extensions.iter().map(String::as_str).collect();
                dialog = dialog.add_filter(f.name, &exts);
            }
        }
        let Some(picked) = dialog.blocking_save_file() else {
            return Ok(None);
        };
        let path = picked
            .into_path()
            .map_err(|e| IpcError::new(ErrorCode::InvalidPath, e.to_string()))?;
        Ok(Some(path.to_string_lossy().into_owned()))
    })
    .await
}

#[tauri::command]
pub async fn host_clipboard_write(text: String) -> Result<(), IpcError> {
    blocking(move || write_clipboard_os(&text)).await
}

fn write_clipboard_os(text: &str) -> Result<(), IpcError> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut child = Command::new("clip")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| IpcError::new(ErrorCode::Io, format!("clipboard failed: {e}")))?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(text.as_bytes()).map_err(|e| {
                IpcError::new(ErrorCode::Io, format!("clipboard write failed: {e}"))
            })?;
        }
        let status = child
            .wait()
            .map_err(|e| IpcError::new(ErrorCode::Io, format!("clipboard wait failed: {e}")))?;
        if !status.success() {
            return Err(IpcError::new(
                ErrorCode::Io,
                format!("clip exited with status {status}"),
            ));
        }
        Ok(())
    }

    #[cfg(target_os = "macos")]
    {
        let mut child = Command::new("pbcopy")
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|e| IpcError::new(ErrorCode::Io, format!("pbcopy failed: {e}")))?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(text.as_bytes())
                .map_err(|e| IpcError::new(ErrorCode::Io, format!("pbcopy write failed: {e}")))?;
        }
        let status = child
            .wait()
            .map_err(|e| IpcError::new(ErrorCode::Io, format!("pbcopy wait failed: {e}")))?;
        if !status.success() {
            return Err(IpcError::new(
                ErrorCode::Io,
                format!("pbcopy exited with status {status}"),
            ));
        }
        Ok(())
    }

    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        for (bin, args) in [
            ("wl-copy", &[][..]),
            ("xclip", &["-selection", "clipboard"][..]),
        ] {
            if let Ok(mut child) = Command::new(bin).args(args).stdin(Stdio::piped()).spawn() {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(text.as_bytes());
                }
                if let Ok(status) = child.wait() {
                    if status.success() {
                        return Ok(());
                    }
                }
            }
        }
        Err(IpcError::new(
            ErrorCode::Io,
            "no clipboard utility (wl-copy/xclip) available",
        ))
    }
}

#[tauri::command]
pub async fn host_reveal_in_folder(
    state: State<'_, AppState>,
    rel_path: String,
) -> Result<(), IpcError> {
    let root = {
        let guard = lock(&state.current)?;
        let ws = guard
            .as_ref()
            .ok_or_else(|| IpcError::new(ErrorCode::NoOpenWorkspace, "no workspace is open"))?;
        ws.canonical_root().to_path_buf()
    };

    blocking(move || {
        let rel = Path::new(rel_path.trim());
        if rel_path.trim().is_empty()
            || rel.is_absolute()
            || rel.components().any(|c| {
                matches!(
                    c,
                    Component::ParentDir | Component::RootDir | Component::Prefix(_)
                )
            })
        {
            return Err(IpcError::new(
                ErrorCode::InvalidPath,
                "path must be a relative path inside the workspace",
            ));
        }
        let candidate = root.join(rel);
        let canonical = candidate
            .canonicalize()
            .map_err(|e| IpcError::new(ErrorCode::Io, e.to_string()))?;
        if !canonical.starts_with(&root) {
            return Err(IpcError::new(
                ErrorCode::InvalidPath,
                "path escapes workspace root",
            ));
        }

        #[cfg(target_os = "windows")]
        {
            let arg = format!("/select,{}", canonical.display());
            Command::new("explorer")
                .arg(arg)
                .spawn()
                .map_err(|e| IpcError::new(ErrorCode::Io, e.to_string()))?;
        }
        #[cfg(target_os = "macos")]
        {
            Command::new("open")
                .arg("-R")
                .arg(&canonical)
                .spawn()
                .map_err(|e| IpcError::new(ErrorCode::Io, e.to_string()))?;
        }
        #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
        {
            let target = canonical.parent().unwrap_or(&canonical);
            Command::new("xdg-open")
                .arg(target)
                .spawn()
                .map_err(|e| IpcError::new(ErrorCode::Io, e.to_string()))?;
        }
        Ok(())
    })
    .await
}
