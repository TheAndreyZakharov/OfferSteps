CREATE TABLE reminders (
    id INTEGER PRIMARY KEY,
    application_id INTEGER REFERENCES applications(id) ON DELETE CASCADE,
    title TEXT NOT NULL CHECK(length(trim(title))>0),
    due TEXT NOT NULL CHECK(length(due)=16 AND datetime(due) IS NOT NULL),
    repeat_days INTEGER NOT NULL DEFAULT 0 CHECK(repeat_days BETWEEN 0 AND 365),
    notified INTEGER NOT NULL DEFAULT 0,
    done INTEGER NOT NULL DEFAULT 0,
    origin TEXT,
    UNIQUE(application_id,origin)
);
CREATE INDEX reminder_next ON reminders(done,notified,due);
CREATE VIEW visible_reminders AS
  SELECT r.*,a.company,a.position
  FROM reminders r LEFT JOIN applications a ON a.id=r.application_id
  WHERE r.application_id IS NULL OR (
    a.archived=0 AND (r.origin IS NULL OR
      (r.origin='offer' AND a.status='offer') OR
      (r.origin LIKE 'stage:%' AND a.status NOT IN ('accepted','declined','closed','rejected','withdrawn')))
  );
CREATE TRIGGER offer_reminder AFTER UPDATE OF deadline ON offers
WHEN NEW.deadline IS NOT OLD.deadline
BEGIN
    DELETE FROM reminders WHERE application_id=NEW.application_id AND origin='offer';
    INSERT INTO reminders(application_id,title,due,origin)
    SELECT NEW.application_id,'Ответить на оффер',NEW.deadline||'T09:00','offer'
    WHERE NEW.deadline>=date('now','localtime');
END;
CREATE TRIGGER interview_reminder AFTER INSERT ON stage_versions
BEGIN
    DELETE FROM reminders WHERE application_id=NEW.application_id AND origin LIKE 'stage:%'
        AND NOT EXISTS (SELECT 1 FROM json_each(NEW.snapshot) j
            WHERE 'stage:'||(j.value->>'key')=reminders.origin AND j.value->>'state' IN ('scheduled','pending')
            AND j.value->>'scheduled'!='');
    INSERT INTO reminders(application_id,title,due,origin)
    SELECT NEW.application_id,j.value->>'name',
        strftime('%Y-%m-%dT%H:%M',j.value->>'scheduled','-1 hour'),'stage:'||(j.value->>'key')
    FROM json_each(NEW.snapshot) j
    WHERE coalesce(j.value->>'key','')!='' AND j.value->>'state' IN ('scheduled','pending')
        AND (j.value->>'scheduled')>strftime('%Y-%m-%dT%H:%M','now','localtime')
        AND datetime(j.value->>'scheduled') IS NOT NULL
    ON CONFLICT(application_id,origin) DO UPDATE SET
        title=excluded.title,due=excluded.due,
        notified=CASE WHEN due=excluded.due THEN notified ELSE 0 END,
        done=CASE WHEN due=excluded.due THEN done ELSE 0 END;
END;
INSERT INTO reminders(application_id,title,due,origin)
SELECT application_id,'Ответить на оффер',deadline||'T09:00','offer'
FROM offers WHERE deadline>=date('now','localtime');
INSERT OR IGNORE INTO reminders(application_id,title,due,origin)
SELECT v.application_id,j.value->>'name',
       strftime('%Y-%m-%dT%H:%M',j.value->>'scheduled','-1 hour'),'stage:'||(j.value->>'key')
FROM stage_versions v CROSS JOIN json_each(v.snapshot) j
WHERE v.id=(SELECT max(s.id) FROM stage_versions s WHERE s.application_id=v.application_id)
  AND coalesce(j.value->>'key','')!='' AND j.value->>'state' IN ('scheduled','pending')
  AND (j.value->>'scheduled')>strftime('%Y-%m-%dT%H:%M','now','localtime')
  AND datetime(j.value->>'scheduled') IS NOT NULL;
PRAGMA user_version=9;
