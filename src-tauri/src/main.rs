#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use rusqlite::Connection;
use std::sync::Mutex;
use tauri::Manager;

type Database = Mutex<Connection>;

fn migrate(db: &mut Connection) -> rusqlite::Result<()> {
    db.pragma_update(None, "foreign_keys", true)?;
    let tx = db.transaction()?;
    match tx.pragma_query_value(None, "user_version", |row| row.get::<_, i32>(0))? {
        0 => tx.execute_batch(
            "CREATE TABLE applications (
            id INTEGER PRIMARY KEY,
            company TEXT NOT NULL,
            position TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'saved',
            notes TEXT NOT NULL DEFAULT '',
            created_at INTEGER NOT NULL DEFAULT (unixepoch())
        );
        CREATE TABLE events (
            id INTEGER PRIMARY KEY,
            application_id INTEGER NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
            status TEXT NOT NULL,
            created_at INTEGER NOT NULL DEFAULT (unixepoch())
        );
        CREATE INDEX events_application ON events(application_id, id);
        PRAGMA user_version = 1;",
        )?,
        1 => (),
        _ => return Err(rusqlite::Error::InvalidQuery),
    }
    tx.commit()
}

#[tauri::command]
fn count_applications(db: tauri::State<Database>) -> Result<i64, String> {
    db.lock()
        .map_err(|_| "Database unavailable")?
        .query_row("SELECT count(*) FROM applications", [], |row| row.get(0))
        .map_err(|err| err.to_string())
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let dir = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let mut db = Connection::open(dir.join("offersteps.sqlite3"))?;
            migrate(&mut db)?;
            app.manage(Mutex::new(db));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![count_applications])
        .run(tauri::generate_context!())
        .expect("Cannot start OfferSteps");
}

#[test]
fn migration_preserves_existing_records() {
    let mut db = Connection::open_in_memory().unwrap();
    migrate(&mut db).unwrap();
    db.execute(
        "INSERT INTO applications(company,position) VALUES('A','B')",
        [],
    )
    .unwrap();
    migrate(&mut db).unwrap();
    assert_eq!(
        db.query_row("SELECT count(*) FROM applications", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        1
    );
}
