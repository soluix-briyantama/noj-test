//! API workbench, module gating, and host bridge IPC commands (E18-S01-T03, E18-S04-T02).
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use noj_core::api::vars::{ApiVarScope, VarOrigin};
use noj_core::api::{
    resolve_implicit_headers, EngineRequest, HttpVersionPref, ImplicitHeaderAction,
};
use noj_core::{
    validate_environment_name, validate_secret_name, ActiveModules, ErrorCode, Secret, WorkspaceId,
};
use noj_engine::api::environments::compute_effective_variables;
use noj_engine::api::{ApiSendEvent, ApiSendPipeline};
use noj_store::{
    open_workspace_db, ApiCollectionIndex, ApiEnvCurrentStore, ApiFolderIndex, ApiHistoryEntry,
    ApiHistoryStore, ApiRequestMeta, ApiWorkspaceIndex, ApiWorkspaceRepo, HistorySearchQuery,
    WorkspaceRoot,
};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;
use tokio_util::sync::CancellationToken;

use crate::dto::{
    ApiCollectionIndexDto, ApiFolderIndexDto, ApiRequestMetaDto, ApiSendEventDto,
    ApiSendRequestDto, ApiWorkspaceIndexDto, EffectiveVarDto, FileFilterDto, HistoryEntryDto,
    HistorySearchDto, ImplicitHeaderDto, IpcError, ModulesStateDto, SpoolPageDto, WindowInfoDto,
};
use crate::state::AppState;

const WINDOW_TITLE: &str = "Nodra - NOJ Test";

static SEND_SEQ: AtomicU64 = AtomicU64::new(1);
static WINDOW_SEQ: AtomicU64 = AtomicU64::new(1);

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
        ApiSendEvent::RequestSent {
            wire_capture,
            is_exact_wire,
            limitation_label,
            header_preview,
            body_preview,
            redacted_ranges,
        } => ApiSendEventDto::RequestSent {
            is_exact_wire,
            limitation_label,
            header_text: header_preview,
            body_preview,
            body_truncated: wire_capture.body_truncated,
            redacted_ranges,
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

fn validate_secret_inputs(env: &str, name: &str) -> Result<(), IpcError> {
    validate_environment_name(env).map_err(|msg| IpcError::new(ErrorCode::InvalidArgument, msg))?;
    validate_secret_name(name).map_err(noj_store::StoreError::from)?;
    Ok(())
}

fn current_workspace_id(
    current: &Mutex<Option<noj_store::OpenWorkspace>>,
) -> Result<WorkspaceId, IpcError> {
    let guard = lock(current)?;
    let ws = guard
        .as_ref()
        .ok_or_else(|| IpcError::new(ErrorCode::NoOpenWorkspace, "no workspace is open"))?;
    ws.info()
        .id
        .ok_or_else(|| IpcError::new(ErrorCode::InvalidArgument, "workspace has no id"))
}

#[tauri::command]
pub async fn api_secret_list_names(
    state: State<'_, AppState>,
    env: String,
) -> Result<Vec<String>, IpcError> {
    validate_environment_name(&env)
        .map_err(|msg| IpcError::new(ErrorCode::InvalidArgument, msg))?;
    let current = Arc::clone(&state.current);
    blocking(move || {
        let guard = lock(&current)?;
        let ws = guard
            .as_ref()
            .ok_or_else(|| IpcError::new(ErrorCode::NoOpenWorkspace, "no workspace is open"))?;
        match ws.read_environment(&env) {
            Ok(env_file) => Ok(env_file.secrets.into_iter().collect()),
            Err(noj_store::StoreError::Io { source, .. })
                if source.kind() == std::io::ErrorKind::NotFound =>
            {
                Ok(Vec::new())
            }
            Err(e) => Err(e.into()),
        }
    })
    .await
}

#[tauri::command]
pub async fn api_secret_set(
    state: State<'_, AppState>,
    env: String,
    name: String,
    value: String,
) -> Result<(), IpcError> {
    let current = Arc::clone(&state.current);
    let secrets = Arc::clone(&state.secrets);
    blocking(move || {
        validate_secret_inputs(&env, &name)?;
        let secret = Secret::new(value).map_err(noj_store::StoreError::from)?;
        let ws_id = current_workspace_id(&current)?;
        secrets
            .set(&ws_id, &env, &name, &secret)
            .map_err(noj_store::StoreError::from)?;
        drop(secret);
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn api_secret_delete(
    state: State<'_, AppState>,
    env: String,
    name: String,
) -> Result<(), IpcError> {
    let current = Arc::clone(&state.current);
    let secrets = Arc::clone(&state.secrets);
    blocking(move || {
        validate_secret_inputs(&env, &name)?;
        let ws_id = current_workspace_id(&current)?;
        secrets
            .delete(&ws_id, &env, &name)
            .map_err(noj_store::StoreError::from)?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn api_secret_has(
    state: State<'_, AppState>,
    env: String,
    name: String,
) -> Result<bool, IpcError> {
    let current = Arc::clone(&state.current);
    let secrets = Arc::clone(&state.secrets);
    blocking(move || {
        validate_secret_inputs(&env, &name)?;
        let ws_id = current_workspace_id(&current)?;
        let exists = secrets
            .exists(&ws_id, &env, &name)
            .map_err(noj_store::StoreError::from)?;
        Ok(exists)
    })
    .await
}

fn next_window_label() -> String {
    let seq = WINDOW_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("ws-{seq}")
}

fn encode_query_component(input: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push('%');
            out.push(char::from(HEX[usize::from(byte >> 4)]));
            out.push(char::from(HEX[usize::from(byte & 0x0f)]));
        }
    }
    out
}

fn build_window_url_path(path: Option<&str>) -> String {
    match path.map(str::trim).filter(|p| !p.is_empty()) {
        Some(p) => format!("index.html?workspace={}", encode_query_component(p)),
        None => "index.html".to_string(),
    }
}

#[tauri::command]
pub async fn workspace_open_new_window(
    app: AppHandle,
    path: Option<String>,
) -> Result<WindowInfoDto, IpcError> {
    let label = next_window_label();
    let url_path = build_window_url_path(path.as_deref());
    let window = tauri::WebviewWindowBuilder::new(
        &app,
        &label,
        tauri::WebviewUrl::App(url_path.clone().into()),
    )
    .title(WINDOW_TITLE)
    .inner_size(1280.0, 800.0)
    .min_inner_size(960.0, 600.0)
    .build()
    .map_err(|e| IpcError::new(ErrorCode::Internal, format!("failed to open window: {e}")))?;

    let title = window.title().unwrap_or_else(|_| WINDOW_TITLE.to_string());
    let url = window.url().map(|u| u.to_string()).unwrap_or(url_path);

    Ok(WindowInfoDto { label, title, url })
}

#[tauri::command]
pub async fn workspace_list_windows(app: AppHandle) -> Result<Vec<WindowInfoDto>, IpcError> {
    let mut windows: Vec<WindowInfoDto> = app
        .webview_windows()
        .into_iter()
        .map(|(label, win)| WindowInfoDto {
            label,
            title: win.title().unwrap_or_default(),
            url: win.url().map(|u| u.to_string()).unwrap_or_default(),
        })
        .collect();
    windows.sort_by(|a, b| a.label.cmp(&b.label));
    Ok(windows)
}

#[tauri::command]
pub async fn api_response_read_page(
    state: State<'_, AppState>,
    exchange_id: String,
    offset: u64,
    length: u32,
) -> Result<SpoolPageDto, IpcError> {
    let spool = state.response_spool.clone();
    blocking(move || {
        let page = spool
            .read_page(&exchange_id, offset, length as usize)
            .map_err(IpcError::from)?;
        let bytes_len = u32::try_from(page.bytes.len()).unwrap_or(u32::MAX);
        Ok(SpoolPageDto {
            exchange_id: page.exchange_id,
            offset: page.offset,
            text: String::from_utf8_lossy(&page.bytes).into_owned(),
            bytes_len,
            total_bytes: page.total_bytes,
            has_more: page.has_more,
        })
    })
    .await
}

#[tauri::command]
pub async fn api_response_save_to_file(
    state: State<'_, AppState>,
    exchange_id: String,
    dest_path: String,
) -> Result<u64, IpcError> {
    let trimmed = dest_path.trim().to_string();
    if trimmed.is_empty() {
        return Err(IpcError::new(
            ErrorCode::InvalidArgument,
            "destination path is empty",
        ));
    }
    let spool = state.response_spool.clone();
    blocking(move || {
        spool
            .save_to_file(&exchange_id, &PathBuf::from(trimmed))
            .map_err(IpcError::from)
    })
    .await
}

fn parse_implicit_actions(
    overrides: BTreeMap<String, String>,
) -> BTreeMap<String, ImplicitHeaderAction> {
    overrides
        .into_iter()
        .map(|(k, v)| {
            let action = if v.eq_ignore_ascii_case("suppress") {
                ImplicitHeaderAction::Suppress
            } else if v.eq_ignore_ascii_case("default") {
                ImplicitHeaderAction::Default
            } else {
                ImplicitHeaderAction::Override(v)
            };
            (k, action)
        })
        .collect()
}

fn resolve_implicit_headers_dto(
    host: &str,
    content_length: Option<u64>,
    user_headers: &[(String, String)],
    overrides: BTreeMap<String, String>,
) -> Vec<ImplicitHeaderDto> {
    let cl = content_length.and_then(|n| usize::try_from(n).ok());
    let actions = parse_implicit_actions(overrides);
    resolve_implicit_headers(host, cl, user_headers, &actions)
        .into_iter()
        .map(|h| {
            let action = match h.action {
                ImplicitHeaderAction::Default => "default",
                ImplicitHeaderAction::Override(_) => "override",
                ImplicitHeaderAction::Suppress => "suppress",
            }
            .to_owned();
            ImplicitHeaderDto {
                name: h.name,
                value: h.value,
                action,
                overridden_by_user: h.overridden_by_user,
            }
        })
        .collect()
}

#[tauri::command]
pub async fn api_implicit_headers_preview(
    host: String,
    content_length: Option<u64>,
    user_headers: Vec<(String, String)>,
    overrides: BTreeMap<String, String>,
) -> Result<Vec<ImplicitHeaderDto>, IpcError> {
    Ok(resolve_implicit_headers_dto(
        &host,
        content_length,
        &user_headers,
        overrides,
    ))
}

fn clamp_zoom_factor(factor: f64) -> f64 {
    if !factor.is_finite() {
        1.0
    } else {
        factor.clamp(0.5, 2.0)
    }
}

#[tauri::command]
pub async fn window_set_zoom(window: WebviewWindow, factor: f64) -> Result<f64, IpcError> {
    let clamped = clamp_zoom_factor(factor);
    window
        .set_zoom(clamped)
        .map_err(|e| IpcError::new(ErrorCode::Io, e.to_string()))?;
    Ok(clamped)
}

fn current_workspace_root(
    current: &Mutex<Option<noj_store::OpenWorkspace>>,
) -> Result<WorkspaceRoot, IpcError> {
    let guard = lock(current)?;
    let ws = guard
        .as_ref()
        .ok_or_else(|| IpcError::new(ErrorCode::NoOpenWorkspace, "no workspace is open"))?;
    Ok(ws.workspace_root().clone())
}

fn map_request_meta(r: ApiRequestMeta) -> ApiRequestMetaDto {
    ApiRequestMetaDto {
        id: r.id,
        name: r.name,
        method: r.method,
        url: r.url,
        rel_path: r.rel_path,
    }
}

fn map_folder_index(f: ApiFolderIndex) -> ApiFolderIndexDto {
    ApiFolderIndexDto {
        id: f.id,
        name: f.name,
        rel_path: f.rel_path,
        order: f.order,
        folders: f.folders.into_iter().map(map_folder_index).collect(),
        requests: f.requests.into_iter().map(map_request_meta).collect(),
    }
}

fn map_collection_index(c: ApiCollectionIndex) -> ApiCollectionIndexDto {
    ApiCollectionIndexDto {
        id: c.id,
        name: c.name,
        rel_path: c.rel_path,
        order: c.order,
        folders: c.folders.into_iter().map(map_folder_index).collect(),
        requests: c.requests.into_iter().map(map_request_meta).collect(),
    }
}

fn map_workspace_index(idx: ApiWorkspaceIndex) -> ApiWorkspaceIndexDto {
    ApiWorkspaceIndexDto {
        collections: idx
            .collections
            .into_iter()
            .map(map_collection_index)
            .collect(),
    }
}

fn map_history_entry(e: ApiHistoryEntry) -> HistoryEntryDto {
    HistoryEntryDto {
        id: e.id,
        method: e.method,
        url: e.url,
        status: e.status,
        duration_ms: e.duration_ms,
        request_headers_json: e.request_headers_json,
        raw_request_masked: e.raw_request_masked,
        response_headers_json: e.response_headers_json,
        response_body_masked: e.response_body_masked,
        response_size_bytes: e.response_size_bytes,
        pinned: e.pinned,
        created_at: e.created_at,
    }
}

fn format_var_origin(origin: VarOrigin) -> String {
    match origin {
        VarOrigin::Local => "local".to_owned(),
        VarOrigin::Environment => "environment".to_owned(),
        VarOrigin::Folder(name) => format!("folder:{name}"),
        VarOrigin::Collection => "collection".to_owned(),
        VarOrigin::Global => "global".to_owned(),
        VarOrigin::Dynamic => "dynamic".to_owned(),
    }
}

#[tauri::command]
pub async fn api_collection_list(
    state: State<'_, AppState>,
) -> Result<ApiWorkspaceIndexDto, IpcError> {
    let root = current_workspace_root(&state.current)?;
    blocking(move || {
        let index = ApiWorkspaceRepo::build_lazy_index(&root)?;
        Ok(map_workspace_index(index))
    })
    .await
}

#[tauri::command]
pub async fn api_history_search(
    state: State<'_, AppState>,
    query: HistorySearchDto,
) -> Result<Vec<HistoryEntryDto>, IpcError> {
    let root = current_workspace_root(&state.current)?;
    blocking(move || {
        let conn = open_workspace_db(&root)?;
        let q = HistorySearchQuery {
            text: query.text,
            method: query.method,
            status_min: query.status_min,
            status_max: query.status_max,
            pinned_only: query.pinned_only,
            limit: query.limit.map_or(50, |l| l as usize),
            offset: query.offset.map_or(0, |o| o as usize),
        };
        let entries = ApiHistoryStore::search(&conn, &q)?;
        Ok(entries.into_iter().map(map_history_entry).collect())
    })
    .await
}

#[tauri::command]
pub async fn api_history_pin(
    state: State<'_, AppState>,
    id: String,
    pinned: bool,
) -> Result<(), IpcError> {
    let root = current_workspace_root(&state.current)?;
    blocking(move || {
        let conn = open_workspace_db(&root)?;
        ApiHistoryStore::set_pinned(&conn, &id, pinned)?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn api_history_delete(state: State<'_, AppState>, id: String) -> Result<(), IpcError> {
    let root = current_workspace_root(&state.current)?;
    blocking(move || {
        let mut conn = open_workspace_db(&root)?;
        ApiHistoryStore::delete(&mut conn, &id)?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn api_history_clear(
    state: State<'_, AppState>,
    include_pinned: bool,
) -> Result<u32, IpcError> {
    let root = current_workspace_root(&state.current)?;
    blocking(move || {
        let mut conn = open_workspace_db(&root)?;
        let deleted = if include_pinned {
            ApiHistoryStore::clear_all(&mut conn)?
        } else {
            ApiHistoryStore::clear_unpinned(&mut conn)?
        };
        Ok(u32::try_from(deleted).unwrap_or(u32::MAX))
    })
    .await
}

#[tauri::command]
pub async fn api_env_effective_vars(
    state: State<'_, AppState>,
    env_name: Option<String>,
    collection_vars: BTreeMap<String, String>,
    folder_vars: Vec<BTreeMap<String, String>>,
) -> Result<Vec<EffectiveVarDto>, IpcError> {
    if let Some(name) = &env_name {
        validate_environment_name(name)
            .map_err(|msg| IpcError::new(ErrorCode::InvalidArgument, msg))?;
    }
    let current = Arc::clone(&state.current);
    blocking(move || {
        let (root, global_vars, env_file) = {
            let guard = lock(&current)?;
            let ws = guard
                .as_ref()
                .ok_or_else(|| IpcError::new(ErrorCode::NoOpenWorkspace, "no workspace is open"))?;
            let root = ws.workspace_root().clone();
            let global = ws
                .workspace()
                .map(|w| w.variables.clone())
                .unwrap_or_default();
            let env_file = match &env_name {
                Some(name) => match ws.read_environment(name) {
                    Ok(ef) => Some(ef),
                    Err(noj_store::StoreError::Io { source, .. })
                        if source.kind() == std::io::ErrorKind::NotFound =>
                    {
                        None
                    }
                    Err(e) => return Err(e.into()),
                },
                None => None,
            };
            (root, global, env_file)
        };

        let mut scope = ApiVarScope {
            global: global_vars,
            collection: collection_vars,
            folders: folder_vars
                .into_iter()
                .enumerate()
                .map(|(i, vars)| (format!("folder_{}", i + 1), vars))
                .collect(),
            ..Default::default()
        };

        if let Some(name) = &env_name {
            let conn = open_workspace_db(&root)?;
            scope.env_current = ApiEnvCurrentStore::get_all(&conn, name)?;
        }
        if let Some(ef) = env_file {
            scope.env_initial = ef.variables;
            for secret_name in ef.secrets {
                scope.env_secrets.insert(secret_name, String::new());
            }
        }

        let entries = compute_effective_variables(&scope);
        Ok(entries
            .into_iter()
            .map(|e| EffectiveVarDto {
                name: e.name,
                value_masked: e.value_masked,
                origin: format_var_origin(e.origin),
                is_secret: e.is_secret,
            })
            .collect())
    })
    .await
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn secret_input_validation_accepts_valid_and_rejects_invalid() {
        assert!(validate_secret_inputs("staging", "API_TOKEN_1").is_ok());
        assert!(validate_secret_inputs("default", "_secret").is_ok());
        assert!(validate_secret_inputs("", "API_TOKEN").is_err());
        assert!(validate_secret_inputs("../prod", "API_TOKEN").is_err());
        assert!(validate_secret_inputs("staging", "1bad").is_err());
        assert!(validate_secret_inputs("staging", "bad-name").is_err());
    }

    #[test]
    fn window_labels_are_unique_and_prefixed() {
        let a = next_window_label();
        let b = next_window_label();
        assert!(a.starts_with("ws-"));
        assert!(b.starts_with("ws-"));
        assert_ne!(a, b);
    }

    #[test]
    fn window_url_path_encodes_workspace_query() {
        assert_eq!(build_window_url_path(None), "index.html");
        assert_eq!(build_window_url_path(Some("   ")), "index.html");
        assert_eq!(
            build_window_url_path(Some("C:\\my ws\\a&b=1")),
            "index.html?workspace=C%3A%5Cmy%20ws%5Ca%26b%3D1"
        );
    }

    #[test]
    fn implicit_headers_preview_maps_overrides_and_suppress() {
        let mut overrides = BTreeMap::new();
        overrides.insert("User-Agent".into(), "CustomBot/1.0".into());
        overrides.insert("Accept-Encoding".into(), "suppress".into());

        let headers = resolve_implicit_headers_dto(
            "api.example.com",
            Some(42),
            &[("Accept".into(), "application/json".into())],
            overrides,
        );

        let ua = headers.iter().find(|h| h.name == "User-Agent").unwrap();
        assert_eq!(ua.value, "CustomBot/1.0");
        assert_eq!(ua.action, "override");

        assert!(headers.iter().all(|h| h.name != "Accept-Encoding"));

        let accept = headers.iter().find(|h| h.name == "Accept").unwrap();
        assert!(accept.overridden_by_user);

        let cl = headers.iter().find(|h| h.name == "Content-Length").unwrap();
        assert_eq!(cl.value, "42");
    }

    #[test]
    fn clamp_zoom_factor_bounds_and_sanitizes_non_finite() {
        assert!((clamp_zoom_factor(0.1) - 0.5).abs() < f64::EPSILON);
        assert!((clamp_zoom_factor(3.5) - 2.0).abs() < f64::EPSILON);
        assert!((clamp_zoom_factor(1.25) - 1.25).abs() < f64::EPSILON);
        assert!((clamp_zoom_factor(f64::NAN) - 1.0).abs() < f64::EPSILON);
    }
}
