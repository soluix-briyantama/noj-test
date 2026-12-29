-- Migration 0007: API request draft auto-save and crash recovery session markers (#606, #607).

CREATE TABLE IF NOT EXISTS api_draft_autosaves (
    request_id TEXT PRIMARY KEY,
    rel_path TEXT,
    payload_json TEXT NOT NULL,
    dirty INTEGER NOT NULL DEFAULT 1,
    updated_at TEXT NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS app_session_markers (
    session_id TEXT PRIMARY KEY,
    started_at TEXT NOT NULL,
    clean_exit INTEGER NOT NULL DEFAULT 0
) STRICT;
