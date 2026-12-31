use super::Database;
use rusqlite::Connection;
use serde::Serialize;
use tauri::State;

#[derive(Serialize, Debug, PartialEq)]
pub struct Metrics {
    total: i64,
    applied: i64,
    invited: i64,
    interviews: i64,
    offers: i64,
    accepted: i64,
    rejected: i64,
    withdrawn: i64,
    silent: i64,
}

pub(super) fn calculate(conn: &Connection) -> rusqlite::Result<Metrics> {
    conn.query_row(
        "WITH flags AS (
      SELECT application_id,
        max(status='applied') AS applied,
        max(status='invited') AS invited,
        max(status='interviewed') AS interviewed,
        max(status IN ('offer','accepted','declined')) AS offered,
        max(status='accepted') AS accepted
      FROM events GROUP BY application_id
    )
    SELECT count(*),count(*) FILTER(WHERE applied OR a.applied_on!=''),
      count(*) FILTER(WHERE invited),count(*) FILTER(WHERE interviewed),
      count(*) FILTER(WHERE offered),count(*) FILTER(WHERE accepted),
      count(*) FILTER(WHERE a.archived=0 AND a.status='rejected'),
      count(*) FILTER(WHERE a.archived=0 AND a.status IN ('withdrawn','declined')),
      count(*) FILTER(WHERE a.archived=0 AND a.status='silent')
    FROM applications a LEFT JOIN flags f ON f.application_id=a.id",
        [],
        |row| {
            Ok(Metrics {
                total: row.get(0)?,
                applied: row.get(1)?,
                invited: row.get(2)?,
                interviews: row.get(3)?,
                offers: row.get(4)?,
                accepted: row.get(5)?,
                rejected: row.get(6)?,
                withdrawn: row.get(7)?,
                silent: row.get(8)?,
            })
        },
    )
}

#[tauri::command]
pub async fn metrics(db: State<'_, Database>) -> Result<Metrics, String> {
    let conn = db.lock().map_err(|_| "Database unavailable")?;
    calculate(&conn).map_err(|e| e.to_string())
}

#[test]
fn counts_each_process_once_without_imputing_skipped_stages() {
    let mut conn = Connection::open_in_memory().unwrap();
    super::migrate(&mut conn).unwrap();
    assert_eq!(calculate(&conn).unwrap().total, 0);
    conn.execute_batch(
        "INSERT INTO applications(company,position,status) VALUES
      ('A','X','accepted'),('B','Y','silent'),('C','Z','rejected'),('D','W','withdrawn');
      UPDATE applications SET archived=1 WHERE id=1;
      INSERT INTO events(application_id,status) VALUES
      (1,'interviewed'),(1,'interviewed'),(1,'offer'),(1,'accepted'),(1,'archived'),
      (2,'applied'),(2,'silent'),(3,'rejected'),(4,'withdrawn');",
    )
    .unwrap();
    assert_eq!(
        calculate(&conn).unwrap(),
        Metrics {
            total: 4,
            applied: 1,
            invited: 0,
            interviews: 1,
            offers: 1,
            accepted: 1,
            rejected: 1,
            withdrawn: 1,
            silent: 1
        }
    );
}

#[test]
fn explicit_date_and_status_count_as_one_submission() {
    let mut db = Connection::open_in_memory().unwrap();
    crate::migrate(&mut db).unwrap();
    db.execute_batch(
        "INSERT INTO applications(company,position,applied_on)
        VALUES('A','B','2026-01-01'),('A','C','2026-01-02');
        INSERT INTO events(application_id,status) VALUES(1,'applied'),(1,'applied');",
    )
    .unwrap();
    assert_eq!(calculate(&db).unwrap().applied, 2);
}

#[path = "insights.rs"]
pub(crate) mod reports;
