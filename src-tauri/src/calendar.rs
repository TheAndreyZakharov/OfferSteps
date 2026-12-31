use crate::Database;
use rusqlite::Connection;
use serde::Serialize;
use tauri::State;

#[derive(Serialize)]
pub struct Entry {
    id: i64,
    company: String,
    position: String,
    name: String,
    scheduled: String,
    minutes: Option<u32>,
    state: String,
}

pub(super) fn query(db: &Connection, start: &str, end: &str) -> rusqlite::Result<Vec<Entry>> {
    range(db, start, end, false)
}

pub(super) fn next(db: &Connection, start: &str) -> rusqlite::Result<Vec<Entry>> {
    range(db, start, "9999-12-31", true)
}

fn range(db: &Connection, start: &str, end: &str, upcoming: bool) -> rusqlite::Result<Vec<Entry>> {
    let mut stmt = db.prepare(
        "SELECT a.id,a.company,a.position,
            j.value->>'name', j.value->>'scheduled', j.value->>'minutes', j.value->>'state',j.key
         FROM applications a
         JOIN stage_versions v ON v.id=(
            SELECT id FROM stage_versions WHERE application_id=a.id ORDER BY id DESC LIMIT 1
         )
         CROSS JOIN json_each(v.snapshot) j
         WHERE a.archived=0 AND j.value->>'state'!='skipped'
           AND j.value->>'scheduled'>=?1 AND j.value->>'scheduled'<?2
           AND (NOT ?3 OR (j.value->>'state' IN ('pending','scheduled')
             AND a.status NOT IN ('closed','rejected','withdrawn','accepted','declined')))
         UNION ALL
         SELECT a.id,a.company,a.position,'Ответить на оффер',o.deadline,NULL,'deadline',0
         FROM offers o JOIN applications a ON a.id=o.application_id
         WHERE a.archived=0 AND a.status='offer'
           AND o.deadline>=substr(?1,1,10) AND o.deadline<?2
         UNION ALL
         SELECT id,coalesce(company,''),coalesce(position,''),title,due,NULL,'reminder',0
         FROM visible_reminders WHERE origin IS NULL AND NOT done AND due>=?1 AND due<?2
         ORDER BY 5,1,8 LIMIT CASE WHEN ?3 THEN 5 ELSE -1 END",
    )?;
    let entries = stmt.query_map(rusqlite::params![start, end, upcoming], |r| {
        Ok(Entry {
            id: r.get(0)?,
            company: r.get(1)?,
            position: r.get(2)?,
            name: r.get(3)?,
            scheduled: r.get(4)?,
            minutes: r.get(5)?,
            state: r.get(6)?,
        })
    })?;
    entries.collect()
}

#[tauri::command]
pub async fn schedule(
    db: State<'_, Database>,
    start: String,
    end: String,
) -> Result<Vec<Entry>, String> {
    let conn = db.lock().map_err(|_| "Database unavailable")?;
    query(&conn, &start, &end).map_err(|e| e.to_string())
}

#[test]
fn calendar_uses_latest_version_and_half_open_local_dates() {
    let mut db = Connection::open_in_memory().unwrap();
    crate::migrate(&mut db).unwrap();
    db.execute_batch(r#"INSERT INTO applications(company,position,status) VALUES('A','X','saved'),('B','Y','saved'); UPDATE applications SET archived=1 WHERE id=2;
    INSERT INTO stage_versions(application_id,snapshot) VALUES
    (1,'[{"name":"old","scheduled":"2026-12-31T10:00","state":"scheduled"}]'),
    (2,'[{"name":"archived","scheduled":"2026-12-31T11:00","state":"scheduled"}]'),
    (1,'[{"name":"skip","scheduled":"2026-12-31T12:00","state":"skipped"},
         {"name":"new","scheduled":"2027-01-01T00:00","state":"scheduled"},
         {"name":"late","scheduled":"2026-12-31T23:59","state":"pending"},
         {"name":"early","scheduled":"2026-12-31T00:00","state":"passed"}]');"#).unwrap();
    let items = query(&db, "2026-12-31", "2027-01-01").unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].name, "early");
    assert_eq!(items[1].name, "late");
    assert_eq!(
        query(&db, "2027-01-01", "2027-02-01").unwrap()[0].name,
        "new"
    );
}

#[test]
fn offer_deadlines_last_through_the_entire_local_day() {
    let mut db = Connection::open_in_memory().unwrap();
    crate::migrate(&mut db).unwrap();
    db.execute_batch(
        "INSERT INTO applications(company,position,status) VALUES('A','Engineer','offer');
        INSERT INTO events(application_id,status) VALUES(1,'offer');
        UPDATE offers SET deadline='2027-01-01';",
    )
    .unwrap();
    assert_eq!(next(&db, "2027-01-01T23:59").unwrap()[0].state, "deadline");
    assert!(next(&db, "2027-01-02T00:00").unwrap().is_empty());
    assert_eq!(query(&db, "2027-01-01", "2027-01-02").unwrap().len(), 1);
    db.execute("UPDATE applications SET status='accepted'", [])
        .unwrap();
    assert!(query(&db, "2027-01-01", "2027-01-02").unwrap().is_empty());
}

#[test]
fn calendar_omits_completed_and_automatic_reminders() {
    let mut db = Connection::open_in_memory().unwrap();
    crate::migrate(&mut db).unwrap();
    db.execute_batch(
        "INSERT INTO applications(company,position,status) VALUES('A','X','offer');
      INSERT INTO reminders(application_id,title,due,done,origin) VALUES
      (NULL,'General','2027-01-01T13:00',0,NULL),
      (1,'Follow-up','2027-01-01T15:00',0,NULL),
      (1,'Offer','2027-01-01T09:00',0,'offer'),
      (1,'Done','2027-01-01T11:00',1,NULL);",
    )
    .unwrap();
    let data = query(&db, "2027-01-01", "2027-01-02").unwrap();
    assert_eq!(data.len(), 2);
    assert_eq!(data[0].name, "General");
    assert_eq!(data[1].company, "A");
    db.execute("UPDATE applications SET archived=1", [])
        .unwrap();
    assert_eq!(next(&db, "2027-01-01T12:00").unwrap().len(), 1);
}
