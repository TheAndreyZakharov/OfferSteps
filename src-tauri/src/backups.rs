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
    match fs::symlink_metadata(dir) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(entries),
        Ok(m) if m.is_dir() => (),
        Ok(_) => return Err("Invalid backup directory".into()),
        Err(e) => return Err(e.into()),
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
    crate::storage::private_dir(dir)?;
    let mut stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as u64;
    let (path, temp, handle) = loop {
        let path = file(dir, stamp);
        let temp = path.with_extension("partial");
        if !path.try_exists()? {
            match crate::storage::create_file(&temp) {
                Ok(handle) => break (path, temp, handle),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
                Err(e) => return Err(e.into()),
            }
        }
        stamp += 1;
    };
    let result = (|| -> Result<()> {
        let mut target = Connection::open(&temp)?;
        copy(db, &mut target)?;
        check(&target)?;
        drop(target);
        handle.sync_all()?;
        // Atomic, non-overwriting publication, including across multiple app instances.
        fs::hard_link(&temp, path)?;
        Ok(())
    })();
    drop(handle);
    let _ = fs::remove_file(temp);
    result
}

fn check(db: &Connection) -> Result<()> {
    let ok: String = db.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
    if ok != "ok" || db.prepare("PRAGMA foreign_key_check")?.exists([])? {
        return Err("Corrupt snapshot".into());
    }
    Ok(())
}

pub(crate) fn schema(db: &Connection) -> rusqlite::Result<Vec<String>> {
    let mut stmt=db.prepare("SELECT sql FROM sqlite_schema WHERE sql IS NOT NULL AND substr(name,1,7)!='sqlite_' ORDER BY name")?;
    let rows = stmt.query_map([], |r| r.get(0))?;
    rows.collect()
}

fn restore(db: &mut Connection, dir: &Path, timestamp: u64) -> Result<()> {
    if !fs::symlink_metadata(dir)?.is_dir() {
        return Err("Invalid backup directory".into());
    }
    let path = file(&dir.canonicalize()?, timestamp);
    let meta = fs::symlink_metadata(&path)?;
    if !meta.is_file() {
        return Err("Invalid snapshot".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if meta.nlink() != 1 {
            return Err("Snapshot must not be a hard link".into());
        }
    }
    let source = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )?;
    source.pragma_update(None, "trusted_schema", false)?;
    if !crate::app_mode::compatible_snapshots(db, &source)? {
        return Err("Snapshot belongs to a different OfferSteps profile".into());
    }
    let mut staged = Connection::open("")?;
    copy(&source, &mut staged)?;
    staged.pragma_update(None, "trusted_schema", false)?;
    let version: i64 = staged.pragma_query_value(None, "user_version", |r| r.get(0))?;
    let version = usize::try_from(version)
        .ok()
        .filter(|n| (1..=crate::MIGRATIONS.len()).contains(n))
        .ok_or("Unsupported snapshot version")?;
    let template = Connection::open_in_memory()?;
    for sql in &crate::MIGRATIONS[..version] {
        template.execute_batch(sql)?;
    }
    // Compare before running any migrations or queries against restored tables.
    if schema(&template)? != schema(&staged)? {
        return Err("Incompatible snapshot".into());
    }
    check(&staged)?;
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
fn snapshots_cannot_cross_profiles_and_dev_marker_survives_restore() {
    let dir = tempfile::tempdir().unwrap();
    let mut regular = Connection::open_in_memory().unwrap();
    let mut demo = Connection::open_in_memory().unwrap();
    crate::migrate(&mut regular).unwrap();
    crate::migrate(&mut demo).unwrap();
    demo.pragma_update(None, "application_id", crate::app_mode::DEV_MARKER)
        .unwrap();
    demo.execute(
        "INSERT INTO applications(company,position) VALUES('Demo fixture','Original')",
        [],
    )
    .unwrap();
    create(&regular, dir.path()).unwrap();
    let normal = list(dir.path()).unwrap()[0].timestamp;
    create(&demo, dir.path()).unwrap();
    let sample = list(dir.path()).unwrap()[0].timestamp;
    assert_ne!(sample, normal);
    assert!(restore(&mut regular, dir.path(), sample).is_err());
    assert!(restore(&mut demo, dir.path(), normal).is_err());
    demo.execute("UPDATE applications SET position='Edited'", [])
        .unwrap();
    restore(&mut demo, dir.path(), sample).unwrap();
    assert_eq!(
        crate::app_mode::marker(&demo).unwrap(),
        crate::app_mode::DEV_MARKER
    );
    assert_eq!(
        demo.query_row("SELECT position FROM applications", [], |r| r
            .get::<_, String>(0))
            .unwrap(),
        "Original"
    );
}

#[cfg(unix)]
#[test]
fn private_files_and_incompatible_schema_leave_live_data_intact() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!(
        "offersteps-private-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let mut db = crate::storage::database(&dir).unwrap();
    crate::migrate(&mut db).unwrap();
    let backup = dir.join("backups");
    create(&db, &backup).unwrap();
    let stamp = list(&backup).unwrap()[0].timestamp;
    for (path, mode) in [
        (&dir, 0o700),
        (&backup, 0o700),
        (&dir.join("offersteps.sqlite3"), 0o600),
        (&file(&backup, stamp), 0o600),
    ] {
        assert_eq!(
            fs::metadata(path).unwrap().permissions().mode() & 0o777,
            mode
        );
    }
    let old = Connection::open(file(&backup, stamp)).unwrap();
    old.execute("CREATE TABLE unrelated(id INTEGER)", [])
        .unwrap();
    drop(old);
    db.execute(
        "INSERT INTO applications(company,position) VALUES('Synthetic','Current')",
        [],
    )
    .unwrap();
    assert!(restore(&mut db, &backup, stamp).is_err());
    assert_eq!(
        db.query_row("SELECT position FROM applications", [], |r| r
            .get::<_, String>(0))
            .unwrap(),
        "Current"
    );
    assert_eq!(list(&backup).unwrap().len(), 1);
    drop(db);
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

#[test]
fn snapshot_restores_local_pdf_and_stable_assignment_together() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Connection::open_in_memory().unwrap();
    crate::migrate(&mut db).unwrap();
    let pdf = crate::resumes::sample_pdf("Engineering", "v1");
    db.execute_batch("INSERT INTO resume_profiles(id,name) VALUES(4,'Engineering');
        INSERT INTO resume_versions(id,profile_id,label) VALUES(41,4,'v1');
        INSERT INTO applications(company,position,resume,resume_version_id) VALUES('Example','Role','Legacy',41);").unwrap();
    db.execute("UPDATE resume_versions SET pdf=?", [&pdf])
        .unwrap();
    create(&db, dir.path()).unwrap();
    let at = list(dir.path()).unwrap()[0].timestamp;
    db.execute_batch(
        "DELETE FROM applications; DELETE FROM resume_versions; DELETE FROM resume_profiles;",
    )
    .unwrap();
    restore(&mut db, dir.path(), at).unwrap();
    let (id,bytes):(i64,Vec<u8>)=db.query_row("SELECT a.resume_version_id,v.pdf FROM applications a JOIN resume_versions v ON a.resume_version_id=v.id WHERE resume='Legacy'",[],|r|Ok((r.get(0)?,r.get(1)?))).unwrap();
    assert_eq!((id, bytes), (41, pdf));
}
