-- Migration 0006: API workspace local state (current env values, drafts, metadata).

CREATE TABLE IF NOT EXISTS api_env_current_values (
    env_name TEXT NOT NULL,
    var_name TEXT NOT NULL,
    current_value TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (env_name, var_name)
) STRICT;

CREATE TABLE IF NOT EXISTS api_request_drafts (
    request_id TEXT PRIMARY KEY,
    payload_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS api_workspace_meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
) STRICT;
