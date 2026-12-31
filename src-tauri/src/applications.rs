use super::Database;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use tauri::State;

#[derive(Serialize, Deserialize)]
pub struct Application {
    id: Option<i64>,
    company: String,
    position: String,
    status: String,
    notes: String,
}
fn with_db<T>(
    db: State<Database>,
    f: impl FnOnce(&mut Connection) -> rusqlite::Result<T>,
) -> Result<T, String> {
    let mut conn = db.lock().map_err(|_| "Database unavailable")?;
    f(&mut conn).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list(db: State<Database>, offset: u32, archived: bool) -> Result<Vec<Application>, String> {
    with_db(db, |conn| {
        let mut stmt=conn.prepare("SELECT id,company,position,status,notes FROM applications WHERE (status='archived')=? ORDER BY id DESC LIMIT 100 OFFSET ?")?;
        let rows = stmt.query_map(params![archived, offset], |r| {
            Ok(Application {
                id: r.get(0)?,
                company: r.get(1)?,
                position: r.get(2)?,
                status: r.get(3)?,
                notes: r.get(4)?,
            })
        })?;
        rows.collect()
    })
}

fn write(conn: &mut Connection, item: Application) -> rusqlite::Result<i64> {
    let tx = conn.transaction()?;
    let values = params![
        item.company.trim(),
        item.position.trim(),
        item.status,
        item.notes
    ];
    let (id, changed) = if let Some(id) = item.id {
        let old: String =
            tx.query_row("SELECT status FROM applications WHERE id=?", [id], |r| {
                r.get(0)
            })?;
        tx.execute(
            "UPDATE applications SET company=?,position=?,status=?,notes=? WHERE id=?",
            params![
                item.company.trim(),
                item.position.trim(),
                item.status,
                item.notes,
                id
            ],
        )?;
        (id, old != item.status)
    } else {
        tx.execute(
            "INSERT INTO applications(company,position,status,notes) VALUES(?,?,?,?)",
            values,
        )?;
        (tx.last_insert_rowid(), true)
    };
    if changed {
        tx.execute(
            "INSERT INTO events(application_id,status) VALUES(?,?)",
            params![id, item.status],
        )?;
    }
    tx.commit()?;
    Ok(id)
}

#[tauri::command]
pub fn save(db: State<Database>, item: Application) -> Result<i64, String> {
    if item.company.trim().is_empty()
        || item.position.trim().is_empty()
        || item.status.trim().is_empty()
    {
        return Err("Missing fields".into());
    }
    with_db(db, |conn| write(conn, item))
}

#[tauri::command]
pub fn remove(db: State<Database>, id: i64) -> Result<(), String> {
    with_db(db, |conn| {
        conn.execute("DELETE FROM applications WHERE id=?", [id])
            .map(|_| ())
    })
}

#[tauri::command]
pub fn history(db: State<Database>, id: i64) -> Result<Vec<(i64, String)>, String> {
    with_db(db, |conn| {
        let mut stmt = conn.prepare(
            "SELECT created_at,status FROM events WHERE application_id=? ORDER BY id DESC",
        )?;
        let rows = stmt.query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect()
    })
}

#[test]
fn tracks_status_changes_only() {
    let mut db = Connection::open_in_memory().unwrap();
    super::migrate(&mut db).unwrap();
    let item = |id, status: &str| Application {
        id,
        company: "A".into(),
        position: "B".into(),
        status: status.into(),
        notes: String::new(),
    };
    let id = write(&mut db, item(None, "saved")).unwrap();
    write(&mut db, item(Some(id), "saved")).unwrap();
    write(&mut db, item(Some(id), "applied")).unwrap();
    let count = |db: &Connection| {
        db.query_row("SELECT count(*) FROM events", [], |r| r.get::<_, i64>(0))
            .unwrap()
    };
    assert_eq!(count(&db), 2);
    db.execute("DELETE FROM applications", []).unwrap();
    assert_eq!(count(&db), 0);
    assert!(write(&mut db, item(Some(id), "offer")).is_err());
}
