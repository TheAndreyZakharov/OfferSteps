#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use rusqlite::Connection;
use std::sync::Mutex;
use tauri::Manager;

type Database = Mutex<Connection>;

fn migrate(db: &mut Connection) -> rusqlite::Result<()> {
    db.create_scalar_function(
        "fold",
        1,
        rusqlite::functions::FunctionFlags::SQLITE_DETERMINISTIC
            | rusqlite::functions::FunctionFlags::SQLITE_UTF8,
        |ctx| Ok(ctx.get::<String>(0)?.to_lowercase()),
    )?;
    db.pragma_update(None, "foreign_keys", true)?;
    let tx = db.transaction()?;
    let version = tx.pragma_query_value(None, "user_version", |row| row.get::<_, i32>(0))?;
    match version {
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
        1..=7 => (),
        _ => return Err(rusqlite::Error::InvalidQuery),
    }
    if version < 2 {
        tx.execute_batch(include_str!("002_details.sql"))?;
    }
    if version < 3 {
        tx.execute_batch(include_str!("003_stages.sql"))?;
    }
    if version < 4 {
        tx.execute_batch(include_str!("004_archive.sql"))?;
    }
    if version < 5 {
        tx.execute_batch(include_str!("005_submission.sql"))?;
    }
    if version < 6 {
        tx.execute_batch(include_str!("006_companies.sql"))?;
    }
    if version < 7 {
        tx.execute_batch(include_str!("007_offers.sql"))?;
    }
    tx.commit()
}

mod analytics;
mod applications;
mod backups;
mod calendar;
mod companies;
mod dashboard;
mod funnel;
mod offers;
mod stages;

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
        .invoke_handler(tauri::generate_handler![
            applications::list,
            applications::board,
            applications::change_applications,
            companies::companies,
            companies::company_profile,
            companies::save_company,
            offers::offers,
            offers::save_offer,
            dashboard::dashboard,
            backups::backups,
            applications::application,
            calendar::schedule,
            applications::save,
            applications::remove,
            applications::history,
            stages::stages,
            funnel::funnel,
            funnel::funnel_members,
            analytics::metrics
        ])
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

#[test]
fn upgrades_first_release_without_losing_history() {
    let mut db = Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE TABLE applications(id INTEGER PRIMARY KEY,company TEXT,position TEXT,status TEXT,notes TEXT,created_at INTEGER);
      CREATE TABLE events(application_id INTEGER,status TEXT,created_at INTEGER);
      INSERT INTO applications VALUES(7,'A','B','saved','keep',1);
      INSERT INTO events VALUES(7,'saved',1);
      PRAGMA user_version=1;").unwrap();
    migrate(&mut db).unwrap();
    assert_eq!(db.query_row("SELECT count(*) FROM applications a JOIN events e ON a.id=e.application_id WHERE notes='keep' AND rating IS NULL AND grade=''",[],|r|r.get::<_,i64>(0)).unwrap(),1);
}

#[test]
fn archive_migration_recovers_last_real_status() {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch(
        "CREATE TABLE applications(id INTEGER PRIMARY KEY,status TEXT);
       CREATE TABLE events(application_id INTEGER,status TEXT);
       INSERT INTO applications VALUES(1,'archived'),(2,'archived'),(3,'closed');
       INSERT INTO events VALUES(1,'saved'),(1,'offer'),(1,'archived'),(2,'archived');",
    )
    .unwrap();
    db.execute_batch(include_str!("004_archive.sql")).unwrap();
    let rows = db
        .prepare("SELECT status,archived FROM applications ORDER BY id")
        .unwrap()
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, bool>(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<Vec<_>>>()
        .unwrap();
    assert_eq!(
        rows,
        vec![
            ("offer".into(), true),
            ("saved".into(), true),
            ("closed".into(), false)
        ]
    );
}

#[test]
fn first_submission_survives_migration_and_later_status_changes() {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch(
        "CREATE TABLE applications(id INTEGER PRIMARY KEY,applied_on TEXT);
        CREATE TABLE events(application_id INTEGER,status TEXT,created_at INTEGER);
        INSERT INTO applications VALUES(1,''),(2,'2026-06-09');
        INSERT INTO events VALUES(1,'applied',86400),(1,'applied',172800);",
    )
    .unwrap();
    db.execute_batch(include_str!("005_submission.sql"))
        .unwrap();
    db.execute_batch("INSERT INTO events VALUES(1,'applied',259200),(2,'applied',86400);")
        .unwrap();
    let correct=db.query_row("SELECT count(*) FROM applications WHERE submitted_on=date(86400,'unixepoch','localtime')",[],|r|r.get::<_,i64>(0)).unwrap();
    assert_eq!(correct, 2);
    assert_eq!(
        db.query_row(
            "SELECT coalesce(nullif(applied_on,''),submitted_on) FROM applications WHERE id=2",
            [],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        "2026-06-09"
    );
}
