-- Migration 0009: API tab sessions persistence (#741).

CREATE TABLE IF NOT EXISTS api_tab_sessions (
    workspace_key TEXT PRIMARY KEY,
    active_tab_id TEXT,
    split_ratio REAL NOT NULL DEFAULT 0.5,
    split_orientation TEXT NOT NULL DEFAULT 'horizontal',
    tabs_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
) STRICT;
