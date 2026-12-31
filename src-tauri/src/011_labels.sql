ALTER TABLE applications ADD COLUMN tags TEXT NOT NULL DEFAULT '';
CREATE TABLE custom_statuses(name TEXT PRIMARY KEY NOT NULL);
-- Preserve custom values from older clients, including values now only in history.
INSERT INTO custom_statuses(name)
SELECT status FROM (SELECT status FROM applications UNION SELECT status FROM events)
WHERE trim(status) != '' AND status NOT IN ('saved','applied','review','invited','scheduled','interviewed','waiting','task','negotiation','offer','accepted','declined','rejected','withdrawn','silent','closed','archived','restored');
CREATE INDEX applications_board ON applications(archived,status,id);
PRAGMA user_version=11;
