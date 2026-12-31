ALTER TABLE applications ADD COLUMN submitted_on TEXT;
UPDATE applications SET submitted_on=(
    SELECT date(min(created_at),'unixepoch','localtime')
    FROM events WHERE application_id=applications.id AND status='applied'
);
CREATE TRIGGER record_submission AFTER INSERT ON events
WHEN NEW.status='applied'
BEGIN
    UPDATE applications SET submitted_on=date(NEW.created_at,'unixepoch','localtime')
    WHERE id=NEW.application_id AND submitted_on IS NULL;
END;
CREATE INDEX applications_submission ON applications(coalesce(nullif(applied_on,''),submitted_on));
PRAGMA user_version=5;
