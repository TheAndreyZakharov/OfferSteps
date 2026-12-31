CREATE TABLE offers (
    application_id INTEGER PRIMARY KEY REFERENCES applications(id) ON DELETE CASCADE,
    salary INTEGER CHECK(salary BETWEEN 0 AND 999999999999),
    currency TEXT NOT NULL DEFAULT '',
    basis TEXT NOT NULL DEFAULT '' CHECK(basis IN ('','gross','net')),
    deadline TEXT NOT NULL DEFAULT '',
    conditions TEXT NOT NULL DEFAULT '',
    responsibilities TEXT NOT NULL DEFAULT '',
    prospects TEXT NOT NULL DEFAULT '',
    rating INTEGER CHECK(rating BETWEEN 1 AND 5)
);
INSERT INTO offers(application_id)
    SELECT DISTINCT application_id FROM events WHERE status IN ('offer','accepted','declined')
    UNION SELECT id FROM applications WHERE status IN ('offer','accepted','declined');
CREATE TRIGGER register_offer AFTER INSERT ON events
WHEN NEW.status IN ('offer','accepted','declined')
BEGIN
    INSERT OR IGNORE INTO offers(application_id) VALUES(NEW.application_id);
END;
PRAGMA user_version=7;
