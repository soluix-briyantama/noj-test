//! API workbench, module gating, and host bridge IPC commands (E18-S01-T03, E18-S04-T02).
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use noj_core::api::json_cst::{CstPatchOp, JsonCstError, JsonCstPatchError};
use noj_core::api::vars::{ApiVarScope, VarOrigin};
use noj_core::api::{
    resolve_implicit_headers, EngineRequest, HttpVersionPref, ImplicitHeaderAction,
};
use noj_core::{
    validate_environment_name, validate_secret_name, ActiveModules, ErrorCode, Secret, WorkspaceId,
};
use noj_engine::api::environments::compute_effective_variables;
use noj_engine::api::vfe::{
    normalize_lenient_json_for_vfe, parse_json_for_vfe, patch_json_for_vfe, search_json_for_vfe,
};
use noj_engine::api::{ApiSendEvent, ApiSendPipeline};
use noj_store::{
    open_workspace_db, ApiCollectionIndex, ApiEnvCurrentStore, ApiFolderIndex, ApiHistoryEntry,
    ApiHistoryStore, ApiRequestMeta, ApiWorkspaceIndex, ApiWorkspaceRepo, HistorySearchQuery,
    ResponseSpool, WorkspaceRoot,
};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;
use tokio_util::sync::CancellationToken;

use crate::dto::{
    ApiCollectionIndexDto, ApiFolderIndexDto, ApiRequestMetaDto, ApiSendEventDto,
    ApiSendRequestDto, ApiWorkspaceIndexDto, AppLogEntryDto, EffectiveVarDto, FileFilterDto,
    HistoryEntryDto, HistorySearchDto, ImplicitHeaderDto, IpcError, JsonCstParseDto,
    JsonCstPatchDto, JsonCstSearchDto, JsonLenientNormalizeDto, ModulesStateDto, PurgeSummaryDto,
    SpoolPageDto, WindowInfoDto,
};
use crate::logging::AppLogRing;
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

/// Pure-Rust FIPS 180-4 SHA-256 digest (avoids adding crate dependencies).
fn sha256_digest(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a_2f98,
        0x7137_4491,
        0xb5c0_fbcf,
        0xe9b5_dba5,
        0x3956_c25b,
        0x59f1_11f1,
        0x923f_82a4,
        0xab1c_5ed5,
        0xd807_aa98,
        0x1283_5b01,
        0x2431_85be,
        0x550c_7dc3,
        0x72be_5d74,
        0x80de_b1fe,
        0x9bdc_06a7,
        0xc19b_f174,
        0xe49b_69c1,
        0xefbe_4786,
        0x0fc1_9dc6,
        0x240c_a1cc,
        0x2de9_2c6f,
        0x4a74_84aa,
        0x5cb0_a9dc,
        0x76f9_88da,
        0x983e_5152,
        0xa831_c66d,
        0xb003_27c8,
        0xbf59_7fc7,
        0xc6e0_0bf3,
        0xd5a7_9147,
        0x06ca_6351,
        0x1429_2967,
        0x27b7_0a85,
        0x2e1b_2138,
        0x4d2c_6dfc,
        0x5338_0d13,
        0x650a_7354,
        0x766a_0abb,
        0x81c2_c92e,
        0x9272_2c85,
        0xa2bf_e8a1,
        0xa81a_664b,
        0xc24b_8b70,
        0xc76c_51a3,
        0xd192_e819,
        0xd699_0624,
        0xf40e_3585,
        0x106a_a070,
        0x19a4_c116,
        0x1e37_6c08,
        0x2748_774c,
        0x34b0_bcb5,
        0x391c_0cb3,
        0x4ed8_aa4a,
        0x5b9c_ca4f,
        0x682e_6ff3,
        0x748f_82ee,
        0x78a5_636f,
        0x84c8_7814,
        0x8cc7_0208,
        0x90be_fffa,
        0xa450_6ceb,
        0xbef9_a3f7,
        0xc671_78f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09_e667,
        0xbb67_ae85,
        0x3c6e_f372,
        0xa54f_f53a,
        0x510e_527f,
        0x9b05_688c,
        0x1f83_d9ab,
        0x5be0_cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = Vec::with_capacity((data.len() + 9 + 63) & !63);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while (msg.len() + 8) % 64 != 0 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (i, &word) in chunk.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(word);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        let delta = [a, b, c, d, e, f, g, hh];
        for (acc, d_val) in h.iter_mut().zip(delta) {
            *acc = acc.wrapping_add(d_val);
        }
    }

    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..(i + 1) * 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn clamp_autoclear_secs(clear_after_secs: Option<u32>) -> u32 {
    clear_after_secs.unwrap_or(30).clamp(5, 300)
}

fn should_clear_clipboard(expected_digest: &[u8; 32], current_clipboard: &str) -> bool {
    sha256_digest(current_clipboard.as_bytes()) == *expected_digest
}

/// Copies a secret value to the OS clipboard and schedules an auto-clear after
/// `clear_after_secs` (clamped to `5..=300`, default `30`), clearing ONLY if the
/// clipboard's SHA-256 digest still matches the copied secret (#666).
#[tauri::command]
pub async fn api_copy_secret_with_autoclear(
    secret_value: String,
    clear_after_secs: Option<u32>,
) -> Result<u32, IpcError> {
    let secs = clamp_autoclear_secs(clear_after_secs);
    let expected_digest = sha256_digest(secret_value.as_bytes());
    blocking(move || write_clipboard_os(&secret_value)).await?;

    tauri::async_runtime::spawn(async move {
        let _ = tauri::async_runtime::spawn_blocking(move || {
            std::thread::sleep(std::time::Duration::from_secs(u64::from(secs)));
            if let Ok(current) = read_clipboard_os() {
                if should_clear_clipboard(&expected_digest, &current) {
                    let _ = write_clipboard_os("");
                }
            }
        })
        .await;
    });

    Ok(secs)
}

fn read_clipboard_os() -> Result<String, IpcError> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let output = Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "Get-Clipboard -Raw",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| IpcError::new(ErrorCode::Io, format!("clipboard read failed: {e}")))?;
        if !output.status.success() {
            return Err(IpcError::new(
                ErrorCode::Io,
                format!("Get-Clipboard exited with status {}", output.status),
            ));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    #[cfg(target_os = "macos")]
    {
        let output = Command::new("pbpaste")
            .output()
            .map_err(|e| IpcError::new(ErrorCode::Io, format!("pbpaste failed: {e}")))?;
        if !output.status.success() {
            return Err(IpcError::new(
                ErrorCode::Io,
                format!("pbpaste exited with status {}", output.status),
            ));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        for (bin, args) in [
            ("wl-paste", &["--no-newline"][..]),
            ("xclip", &["-selection", "clipboard", "-o"][..]),
        ] {
            if let Ok(output) = Command::new(bin).args(args).output() {
                if output.status.success() {
                    return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
                }
            }
        }
        Err(IpcError::new(
            ErrorCode::Io,
            "no clipboard read utility (wl-paste/xclip) available",
        ))
    }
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
        verification_json: e.verification_json,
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

#[tauri::command]
pub async fn app_logs_read(
    state: State<'_, AppState>,
    limit: Option<u32>,
) -> Result<Vec<AppLogEntryDto>, IpcError> {
    let logs = Arc::clone(&state.app_logs);
    blocking(move || logs.read_recent(limit)).await
}

#[tauri::command]
pub async fn app_logs_clear(state: State<'_, AppState>) -> Result<(), IpcError> {
    let logs = Arc::clone(&state.app_logs);
    blocking(move || logs.clear()).await
}

fn replace_secret_with_placeholder(
    source_text: &str,
    secret_value: &str,
    secret_name: &str,
) -> Result<String, IpcError> {
    if secret_value.is_empty() {
        return Err(IpcError::new(
            ErrorCode::InvalidArgument,
            "secret value must not be empty",
        ));
    }
    let placeholder = format!("{{{{{secret_name}}}}}");
    Ok(source_text.replace(secret_value, &placeholder))
}

#[tauri::command]
pub async fn api_secret_mark_from_finding(
    state: State<'_, AppState>,
    env: String,
    secret_name: String,
    secret_value: String,
    source_text: String,
) -> Result<String, IpcError> {
    let current = Arc::clone(&state.current);
    let secrets = Arc::clone(&state.secrets);
    blocking(move || {
        validate_secret_inputs(&env, &secret_name)?;
        let replaced = replace_secret_with_placeholder(&source_text, &secret_value, &secret_name)?;
        let secret = Secret::new(secret_value).map_err(noj_store::StoreError::from)?;
        let ws_id = current_workspace_id(&current)?;
        secrets
            .set(&ws_id, &env, &secret_name, &secret)
            .map_err(noj_store::StoreError::from)?;
        drop(secret);
        Ok(replaced)
    })
    .await
}

fn shortcuts_file_path(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join("shortcuts.json")
}

fn validate_and_normalize_shortcuts(
    bindings: BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>, IpcError> {
    let mut normalized = BTreeMap::new();
    let mut seen_chords: HashMap<String, String> = HashMap::with_capacity(bindings.len());

    for (raw_action, raw_chord) in bindings {
        let action = raw_action.trim();
        let chord = raw_chord.trim();
        if action.is_empty() {
            return Err(IpcError::new(
                ErrorCode::InvalidArgument,
                "shortcut action id must not be empty",
            ));
        }
        if chord.is_empty() {
            return Err(IpcError::new(
                ErrorCode::InvalidArgument,
                format!("shortcut binding for action '{action}' must not be empty"),
            ));
        }
        let key = chord.to_ascii_lowercase();
        if let Some(existing_action) = seen_chords.insert(key, action.to_owned()) {
            return Err(IpcError::new(
                ErrorCode::InvalidArgument,
                format!(
                    "duplicate shortcut binding '{chord}' for actions '{existing_action}' and '{action}'"
                ),
            ));
        }
        normalized.insert(action.to_owned(), chord.to_owned());
    }
    Ok(normalized)
}

fn read_shortcuts_file(path: &Path) -> Result<BTreeMap<String, String>, IpcError> {
    match fs::read_to_string(path) {
        Ok(raw) => serde_json::from_str::<BTreeMap<String, String>>(&raw).map_err(|e| {
            IpcError::new(
                ErrorCode::InvalidArgument,
                format!("invalid shortcuts.json: {e}"),
            )
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
        Err(e) => Err(IpcError::new(
            ErrorCode::Io,
            format!("failed to read shortcuts: {e}"),
        )),
    }
}

fn write_shortcuts_file(
    path: &Path,
    bindings: BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>, IpcError> {
    let normalized = validate_and_normalize_shortcuts(bindings)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| {
            IpcError::new(
                ErrorCode::Io,
                format!("failed to create shortcuts directory: {e}"),
            )
        })?;
    }
    let json = serde_json::to_string_pretty(&normalized).map_err(|e| {
        IpcError::new(
            ErrorCode::Internal,
            format!("failed to serialize shortcuts: {e}"),
        )
    })?;
    fs::write(path, json)
        .map_err(|e| IpcError::new(ErrorCode::Io, format!("failed to write shortcuts: {e}")))?;
    Ok(normalized)
}

#[tauri::command]
pub async fn app_shortcuts_get(
    state: State<'_, AppState>,
) -> Result<BTreeMap<String, String>, IpcError> {
    let path = shortcuts_file_path(&state.app_data_dir);
    blocking(move || read_shortcuts_file(&path)).await
}

#[tauri::command]
pub async fn app_shortcuts_set(
    state: State<'_, AppState>,
    bindings: BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>, IpcError> {
    let path = shortcuts_file_path(&state.app_data_dir);
    blocking(move || write_shortcuts_file(&path, bindings)).await
}

fn remove_file_counted(path: &Path) -> Result<(u32, u64), IpcError> {
    let meta = match fs::metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok((0, 0)),
        Err(e) => {
            return Err(IpcError::new(
                ErrorCode::Io,
                format!("failed to stat {}: {e}", path.display()),
            ));
        }
    };
    if !meta.is_file() {
        return Ok((0, 0));
    }
    let size = meta.len();
    match fs::remove_file(path) {
        Ok(()) => Ok((1, size)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok((0, 0)),
        Err(e) => Err(IpcError::new(
            ErrorCode::Io,
            format!("failed to remove {}: {e}", path.display()),
        )),
    }
}

fn remove_dir_files_counted(dir: &Path) -> Result<(u32, u64), IpcError> {
    let entries = match fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok((0, 0)),
        Err(e) => {
            return Err(IpcError::new(
                ErrorCode::Io,
                format!("failed to read dir {}: {e}", dir.display()),
            ));
        }
    };
    let mut files = 0u32;
    let mut bytes = 0u64;
    for entry in entries {
        let entry = entry.map_err(|e| {
            IpcError::new(
                ErrorCode::Io,
                format!("failed to read dir entry in {}: {e}", dir.display()),
            )
        })?;
        let (f, b) = remove_file_counted(&entry.path())?;
        files = files.saturating_add(f);
        bytes = bytes.saturating_add(b);
    }
    Ok((files, bytes))
}

fn purge_local_data_at(
    app_data_dir: &Path,
    app_logs: &AppLogRing,
    response_spool: &ResponseSpool,
    confirm_phrase: &str,
) -> Result<PurgeSummaryDto, IpcError> {
    if confirm_phrase != "DELETE" {
        return Err(IpcError::new(
            ErrorCode::InvalidArgument,
            "confirmation phrase must be exactly \"DELETE\"",
        ));
    }

    let mut removed_files = 0u32;
    let mut removed_bytes = 0u64;

    if let Some(logs_dir) = app_logs.path().parent() {
        let (f, b) = remove_dir_files_counted(logs_dir)?;
        removed_files = removed_files.saturating_add(f);
        removed_bytes = removed_bytes.saturating_add(b);
    }
    app_logs.clear()?;

    let (f, b) = remove_file_counted(&shortcuts_file_path(app_data_dir))?;
    removed_files = removed_files.saturating_add(f);
    removed_bytes = removed_bytes.saturating_add(b);

    let (f, b) = remove_dir_files_counted(response_spool.spool_dir())?;
    removed_files = removed_files.saturating_add(f);
    removed_bytes = removed_bytes.saturating_add(b);
    response_spool.cleanup_all().map_err(IpcError::from)?;

    Ok(PurgeSummaryDto {
        removed_files,
        removed_bytes,
    })
}

#[tauri::command]
pub async fn app_purge_local_data(
    state: State<'_, AppState>,
    confirm_phrase: String,
) -> Result<PurgeSummaryDto, IpcError> {
    let app_data_dir = state.app_data_dir.clone();
    let app_logs = Arc::clone(&state.app_logs);
    let response_spool = Arc::clone(&state.response_spool);
    blocking(move || {
        purge_local_data_at(&app_data_dir, &app_logs, &response_spool, &confirm_phrase)
    })
    .await
}

fn map_cst_error(err: JsonCstError) -> IpcError {
    IpcError {
        code: ErrorCode::InvalidArgument,
        message: err.to_string(),
        details: Some(serde_json::json!({
            "offset": err.offset,
            "line": err.line,
            "column": err.column,
            "message": err.message,
        })),
    }
}

fn map_cst_patch_error(err: JsonCstPatchError) -> IpcError {
    match err {
        JsonCstPatchError::Parse(e) => map_cst_error(e),
        JsonCstPatchError::LossyTypeChange { ref reason } => IpcError {
            code: ErrorCode::InvalidArgument,
            message: err.to_string(),
            details: Some(serde_json::json!({
                "kind": "lossyTypeChange",
                "reason": reason,
            })),
        },
        other => IpcError::new(ErrorCode::InvalidArgument, other.to_string()),
    }
}

#[tauri::command]
pub async fn api_json_cst_parse(
    input: String,
    depth_limit: Option<u32>,
) -> Result<JsonCstParseDto, IpcError> {
    blocking(move || {
        let parsed =
            parse_json_for_vfe(&input, depth_limit.map(|d| d as usize)).map_err(map_cst_error)?;
        Ok(JsonCstParseDto {
            root: parsed.root,
            duplicate_paths: parsed.duplicate_paths,
        })
    })
    .await
}

#[tauri::command]
pub async fn api_json_cst_patch(
    source: String,
    op: CstPatchOp,
) -> Result<JsonCstPatchDto, IpcError> {
    blocking(move || {
        let outcome = patch_json_for_vfe(&source, &op).map_err(map_cst_patch_error)?;
        Ok(JsonCstPatchDto {
            source: outcome.source,
            duplicate_paths: outcome.duplicate_paths,
        })
    })
    .await
}

#[tauri::command]
pub async fn api_json_cst_search(
    input: String,
    query: String,
) -> Result<JsonCstSearchDto, IpcError> {
    blocking(move || {
        let matches = search_json_for_vfe(&input, &query).map_err(map_cst_error)?;
        Ok(JsonCstSearchDto { matches })
    })
    .await
}

#[tauri::command]
pub async fn api_json_lenient_normalize(
    input: String,
) -> Result<JsonLenientNormalizeDto, IpcError> {
    blocking(move || {
        let res = normalize_lenient_json_for_vfe(&input).map_err(map_cst_error)?;
        Ok(JsonLenientNormalizeDto {
            normalized: res.normalized,
            stripped_comments: res.stripped_comments,
            stripped_trailing_commas: res.stripped_trailing_commas,
        })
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

    #[test]
    fn sha256_digest_matches_fips_vectors() {
        let hex =
            |bytes: [u8; 32]| -> String { bytes.iter().map(|b| format!("{b:02x}")).collect() };
        assert_eq!(
            hex(sha256_digest(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hex(sha256_digest(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn autoclear_clamps_timeout_and_compares_digest() {
        assert_eq!(clamp_autoclear_secs(None), 30);
        assert_eq!(clamp_autoclear_secs(Some(1)), 5);
        assert_eq!(clamp_autoclear_secs(Some(600)), 300);
        assert_eq!(clamp_autoclear_secs(Some(45)), 45);

        let digest = sha256_digest(b"tok_live_secret_123");
        assert!(should_clear_clipboard(&digest, "tok_live_secret_123"));
        assert!(!should_clear_clipboard(
            &digest,
            "user_copied_something_else"
        ));
    }

    #[test]
    fn mark_from_finding_replaces_secret_occurrences_and_rejects_empty() {
        let src = "Authorization: Bearer tok_secret_999\nX-Backup: tok_secret_999";
        let replaced = replace_secret_with_placeholder(src, "tok_secret_999", "API_TOKEN").unwrap();
        assert_eq!(
            replaced,
            "Authorization: Bearer {{API_TOKEN}}\nX-Backup: {{API_TOKEN}}"
        );
        assert!(replace_secret_with_placeholder(src, "", "API_TOKEN").is_err());
    }

    #[test]
    fn shortcuts_rejects_duplicate_bindings_and_persists_valid() {
        let mut dup = BTreeMap::new();
        dup.insert("send_request".into(), "Ctrl+Enter".into());
        dup.insert("save_request".into(), "ctrl+enter".into());
        let err = validate_and_normalize_shortcuts(dup).unwrap_err();
        assert_eq!(err.code, ErrorCode::InvalidArgument);

        let uniq = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("noj_shortcuts_test_{uniq}"));
        let path = shortcuts_file_path(&dir);

        assert!(read_shortcuts_file(&path).unwrap().is_empty());

        let mut valid = BTreeMap::new();
        valid.insert("send_request".into(), " Ctrl+Enter ".into());
        valid.insert("save_request".into(), "Ctrl+S".into());
        let written = write_shortcuts_file(&path, valid).unwrap();
        assert_eq!(
            written.get("send_request").map(String::as_str),
            Some("Ctrl+Enter")
        );
        assert_eq!(read_shortcuts_file(&path).unwrap(), written);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn purge_local_data_requires_exact_delete_phrase_and_wipes_targets() {
        let uniq = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("noj_purge_test_{uniq}"));
        let logs = AppLogRing::new(&dir);
        let spool = ResponseSpool::with_threshold(&dir, 4);

        logs.append("info", "test", "hello world").unwrap();
        let mut bindings = BTreeMap::new();
        bindings.insert("send".into(), "Ctrl+Enter".into());
        write_shortcuts_file(&shortcuts_file_path(&dir), bindings).unwrap();
        let mut writer = spool.begin_write("ex-1").unwrap();
        writer.write_chunk(b"0123456789").unwrap();
        let _ = writer.finish().unwrap();

        assert!(purge_local_data_at(&dir, &logs, &spool, "delete").is_err());
        assert!(purge_local_data_at(&dir, &logs, &spool, "").is_err());
        assert!(purge_local_data_at(&dir, &logs, &spool, "DELETE ").is_err());

        let summary = purge_local_data_at(&dir, &logs, &spool, "DELETE").unwrap();
        assert_eq!(summary.removed_files, 3);
        assert!(summary.removed_bytes > 0);
        assert!(logs.read_recent(None).unwrap().is_empty());
        assert!(read_shortcuts_file(&shortcuts_file_path(&dir))
            .unwrap()
            .is_empty());
        assert!(!spool.spool_dir().join("ex-1.bin").exists());

        let _ = fs::remove_dir_all(&dir);
    }
}
