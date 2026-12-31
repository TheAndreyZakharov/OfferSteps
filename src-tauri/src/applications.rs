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

#[derive(Deserialize)]
pub struct Filter {
    archived: bool,
    offset: u32,
    query: String,
    status: String,
    sort: String,
}

#[derive(Serialize)]
pub struct Page {
    items: Vec<Application>,
    total: i64,
}

fn page(conn: &Connection, filter: Filter) -> rusqlite::Result<Page> {
    conn.create_scalar_function(
        "fold",
        1,
        rusqlite::functions::FunctionFlags::SQLITE_DETERMINISTIC
            | rusqlite::functions::FunctionFlags::SQLITE_UTF8,
        |ctx| Ok(ctx.get::<String>(0)?.to_lowercase()),
    )?;
    let order = match filter.sort.as_str() {
        "company" => "fold(company),id DESC",
        "position" => "fold(position),id DESC",
        "oldest" => "id ASC",
        _ => "id DESC",
    };
    let predicate = "(status='archived')=?1 AND (?2='' OR status=?2)
      AND (?3='' OR instr(fold(company || char(10) || position || char(10) || notes),?3)>0)";
    let query = filter.query.trim().to_lowercase();
    let total = conn.query_row(
        &format!("SELECT count(*) FROM applications WHERE {predicate}"),
        params![filter.archived, filter.status, query],
        |r| r.get(0),
    )?;
    let mut stmt = conn.prepare(&format!(
        "SELECT id,company,position,status,notes FROM applications
        WHERE {predicate} ORDER BY {order} LIMIT 100 OFFSET ?4"
    ))?;
    let rows = stmt.query_map(
        params![filter.archived, filter.status, query, filter.offset],
        |r| {
            Ok(Application {
                id: r.get(0)?,
                company: r.get(1)?,
                position: r.get(2)?,
                status: r.get(3)?,
                notes: r.get(4)?,
            })
        },
    )?;
    Ok(Page {
        items: rows.collect::<rusqlite::Result<_>>()?,
        total,
    })
}

#[tauri::command]
pub async fn list(db: State<'_, Database>, filter: Filter) -> Result<Page, String> {
    with_db(db, |conn| page(conn, filter))
}

#[test]
fn search_filters_before_pagination() {
    let db = Connection::open_in_memory().unwrap();
    let mut db = db;
    super::migrate(&mut db).unwrap();
    db.execute(
        "INSERT INTO applications(company,position) VALUES('Ёлка','Инженер')",
        [],
    )
    .unwrap();
    db.execute_batch(
        "WITH RECURSIVE nums(n) AS (SELECT 1 UNION ALL SELECT n+1 FROM nums WHERE n<101)
      INSERT INTO applications(company,position) SELECT 'A','B' FROM nums;",
    )
    .unwrap();
    let filter = |offset, q: &str| Filter {
        archived: false,
        offset,
        query: q.into(),
        status: "saved".into(),
        sort: "newest".into(),
    };
    assert_eq!(page(&db, filter(0, "ёлКА")).unwrap().total, 1);
    assert_eq!(page(&db, filter(100, "")).unwrap().items.len(), 2);
    assert_eq!(page(&db, filter(0, "%")).unwrap().total, 0);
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
