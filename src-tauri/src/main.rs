#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use rusqlite::Connection;
use std::sync::{Arc, Mutex};
use tauri::Manager;

type Database = Arc<Mutex<Connection>>;

const MIGRATIONS: &[&str] = &[
    include_str!("001_initial.sql"),
    include_str!("002_details.sql"),
    include_str!("003_stages.sql"),
    include_str!("004_archive.sql"),
    include_str!("005_submission.sql"),
    include_str!("006_companies.sql"),
    include_str!("007_offers.sql"),
    include_str!("008_timeline.sql"),
    include_str!("009_reminders.sql"),
    include_str!("010_rescheduling.sql"),
    include_str!("011_labels.sql"),
    include_str!("012_resumes.sql"),
];

fn prepare_connection(db: &Connection) -> rusqlite::Result<()> {
    db.create_scalar_function(
        "fold",
        1,
        rusqlite::functions::FunctionFlags::SQLITE_DETERMINISTIC
            | rusqlite::functions::FunctionFlags::SQLITE_UTF8,
        |ctx| Ok(ctx.get::<String>(0)?.to_lowercase()),
    )?;
    db.pragma_update(None, "foreign_keys", true)
}

fn migrate(db: &mut Connection) -> rusqlite::Result<()> {
    prepare_connection(db)?;
    let tx = db.transaction()?;
    let version = tx.pragma_query_value(None, "user_version", |row| row.get::<_, i32>(0))?;
    let remaining = MIGRATIONS
        .get(version as usize..)
        .ok_or(rusqlite::Error::InvalidQuery)?;
    for sql in remaining {
        tx.execute_batch(sql)?;
    }
    #[cfg(feature = "demo")]
    if version < 12 && app_mode::marker(&tx)? == app_mode::DEV_MARKER {
        demo::enrich_resumes(&tx, true)?;
    }
    tx.commit()
}

mod analytics;
mod app_mode;
mod applications;
mod backups;
mod calendar;
mod companies;
mod dashboard;
mod db_tasks;
#[cfg(feature = "demo")]
mod demo;
mod funnel;
mod offers;
mod reminders;
mod resumes;
mod stages;
mod statuses;
mod storage;
mod timeline;
mod transfer;
mod validation;

fn generated_context() -> tauri::Context<tauri::Wry> {
    tauri::generate_context!()
}

fn main() {
    let mut context = generated_context();
    app_mode::configure(context.config_mut()).expect("Invalid OfferSteps application profile");
    let builder = tauri::Builder::default();
    #[cfg(not(feature = "demo"))]
    let builder = builder.plugin(tauri_plugin_notification::init());
    builder
        .setup(|app| {
            let dir = app.path().app_local_data_dir()?;
            #[cfg(feature = "demo")]
            if dir.file_name().and_then(|n| n.to_str()) != Some(app_mode::DEV_ID) {
                return Err("Invalid DEV data directory".into());
            }
            let mut db = storage::database(&dir)?;
            app_mode::check_database(&db)?;
            migrate(&mut db)?;
            #[cfg(feature = "demo")]
            demo::initialize(&mut db)?;
            app.manage(Arc::new(Mutex::new(db)));
            app.manage(transfer::ImportSlot::default());
            let state = app.state::<Database>();
            reminders::start(
                app.handle().clone(),
                &state.lock().expect("Cannot start reminder scheduler"),
            );
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_mode::app_mode,
            resumes::resume_catalog,
            resumes::save_resume_profile,
            resumes::save_resume_version,
            resumes::import_resume_pdf,
            resumes::export_resume_pdf,
            reminders::reminders,
            reminders::reminder,
            reminders::save_reminder,
            reminders::update_reminder,
            statuses::add_custom_status,
            statuses::custom_statuses,
            applications::list,
            timeline::timeline,
            applications::board,
            applications::change_applications,
            companies::companies,
            companies::company_profile,
            companies::save_company,
            offers::offers,
            offers::save_offer,
            dashboard::dashboard,
            backups::backups,
            transfer::export_data,
            transfer::inspect_import,
            transfer::apply_import,
            applications::application,
            calendar::schedule,
            calendar::schedule_days,
            applications::save,
            applications::remove,
            applications::history,
            stages::stages,
            funnel::funnel,
            funnel::funnel_members,
            funnel::funnel_groups,
            analytics::reports::insights,
            analytics::reports::insight_members,
            analytics::metrics
        ])
        .on_window_event(|window, event| {
            #[cfg(target_os = "macos")]
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let pending = window
                    .try_state::<reminders::Wake>()
                    .is_some_and(|wake| wake.keep_window());
                if pending && window.hide().is_ok() {
                    api.prevent_close();
                }
            }
            if matches!(event, tauri::WindowEvent::Focused(true)) {
                if let Some(wake) = window.try_state::<reminders::Wake>() {
                    wake.notify();
                }
            }
        })
        .build(context)
        .expect("Cannot start OfferSteps")
        .run(|app, event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = event {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            if matches!(event, tauri::RunEvent::Exit) {
                if let Some(wake) = app.try_state::<reminders::Wake>() {
                    wake.stop();
                }
            }
            if matches!(event, tauri::RunEvent::Resumed) {
                if let Some(wake) = app.try_state::<reminders::Wake>() {
                    wake.notify();
                }
            }
        });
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
    db.execute_batch(MIGRATIONS[0]).unwrap();
    db.execute_batch(
        "INSERT INTO applications VALUES(7,'A','B','saved','keep',1);
      INSERT INTO events(application_id,status,created_at) VALUES(7,'saved',1);",
    )
    .unwrap();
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

#[test]
fn each_migration_sets_its_version_and_supports_upgrade() {
    for start in 0..=MIGRATIONS.len() {
        let mut db = Connection::open_in_memory().unwrap();
        for sql in &MIGRATIONS[..start] {
            db.execute_batch(sql).unwrap();
        }
        let version = |db: &Connection| {
            db.pragma_query_value(None, "user_version", |r| r.get::<_, usize>(0))
                .unwrap()
        };
        assert_eq!(version(&db), start);
        migrate(&mut db).unwrap();
        assert_eq!(version(&db), MIGRATIONS.len());
    }
}
