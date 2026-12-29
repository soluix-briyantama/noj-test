//! SQLite persistence for API workspace tab sessions (#741).

use std::path::PathBuf;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::api_db::with_wal_retry;
use crate::history::migrations::map_sqlite;
use crate::StoreError;

/// Single open API tab persisted across restarts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TabSessionItem {
    pub id: String,
    pub title: String,
    pub method: String,
    #[serde(default)]
    pub rel_path: Option<String>,
    pub pinned: bool,
    pub preview: bool,
    pub scroll_top: u32,
}

/// Complete persisted tab bar and split-pane layout for a workspace.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TabSessionState {
    pub active_tab_id: Option<String>,
    pub split_ratio: f64,
    pub split_orientation: String,
    pub tabs: Vec<TabSessionItem>,
}

/// Saves or replaces the tab session for `workspace_key`.
pub fn save_tab_session(
    conn: &Connection,
    workspace_key: &str,
    state: &TabSessionState,
    updated_at: &str,
) -> Result<(), StoreError> {
    if workspace_key.trim().is_empty() {
        return Err(StoreError::InvalidArgument(
            "workspace_key must not be empty".into(),
        ));
    }
    if !state.split_ratio.is_finite() || !(0.0..=1.0).contains(&state.split_ratio) {
        return Err(StoreError::InvalidArgument(
            "split_ratio must be finite and within 0.0..=1.0".into(),
        ));
    }
    let tabs_json = serde_json::to_string(&state.tabs)
        .map_err(|e| StoreError::InvalidArgument(format!("failed to serialize tabs: {e}")))?;
    with_wal_retry(|| {
        conn.execute(
            "INSERT INTO api_tab_sessions (
                workspace_key, active_tab_id, split_ratio, split_orientation, tabs_json, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(workspace_key) DO UPDATE SET
                active_tab_id = excluded.active_tab_id,
                split_ratio = excluded.split_ratio,
                split_orientation = excluded.split_orientation,
                tabs_json = excluded.tabs_json,
                updated_at = excluded.updated_at",
            params![
                workspace_key,
                state.active_tab_id,
                state.split_ratio,
                state.split_orientation,
                tabs_json,
                updated_at
            ],
        )
        .map(|_| ())
    })
}

/// Loads the persisted tab session for `workspace_key`, if present.
pub fn load_tab_session(
    conn: &Connection,
    workspace_key: &str,
) -> Result<Option<TabSessionState>, StoreError> {
    let row: Option<(Option<String>, f64, String, String)> = conn
        .query_row(
            "SELECT active_tab_id, split_ratio, split_orientation, tabs_json
             FROM api_tab_sessions
             WHERE workspace_key = ?1",
            params![workspace_key],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()
        .map_err(map_sqlite)?;

    let Some((active_tab_id, split_ratio, split_orientation, tabs_json)) = row else {
        return Ok(None);
    };
    let tabs: Vec<TabSessionItem> =
        serde_json::from_str(&tabs_json).map_err(|e| StoreError::Corrupt {
            path: PathBuf::from("<api_tab_sessions>"),
            message: format!("invalid tabs_json for {workspace_key}: {e}"),
        })?;
    Ok(Some(TabSessionState {
        active_tab_id,
        split_ratio,
        split_orientation,
        tabs,
    }))
}

/// Removes the persisted tab session for `workspace_key`; returns `true` if a row was deleted.
pub fn clear_tab_session(conn: &Connection, workspace_key: &str) -> Result<bool, StoreError> {
    let changed = with_wal_retry(|| {
        conn.execute(
            "DELETE FROM api_tab_sessions WHERE workspace_key = ?1",
            params![workspace_key],
        )
    })?;
    Ok(changed > 0)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::history::migrations::{apply, MIGRATIONS};

    fn test_conn() -> Connection {
        let mut conn = Connection::open_in_memory().unwrap();
        let v = apply(&mut conn, MIGRATIONS).unwrap();
        assert_eq!(v, 10);
        conn
    }

    #[test]
    fn round_trips_and_clears_tab_session() {
        let conn = test_conn();
        assert_eq!(load_tab_session(&conn, "ws-1").unwrap(), None);

        let state = TabSessionState {
            active_tab_id: Some("tab-2".into()),
            split_ratio: 0.62,
            split_orientation: "vertical".into(),
            tabs: vec![
                TabSessionItem {
                    id: "tab-1".into(),
                    title: "List Users".into(),
                    method: "GET".into(),
                    rel_path: Some("api/users/list.request.yml".into()),
                    pinned: true,
                    preview: false,
                    scroll_top: 120,
                },
                TabSessionItem {
                    id: "tab-2".into(),
                    title: "Untitled".into(),
                    method: "POST".into(),
                    rel_path: None,
                    pinned: false,
                    preview: true,
                    scroll_top: 0,
                },
            ],
        };

        save_tab_session(&conn, "ws-1", &state, "2026-12-29T10:00:00Z").unwrap();
        let loaded = load_tab_session(&conn, "ws-1").unwrap().unwrap();
        assert_eq!(loaded, state);

        // Update existing session via upsert
        let updated = TabSessionState {
            active_tab_id: Some("tab-1".into()),
            split_ratio: 0.4,
            split_orientation: "horizontal".into(),
            tabs: vec![state.tabs[0].clone()],
        };
        save_tab_session(&conn, "ws-1", &updated, "2026-12-29T10:05:00Z").unwrap();
        assert_eq!(load_tab_session(&conn, "ws-1").unwrap().unwrap(), updated);

        assert!(clear_tab_session(&conn, "ws-1").unwrap());
        assert!(!clear_tab_session(&conn, "ws-1").unwrap());
        assert_eq!(load_tab_session(&conn, "ws-1").unwrap(), None);
    }

    #[test]
    fn rejects_invalid_split_ratio_and_empty_workspace_key() {
        let conn = test_conn();
        let bad = TabSessionState {
            active_tab_id: None,
            split_ratio: 1.5,
            split_orientation: "horizontal".into(),
            tabs: Vec::new(),
        };
        assert!(save_tab_session(&conn, "ws-1", &bad, "2026-12-29T10:00:00Z").is_err());

        let ok = TabSessionState {
            split_ratio: 0.5,
            ..bad
        };
        assert!(save_tab_session(&conn, "   ", &ok, "2026-12-29T10:00:00Z").is_err());
    }
}
