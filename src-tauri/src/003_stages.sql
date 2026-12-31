CREATE TABLE stage_versions (
    id INTEGER PRIMARY KEY,
    application_id INTEGER NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
    snapshot TEXT NOT NULL CHECK(json_valid(snapshot)),
    created_at INTEGER NOT NULL DEFAULT (unixepoch())
);
CREATE INDEX stage_history ON stage_versions(application_id,id);
PRAGMA user_version=3;
