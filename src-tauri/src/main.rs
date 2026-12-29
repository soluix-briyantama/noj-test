//! noj-test desktop shell. Wiring only; behavior lives in the inner crates.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[path = "commands/api.rs"]
mod api_commands;
#[cfg(test)]
mod command_names;
mod commands;
mod dto;
mod logging;
#[path = "commands/signature.rs"]
mod signature_commands;
mod state;
mod update;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use noj_store::{
    AppSettingsStore, Deps, KeyringSecretStore, RecentWorkspaces, ResponseSpool, StdFileSystem,
    SystemClock, WorkspaceTrustStore,
};
use tauri::Manager;

/// Allows ONLY local app-origin URLs in Tauri WebViews; blocks external remote origins
/// and dangerous schemes (`javascript:`, `data:`, `file:`, etc.) (#692).
pub(crate) fn is_allowed_webview_url(url: &str) -> bool {
    if url == "about:blank" {
        return true;
    }

    let Some((scheme, rest)) = url.split_once("://") else {
        return false;
    };
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    if authority.is_empty() || authority.contains('@') {
        return false;
    }

    let scheme_lower = scheme.to_ascii_lowercase();
    let authority_lower = authority.to_ascii_lowercase();
    match scheme_lower.as_str() {
        "tauri" => authority_lower == "localhost",
        "https" => authority_lower == "tauri.localhost",
        "http" => {
            if authority_lower == "tauri.localhost"
                || authority_lower == "localhost"
                || authority_lower == "127.0.0.1"
            {
                return true;
            }
            if let Some((host, port)) = authority_lower.rsplit_once(':') {
                (host == "localhost" || host == "127.0.0.1")
                    && !port.is_empty()
                    && port.bytes().all(|b| b.is_ascii_digit())
            } else {
                false
            }
        }
        _ => false,
    }
}

fn main() {
    let nav_guard = tauri::plugin::Builder::<tauri::Wry, ()>::new("navigation-guard")
        .on_navigation(|_window, url| is_allowed_webview_url(url.as_str()))
        .build();

    let result = tauri::Builder::default()
        .plugin(nav_guard)
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let fs = Arc::new(StdFileSystem);
            let clock = Arc::new(SystemClock);
            let dir = app.path().app_data_dir()?;
            let app_logs = Arc::new(logging::AppLogRing::new(&dir));
            let panic_logs = Arc::clone(&app_logs);
            let prev_hook = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |info| {
                let _ = panic_logs.append("error", "panic", &info.to_string());
                prev_hook(info);
            }));
            app.manage(state::AppState {
                current: Arc::new(Mutex::new(None)),
                recent: Arc::new(RecentWorkspaces::new(fs.clone(), clock.clone(), &dir)),
                settings: Arc::new(AppSettingsStore::new(fs.clone(), &dir)),
                trust: Arc::new(WorkspaceTrustStore::new(fs.clone(), &dir)),
                secrets: Arc::new(KeyringSecretStore::new()),
                pending_update: Arc::new(Mutex::new(None)),
                deps: Deps { fs, clock },
                op_lock: Arc::new(Mutex::new(())),
                run: Arc::new(Mutex::new(None)),
                recorder: Arc::new(Mutex::new(None)),
                http: noj_http::default_engine(),
                installed_modules: state::load_installed_modules(),
                modules_override: Arc::new(Mutex::new(None)),
                api_sends: Arc::new(Mutex::new(HashMap::new())),
                signature_probes: Arc::new(Mutex::new(HashMap::new())),
                response_spool: Arc::new(ResponseSpool::new(&dir)),
                app_data_dir: dir,
                app_logs,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::workspace_pick_folder,
            commands::workspace_create,
            commands::workspace_open,
            commands::workspace_recent,
            commands::workspace_close,
            commands::file_reload,
            commands::file_keep_edits,
            commands::test_list,
            commands::test_create,
            commands::test_read,
            commands::test_apply_edit,
            commands::test_save,
            commands::test_validate,
            commands::test_reload,
            commands::test_keep_edits,
            commands::run_start,
            commands::run_control,
            commands::browser_detect,
            commands::profile_list,
            commands::profile_save,
            commands::run_get,
            commands::history_list,
            commands::run_delete,
            commands::secret_list,
            commands::secret_set,
            commands::secret_bind,
            commands::secret_delete,
            commands::element_list,
            commands::element_save,
            commands::element_delete,
            commands::element_usage,
            commands::locator_test,
            commands::try_step,
            commands::run_replace_and_resume,
            commands::picker_start,
            commands::picker_stop,
            commands::record_start,
            commands::record_control,
            commands::draft_list,
            commands::draft_commit,
            commands::draft_discard,
            update::app_settings_get,
            update::app_settings_set_update_check,
            update::update_check,
            update::update_install,
            commands::env_list,
            commands::env_save,
            commands::env_delete,
            commands::report_export,
            commands::retention_prune,
            commands::ffmpeg_detect,
            commands::suite_list,
            commands::suite_save,
            commands::suite_delete,
            commands::suite_run_start,
            commands::baseline_accept,
            commands::heal_list_proposals,
            commands::heal_accept_promotion,
            commands::locator_health_list,
            commands::import_preview_side,
            commands::import_preview_katalon,
            commands::import_preview_katalon_folder,
            commands::import_commit_katalon_folder,
            commands::import_preview_selenium_code,
            commands::import_commit,
            commands::export_katalon_project,
            commands::export_side_file,
            commands::export_snippet,
            commands::workspace_export_zip,
            commands::workspace_preview_zip,
            commands::workspace_import_zip,
            commands::workspace_trust_status,
            commands::workspace_trust_accept,
            api_commands::app_modules_get,
            api_commands::app_modules_set,
            api_commands::api_send_start,
            api_commands::api_send_cancel,
            api_commands::host_pick_file,
            api_commands::host_save_file,
            api_commands::host_clipboard_write,
            api_commands::host_reveal_in_folder,
            api_commands::api_secret_list_names,
            api_commands::api_secret_set,
            api_commands::api_secret_delete,
            api_commands::api_secret_has,
            api_commands::workspace_open_new_window,
            api_commands::workspace_list_windows,
            api_commands::api_response_read_page,
            api_commands::api_response_save_to_file,
            api_commands::api_implicit_headers_preview,
            api_commands::window_set_zoom,
            api_commands::api_collection_list,
            api_commands::api_history_search,
            api_commands::api_history_pin,
            api_commands::api_history_delete,
            api_commands::api_history_clear,
            api_commands::api_env_effective_vars,
            api_commands::api_copy_secret_with_autoclear,
            api_commands::app_logs_read,
            api_commands::app_logs_clear,
            api_commands::api_secret_mark_from_finding,
            api_commands::app_shortcuts_get,
            api_commands::app_shortcuts_set,
            api_commands::app_purge_local_data,
            api_commands::api_json_cst_parse,
            api_commands::api_json_cst_patch,
            api_commands::api_json_cst_search,
            api_commands::api_json_lenient_normalize,
            signature_commands::signature_profile_list,
            signature_commands::signature_profile_get,
            signature_commands::signature_profile_create,
            signature_commands::signature_profile_update,
            signature_commands::signature_profile_delete,
            signature_commands::signature_key_import,
            signature_commands::signature_key_delete,
            signature_commands::signature_preview,
            signature_commands::signature_template_list,
            signature_commands::signature_self_test,
            signature_commands::signature_verify,
            signature_commands::signature_probe_start,
            signature_commands::signature_probe_cancel,
            signature_commands::signature_diff_copy_text,
            signature_commands::signature_variation_matrix_docs,
            signature_commands::signature_probe_limit_get,
            signature_commands::signature_probe_limit_set,
            signature_commands::api_history_attach_verification,
        ])
        .build(tauri::generate_context!());
    match result {
        Ok(app) => app.run(|_, event| {
            // SEC-12: no launched browser outlives the app. Exit fires after the last window closes.
            if matches!(event, tauri::RunEvent::Exit) {
                noj_driver::launch::kill_all();
            }
        }),
        Err(_) => std::process::exit(1),
    }
}

#[cfg(test)]
mod tests {
    /// `COMMANDS` (build manifest) must list exactly the handler names above.
    #[test]
    fn command_names_match_handler_list() {
        let src = include_str!("main.rs");
        let body = src
            .split("generate_handler![")
            .nth(1)
            .and_then(|s| s.split(']').next())
            .unwrap();
        let names: Vec<&str> = body
            .split(',')
            .filter_map(|s| s.trim().rsplit("::").next().filter(|n| !n.is_empty()))
            .collect();
        assert_eq!(names, super::command_names::COMMANDS);
    }

    #[test]
    fn webview_url_guard_allows_app_origins() {
        for allowed in [
            "tauri://localhost",
            "tauri://localhost/index.html",
            "https://tauri.localhost",
            "https://tauri.localhost/app",
            "http://tauri.localhost",
            "http://tauri.localhost/app",
            "http://localhost:5173",
            "http://localhost:5173/workspace",
            "http://127.0.0.1:5173",
            "http://127.0.0.1:1420/index.html",
            "about:blank",
        ] {
            assert!(
                super::is_allowed_webview_url(allowed),
                "expected app origin {allowed} to be allowed"
            );
        }
    }

    #[test]
    fn webview_url_guard_blocks_external_and_script_urls() {
        for blocked in [
            "https://evil.example",
            "https://evil.example/phish",
            "https://analytics.google.com/g/collect",
            "http://example.com",
            "https://tauri.localhost.evil.example",
            "http://localhost@evil.example",
            "http://127.0.0.1.evil.example",
            "javascript:alert(1)",
            "data:text/html,<script>alert(1)</script>",
            "file:///etc/passwd",
            "",
        ] {
            assert!(
                !super::is_allowed_webview_url(blocked),
                "expected external/unsafe URL {blocked} to be blocked"
            );
        }
    }
}
