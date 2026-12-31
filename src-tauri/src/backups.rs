use crate::Database;
use rusqlite::{backup::Backup, Connection, OpenFlags};
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Serialize)]
pub struct Snapshot {
    timestamp: u64,
    bytes: u64,
}

fn file(dir: &Path, timestamp: u64) -> PathBuf {
    dir.join(format!("offersteps-{timestamp}.sqlite3"))
}

fn list(dir: &Path) -> Result<Vec<Snapshot>> {
    let mut entries = Vec::new();
    if !dir.exists() {
        return Ok(entries);
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let name = entry.file_name();
        if let Some(timestamp) = name
            .to_str()
            .and_then(|s| s.strip_prefix("offersteps-"))
            .and_then(|s| s.strip_suffix(".sqlite3"))
            .and_then(|s| s.parse::<u64>().ok())
        {
            if file(dir, timestamp) == entry.path() {
                entries.push(Snapshot {
                    timestamp,
                    bytes: entry.metadata()?.len(),
                });
            }
        }
    }
    entries.sort_by_key(|s| std::cmp::Reverse(s.timestamp));
    Ok(entries)
}

fn copy(source: &Connection, target: &mut Connection) -> Result<()> {
    let backup = Backup::new(source, target)?;
    if !matches!(backup.step(-1)?, rusqlite::backup::StepResult::Done) {
        return Err("Database busy".into());
    }
    Ok(())
}

fn create(db: &Connection, dir: &Path) -> Result<()> {
    fs::create_dir_all(dir)?;
    let mut stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as u64;
    while file(dir, stamp).try_exists()? {
        stamp += 1
    }
    let path = file(dir, stamp);
    let temp = path.with_extension("partial");
    fs::File::create_new(&temp)?;
    let result = (|| -> Result<()> {
        let mut target = Connection::open(&temp)?;
        copy(db, &mut target)?;
        check(&target)?;
        drop(target);
        fs::rename(&temp, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

fn check(db: &Connection) -> Result<()> {
    let ok: String = db.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
    if ok != "ok" || db.prepare("PRAGMA foreign_key_check")?.exists([])? {
        return Err("Corrupt snapshot".into());
    }
    Ok(())
}

fn schema(db: &Connection) -> rusqlite::Result<Vec<String>> {
    let mut stmt=db.prepare("SELECT sql FROM sqlite_schema WHERE sql IS NOT NULL AND name NOT LIKE 'sqlite_%' ORDER BY name")?;
    let rows = stmt.query_map([], |r| r.get(0))?;
    rows.collect()
}

fn restore(db: &mut Connection, dir: &Path, timestamp: u64) -> Result<()> {
    let path = file(dir, timestamp);
    if !fs::symlink_metadata(&path)?.is_file() {
        return Err("Invalid snapshot".into());
    }
    let source = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    source.pragma_update(None, "trusted_schema", false)?;
    let mut staged = Connection::open("")?;
    copy(&source, &mut staged)?;
    staged.pragma_update(None, "trusted_schema", false)?;
    check(&staged)?;
    let version: i64 = staged.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if version < 1 {
        return Err("Unknown database".into());
    }
    crate::migrate(&mut staged)?;
    if schema(db)? != schema(&staged)? {
        return Err("Incompatible snapshot".into());
    }
    check(&staged)?;
    create(db, dir)?;
    copy(&staged, db)
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    List,
    Create,
    Restore,
}

#[tauri::command]
pub async fn backups(
    app: AppHandle,
    action: Action,
    timestamp: Option<u64>,
) -> std::result::Result<Vec<Snapshot>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let run = || -> Result<Vec<Snapshot>> {
            let dir = app.path().app_local_data_dir()?.join("backups");
            let state = app.state::<Database>();
            let mut db = state.lock().map_err(|_| "Unavailable")?;
            match action {
                Action::List => (),
                Action::Create => create(&db, &dir)?,
                Action::Restore => {
                    restore(&mut db, &dir, timestamp.ok_or("Missing timestamp")?)?;
                    app.state::<crate::reminders::Wake>().notify()
                }
            }
            list(&dir)
        };
        run().map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[test]
fn restores_data_and_keeps_a_recovery_point() {
    let dir = std::env::temp_dir().join(format!(
        "offersteps-test-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let mut db = Connection::open_in_memory().unwrap();
    crate::migrate(&mut db).unwrap();
    db.execute(
        "INSERT INTO applications(company,position) VALUES('Sample','A')",
        [],
    )
    .unwrap();
    create(&db, &dir).unwrap();
    let stamp = list(&dir).unwrap()[0].timestamp;
    db.execute("DELETE FROM applications", []).unwrap();
    fs::write(file(&dir, 1), b"invalid").unwrap();
    assert!(restore(&mut db, &dir, 1).is_err());
    let count = |db: &Connection| {
        db.query_row("SELECT count(*) FROM applications", [], |r| {
            r.get::<_, i64>(0)
        })
        .unwrap()
    };
    assert_eq!(count(&db), 0);
    restore(&mut db, &dir, stamp).unwrap();
    assert_eq!(count(&db), 1);
    let recovery = list(&dir).unwrap()[0].timestamp;
    assert_ne!(recovery, stamp);
    restore(&mut db, &dir, recovery).unwrap();
    assert_eq!(count(&db), 0);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn restores_v4_without_mutating_original_snapshot() {
    let dir = std::env::temp_dir().join(format!(
        "offersteps-upgrade-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let mut db = Connection::open_in_memory().unwrap();
    crate::migrate(&mut db).unwrap();
    let path = file(&dir, 10);
    let old = Connection::open(&path).unwrap();
    for sql in &crate::MIGRATIONS[..4] {
        old.execute_batch(sql).unwrap();
    }
    old.execute_batch(
        "INSERT INTO applications(company,position,status) VALUES('Sample','Engineer','accepted');
         INSERT INTO events(application_id,status,created_at) VALUES
            (1,'applied',1700000000),(1,'offer',1700001000),(1,'accepted',1700002000);",
    )
    .unwrap();
    drop(old);
    let original = fs::read(&path).unwrap();
    restore(&mut db, &dir, 10).unwrap();
    let ok:bool=db.query_row("SELECT submitted_on=date(1700000000,'unixepoch','localtime') FROM applications WHERE id=1",[],|r|r.get(0)).unwrap();
    assert!(ok);
    let offers: i64 = db
        .query_row(
            "SELECT count(*) FROM offers WHERE application_id=1 AND salary IS NULL",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(offers, 1);
    assert_eq!(fs::read(&path).unwrap(), original);
    fs::remove_dir_all(dir).unwrap();
}
