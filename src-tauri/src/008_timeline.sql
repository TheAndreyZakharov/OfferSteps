CREATE INDEX events_recent ON events(created_at DESC,id DESC);
CREATE INDEX stages_recent ON stage_versions(created_at DESC,id DESC);
PRAGMA user_version=8;
