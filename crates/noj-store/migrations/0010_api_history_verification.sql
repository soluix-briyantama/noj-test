-- Migration 10: nullable verification report JSON column on api_history (E30-S06, #912).
ALTER TABLE api_history ADD COLUMN verification_json TEXT;
