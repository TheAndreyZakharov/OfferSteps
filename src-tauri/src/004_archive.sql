ALTER TABLE applications ADD COLUMN archived INTEGER NOT NULL DEFAULT 0 CHECK(archived IN (0,1));
UPDATE applications SET archived=1,
    status=coalesce((SELECT e.status FROM events e WHERE e.application_id=applications.id
        AND e.status!='archived' ORDER BY e.rowid DESC LIMIT 1),'saved')
WHERE status='archived';
CREATE INDEX applications_archive ON applications(archived,id);
PRAGMA user_version=4;
