DROP TRIGGER interview_reminder;
CREATE TRIGGER interview_reminder AFTER INSERT ON stage_versions
BEGIN
    DELETE FROM reminders WHERE application_id=NEW.application_id AND origin LIKE 'stage:%'
        AND NOT EXISTS (SELECT 1 FROM json_each(NEW.snapshot) j
            WHERE 'stage:'||(j.value->>'key')=reminders.origin AND j.value->>'state' IN ('scheduled','pending')
            AND (j.value->>'scheduled')>strftime('%Y-%m-%dT%H:%M','now','localtime')
            AND datetime(j.value->>'scheduled') IS NOT NULL);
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
PRAGMA user_version=10;
