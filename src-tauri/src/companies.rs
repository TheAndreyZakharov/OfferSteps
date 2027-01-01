use crate::Database;
use rusqlite::{params, Connection};
use serde::Serialize;
use tauri::State;

#[derive(Serialize)]
pub struct Company {
    name: String,
    count: u32,
    active: u32,
    rating: Option<u8>,
    average: Option<f64>,
}

#[derive(Serialize)]
pub struct Profile {
    notes: String,
    rating: Option<u8>,
    jobs: Vec<(i64, String, String, String, bool)>,
    history: Vec<(i64, i64, String, String)>,
}

fn directory(conn: &Connection, search: &str, offset: u32) -> rusqlite::Result<Vec<Company>> {
    let mut stmt = conn.prepare(
        "SELECT d.company,count(a.id),
            count(a.id) FILTER(WHERE a.archived=0),p.rating,avg(a.company_rating)
         FROM company_directory d LEFT JOIN applications a ON a.company=d.company
         LEFT JOIN company_profiles p ON p.company=d.company
         WHERE ?1='' OR instr(fold(d.company),?1)>0
         GROUP BY d.company ORDER BY fold(d.company),d.company LIMIT 51 OFFSET ?2",
    )?;
    let rows = stmt.query_map(params![search.trim().to_lowercase(), offset], |r| {
        Ok(Company {
            name: r.get(0)?,
            count: r.get(1)?,
            active: r.get(2)?,
            rating: r.get(3)?,
            average: r.get(4)?,
        })
    })?;
    rows.collect()
}

fn profile(conn: &Connection, name: &str, offset: u32) -> rusqlite::Result<Profile> {
    let (notes, rating) = conn.query_row(
        "SELECT coalesce(p.notes,''),p.rating FROM company_directory d
        LEFT JOIN company_profiles p ON p.company=d.company WHERE d.company=?",
        [name],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let mut jobs=conn.prepare("SELECT id,position,status,recruiter,archived FROM applications WHERE company=? ORDER BY archived,id DESC LIMIT 51 OFFSET ?")?;
    let jobs = jobs
        .query_map(params![name, offset], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut events=conn.prepare("SELECT e.application_id,e.created_at,a.position,e.status FROM events e
        JOIN applications a ON a.id=e.application_id WHERE a.company=? ORDER BY e.id DESC LIMIT 51 OFFSET ?")?;
    let history = events
        .query_map(params![name, offset], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Profile {
        notes,
        rating,
        jobs,
        history,
    })
}

fn save(conn: &Connection, name: &str, notes: &str, rating: Option<u8>) -> rusqlite::Result<()> {
    if !crate::validation::label(name, 512) || !crate::validation::bounded(notes, 1_048_576) {
        return Err(rusqlite::Error::InvalidQuery);
    }
    if notes.trim().is_empty() && rating.is_none() {
        conn.execute("DELETE FROM company_profiles WHERE company=?", [name])?;
    } else {
        conn.execute(
            "INSERT INTO company_profiles(company,notes,rating) VALUES(?,?,?)
          ON CONFLICT(company) DO UPDATE SET notes=excluded.notes,rating=excluded.rating",
            params![name, notes, rating],
        )?;
    }
    Ok(())
}

#[tauri::command]
pub async fn companies(
    scope: Option<crate::resumes::Scope>,
    db: State<'_, Database>,
    search: String,
    offset: u32,
) -> Result<Vec<Company>, String> {
    crate::resumes::read(db, scope, move |conn| directory(conn, &search, offset)).await
}

#[tauri::command]
pub async fn company_profile(
    scope: Option<crate::resumes::Scope>,
    db: State<'_, Database>,
    name: String,
    offset: u32,
) -> Result<Profile, String> {
    crate::resumes::read(db, scope, move |conn| profile(conn, &name, offset)).await
}

#[tauri::command]
pub async fn save_company(
    db: State<'_, Database>,
    name: String,
    notes: String,
    rating: Option<u8>,
) -> Result<(), String> {
    crate::db_tasks::run_db(db, move |conn| save(conn, &name, &notes, rating)).await
}

#[test]
fn company_history_includes_archived_jobs_and_preserves_profile() {
    let mut db = Connection::open_in_memory().unwrap();
    crate::migrate(&mut db).unwrap();
    db.execute_batch(
        "INSERT INTO applications(company,position,company_rating,archived) VALUES
        ('Ёлка','A',3,0),('Ёлка','B',4,1),('Другие','Z',5,0);
        INSERT INTO events(application_id,status) VALUES(1,'applied'),(3,'review'),(2,'offer');",
    )
    .unwrap();
    let entries = directory(&db, "ёл", 0).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(
        (entries[0].count, entries[0].active, entries[0].average),
        (2, 1, Some(3.5))
    );
    save(&db, "Ёлка", "Team", Some(5)).unwrap();
    let p = profile(&db, "Ёлка", 0).unwrap();
    assert_eq!(p.history.len(), 2);
    assert_eq!(p.history[0].3, "offer");
    assert_eq!(p.jobs.len(), 2);
    assert!(save(&db, "Ёлка", "Bad", Some(6)).is_err());
    db.execute("DELETE FROM applications", []).unwrap();
    assert_eq!(profile(&db, "Ёлка", 0).unwrap().notes, "Team");
    save(&db, "Ёлка", "", None).unwrap();
    assert!(directory(&db, "", 0).unwrap().is_empty());
}
