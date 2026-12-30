//! Process-wide state managed by Tauri.
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use tokio_util::sync::CancellationToken;

use crate::dto::IpcError;
use crate::logging::AppLogRing;
use noj_core::{ActiveModules, ErrorCode, SecretStore, WorkspaceId};
use noj_driver::port::BrowserDriver;
use noj_engine::{RecorderHandle, RunHandle};
use noj_http::port::HttpEngine;
use noj_store::{
    AppSettingsStore, Deps, OpenWorkspace, RecentWorkspaces, ResponseSpool, WorkspaceRoot,
    WorkspaceTrustStore,
};

#[derive(Clone)]
pub struct AppState {
    pub current: Arc<Mutex<Option<OpenWorkspace>>>,
    pub recent: Arc<RecentWorkspaces>,
    pub settings: Arc<AppSettingsStore>,
    pub trust: Arc<WorkspaceTrustStore>,
    pub secrets: Arc<dyn SecretStore>,
    /// The update the user confirmed, waiting to be installed.
    pub pending_update: Arc<Mutex<Option<tauri_plugin_updater::Update>>>,
    pub deps: Deps,
    /// Serializes open/create/close so build+install is atomic between them.
    pub op_lock: Arc<Mutex<()>>,
    /// The single active run, if any.
    pub run: RunSlot,
    /// The single active recorder session, if any (E05-S04).
    pub recorder: Arc<Mutex<Option<ActiveRecorder>>>,
    /// Outbound HTTP engine port for the API workbench (E18-S01-T03).
    pub http: Arc<dyn HttpEngine>,
    /// Installed modules resolved from `<exe_dir>/modules.json` (defaults to both enabled).
    pub installed_modules: ActiveModules,
    /// Optional user override for active modules (at least one module must remain enabled).
    pub modules_override: Arc<Mutex<Option<ActiveModules>>>,
    /// In-flight API send cancellation tokens keyed by `send_id`.
    pub api_sends: Arc<Mutex<HashMap<String, CancellationToken>>>,
    /// In-flight signature variant probe cancellation tokens keyed by `probe_id`.
    pub signature_probes: Arc<Mutex<HashMap<String, CancellationToken>>>,
    /// >5 MiB response body disk spool for paginated reads and streaming save.
    pub response_spool: Arc<ResponseSpool>,
    /// Application data directory (`app.path().app_data_dir()`).
    pub app_data_dir: PathBuf,
    /// Bounded local redacted app/crash log ring file (`<app_data_dir>/logs/app.log`).
    pub app_logs: Arc<AppLogRing>,
}

/// Reads `<exe_dir>/modules.json` if present and valid; otherwise defaults to both modules enabled.
pub fn load_installed_modules() -> ActiveModules {
    let Ok(exe) = std::env::current_exe() else {
        return ActiveModules::default();
    };
    let Some(dir) = exe.parent() else {
        return ActiveModules::default();
    };
    let Ok(bytes) = std::fs::read(dir.join("modules.json")) else {
        return ActiveModules::default();
    };
    match serde_json::from_slice::<ActiveModules>(&bytes) {
        Ok(m) if m.is_valid() => m,
        _ => ActiveModules::default(),
    }
}

pub struct ActiveRecorder {
    pub handle: RecorderHandle,
}

pub struct ActiveRun {
    pub id: String,
    /// `None` while the run is still connecting to the browser.
    pub handle: Option<RunHandle>,
    pub driver: Option<Arc<dyn BrowserDriver>>,
    /// A stop arrived before the handle existed; `set_handle` applies it.
    pub stop_requested: bool,
    /// Cancelled by a stop; suite runs, which have no single handle, watch it.
    pub cancel: CancellationToken,
}

pub type RunSlot = Arc<Mutex<Option<ActiveRun>>>;

/// Owns the run slot for one run id; frees it on drop, only if the id still matches.
pub struct RunClaim {
    slot: RunSlot,
    id: String,
    cancel: CancellationToken,
}

impl RunClaim {
    /// Claims an empty slot (in the starting state); `None` when occupied or poisoned.
    pub fn try_claim(slot: &RunSlot, id: &str) -> Option<Self> {
        let mut g = slot.lock().ok()?;
        if g.is_some() {
            return None;
        }
        let cancel = CancellationToken::new();
        *g = Some(ActiveRun {
            id: id.to_owned(),
            handle: None,
            driver: None,
            stop_requested: false,
            cancel: cancel.clone(),
        });
        Some(Self {
            slot: Arc::clone(slot),
            id: id.to_owned(),
            cancel,
        })
    }

    pub fn cancel_token(&self) -> CancellationToken {
        self.cancel.clone()
    }

    /// Makes the run reachable by `run_control`, `try_step`, `locator_test`, and workspace close.
    pub fn set_handle(&self, handle: RunHandle, driver: Arc<dyn BrowserDriver>) {
        if let Ok(mut g) = self.slot.lock() {
            if let Some(r) = g.as_mut().filter(|r| r.id == self.id) {
                if r.stop_requested {
                    handle.stop();
                }
                r.handle = Some(handle);
                r.driver = Some(driver);
            }
        }
    }
}

impl Drop for RunClaim {
    fn drop(&mut self) {
        if let Ok(mut g) = self.slot.lock() {
            if g.as_ref().is_some_and(|r| r.id == self.id) {
                *g = None;
            }
        }
    }
}

/// Asks the active run to stop; while it is still connecting the stop is remembered and applied
/// as soon as its handle exists. A poisoned lock means no run can be reached.
pub fn request_stop(slot: &RunSlot) {
    if let Ok(mut g) = slot.lock() {
        if let Some(r) = g.as_mut() {
            r.cancel.cancel();
            match &r.handle {
                Some(h) => h.stop(),
                None => r.stop_requested = true,
            }
        }
    }
}

pub(crate) async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, IpcError> + Send + 'static,
) -> Result<T, IpcError> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| IpcError::new(ErrorCode::Internal, e.to_string()))?
}

pub(crate) fn lock<T>(m: &Mutex<T>) -> Result<MutexGuard<'_, T>, IpcError> {
    m.lock()
        .map_err(|_| IpcError::new(ErrorCode::Internal, "state lock poisoned"))
}

pub(crate) fn current_workspace_root(
    current: &Mutex<Option<OpenWorkspace>>,
) -> Result<WorkspaceRoot, IpcError> {
    let guard = lock(current)?;
    let ws = guard
        .as_ref()
        .ok_or_else(|| IpcError::new(ErrorCode::NoOpenWorkspace, "no workspace is open"))?;
    Ok(ws.workspace_root().clone())
}

pub(crate) fn current_workspace_id(
    current: &Mutex<Option<OpenWorkspace>>,
) -> Result<WorkspaceId, IpcError> {
    let guard = lock(current)?;
    let ws = guard
        .as_ref()
        .ok_or_else(|| IpcError::new(ErrorCode::NoOpenWorkspace, "no workspace is open"))?;
    ws.info()
        .id
        .ok_or_else(|| IpcError::new(ErrorCode::InvalidArgument, "workspace has no id"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot() -> RunSlot {
        Arc::new(Mutex::new(None))
    }

    #[test]
    fn second_claim_fails_until_first_drops() {
        let s = slot();
        let a = RunClaim::try_claim(&s, "a").unwrap();
        assert!(RunClaim::try_claim(&s, "b").is_none());
        drop(a);
        assert!(s.lock().unwrap().is_none());
        assert!(RunClaim::try_claim(&s, "b").is_some());
    }

    #[test]
    fn stop_before_the_handle_exists_is_remembered() {
        let s = slot();
        let _a = RunClaim::try_claim(&s, "a").unwrap();
        request_stop(&s);
        assert!(s.lock().unwrap().as_ref().unwrap().stop_requested);
        assert!(
            _a.cancel_token().is_cancelled(),
            "suite runs watch the token"
        );
        request_stop(&slot()); // empty slot: no-op
    }

    #[test]
    fn drop_clears_only_a_matching_id() {
        let s = slot();
        let a = RunClaim::try_claim(&s, "a").unwrap();
        *s.lock().unwrap() = Some(ActiveRun {
            id: "other".into(),
            handle: None,
            driver: None,
            stop_requested: false,
            cancel: CancellationToken::new(),
        });
        drop(a);
        assert_eq!(s.lock().unwrap().as_ref().unwrap().id, "other");
    }
}
