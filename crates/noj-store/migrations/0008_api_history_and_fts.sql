-- Migration 0008: API request/response history and FTS5 full-text search index (#610).

CREATE TABLE IF NOT EXISTS api_history (
    id TEXT PRIMARY KEY,
    method TEXT NOT NULL,
    url TEXT NOT NULL,
    status INTEGER,
    duration_ms INTEGER NOT NULL,
    request_headers_json TEXT NOT NULL,
    raw_request_masked TEXT NOT NULL,
    response_headers_json TEXT NOT NULL,
    response_body_masked TEXT,
    response_size_bytes INTEGER NOT NULL DEFAULT 0,
    pinned INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
) STRICT;

CREATE INDEX IF NOT EXISTS idx_api_history_created_at
    ON api_history(created_at DESC);

CREATE INDEX IF NOT EXISTS idx_api_history_pinned_created
    ON api_history(pinned, created_at ASC);

CREATE VIRTUAL TABLE IF NOT EXISTS api_history_fts USING fts5(
    id UNINDEXED,
    method,
    url,
    raw_request_masked,
    response_body_masked
);
