use crate::{db_tasks::run_db, Database};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager, State};
#[cfg(not(feature = "demo"))]
use tauri_plugin_notification::NotificationExt;

#[derive(Serialize)]
pub struct Reminder {
    id: i64,
    application: Option<i64>,
    title: String,
    due: String,
    repeat_days: u16,
    done: bool,
    company: Option<String>,
    origin: Option<String>,
}

#[derive(Deserialize)]
pub struct Draft {
    id: Option<i64>,
    application: Option<i64>,
    title: String,
    due: String,
    repeat_days: u16,
}

fn list(db: &Connection, done: bool, offset: u32) -> rusqlite::Result<Vec<Reminder>> {
    let mut stmt = db.prepare(
        "SELECT id,application_id,title,due,repeat_days,done,company,origin
        FROM visible_reminders WHERE done=?1 ORDER BY due,id LIMIT 51 OFFSET ?2",
    )?;
    let rows = stmt.query_map(params![done, offset], read)?;
    rows.collect()
}

fn read(r: &rusqlite::Row<'_>) -> rusqlite::Result<Reminder> {
    Ok(Reminder {
        id: r.get(0)?,
        application: r.get(1)?,
        title: r.get(2)?,
        due: r.get(3)?,
        repeat_days: r.get(4)?,
        done: r.get(5)?,
        company: r.get(6)?,
        origin: r.get(7)?,
    })
}

#[tauri::command]
pub async fn reminder(db: State<'_, Database>, id: i64) -> Result<Reminder, String> {
    run_db(db, move |conn| {
        conn.query_row(
        "SELECT id,application_id,title,due,repeat_days,done,company,origin FROM visible_reminders WHERE id=? AND origin IS NULL",
        [id],read)
    }).await
}

fn store(db: &Connection, item: Draft) -> rusqlite::Result<()> {
    let title = item.title.trim();
    if !crate::validation::label(title, 512)
        || !crate::validation::minute(&item.due)
        || item.repeat_days > 365
    {
        return Err(rusqlite::Error::InvalidQuery);
    }
    if let Some(id) = item.id {
        if db.execute(
            "UPDATE reminders SET title=?,due=?,repeat_days=?,done=0,notified=0
            WHERE id=? AND origin IS NULL",
            params![title, item.due, item.repeat_days, id],
        )? == 0
        {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
    } else {
        db.execute(
            "INSERT INTO reminders(application_id,title,due,repeat_days) VALUES(?,?,?,?)",
            params![item.application, title, item.due, item.repeat_days],
        )?;
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Complete,
    Reopen,
    Delete,
}

fn update(db: &Connection, id: i64, action: Action) -> rusqlite::Result<()> {
    let sql = match action {
        Action::Complete => "UPDATE reminders SET done=1 WHERE id=?",
        Action::Reopen => "UPDATE reminders SET done=0,notified=0 WHERE id=?",
        Action::Delete => "DELETE FROM reminders WHERE id=? AND origin IS NULL",
    };
    if db.execute(sql, [id])? == 0 {
        return Err(rusqlite::Error::QueryReturnedNoRows);
    }
    Ok(())
}

#[tauri::command]
pub async fn reminders(
    scope: Option<crate::resumes::Scope>,
    db: State<'_, Database>,
    done: bool,
    offset: u32,
) -> Result<Vec<Reminder>, String> {
    crate::resumes::read(db, scope, move |db| list(db, done, offset)).await
}
#[tauri::command]
pub async fn save_reminder(db: State<'_, Database>, item: Draft) -> Result<(), String> {
    run_db(db, move |db| store(db, item)).await
}
#[tauri::command]
pub async fn update_reminder(
    db: State<'_, Database>,
    id: i64,
    action: Action,
) -> Result<(), String> {
    run_db(db, move |db| update(db, id, action)).await
}

// Consume missed repeats once, then advance to the next local occurrence.
fn tick(db: &mut Connection, now: &str) -> rusqlite::Result<(u32, Option<u64>)> {
    let tx = db.transaction()?;
    let fired=tx.execute(
        "UPDATE reminders SET notified=(repeat_days=0),
          due=CASE WHEN repeat_days=0 THEN due ELSE
            strftime('%Y-%m-%dT%H:%M',due,'+'||((CAST((julianday(?1)-julianday(due))/repeat_days AS INTEGER)+1)*repeat_days)||' days') END
         WHERE id IN (SELECT id FROM visible_reminders WHERE done=0 AND notified=0 AND due<=?1)",[now])?;
    let delay = tx
        .query_row(
            "SELECT max(1,unixepoch(due,'utc')-unixepoch(?1,'utc'))
       FROM visible_reminders WHERE done=0 AND notified=0 ORDER BY due LIMIT 1",
            [now],
            |r| r.get(0),
        )
        .optional()?;
    tx.commit()?;
    Ok((fired as u32, delay))
}

pub struct Wake {
    signal: mpsc::SyncSender<()>,
    running: Arc<AtomicBool>,
    #[cfg(target_os = "macos")]
    pending: Arc<AtomicBool>,
}
impl Wake {
    pub fn notify(&self) {
        let _ = self.signal.try_send(());
    }
    pub fn stop(&self) {
        self.running.store(false, Ordering::Release);
        self.notify();
    }
    #[cfg(target_os = "macos")]
    pub fn keep_window(&self) -> bool {
        self.pending.load(Ordering::Acquire)
    }
}

pub fn start(app: AppHandle, db: &Connection) {
    let (send, receive) = mpsc::sync_channel(1);
    let running = Arc::new(AtomicBool::new(true));
    let pending = Arc::new(AtomicBool::new(true));
    app.manage(Wake {
        signal: send.clone(),
        running: running.clone(),
        #[cfg(target_os = "macos")]
        pending: pending.clone(),
    });
    let dirty = pending.clone();
    db.update_hook(Some(move |_, _: &str, table: &str, _| {
        if matches!(
            table,
            "applications" | "reminders" | "stage_versions" | "offers"
        ) {
            // Until the worker recomputes, closing should hide rather than miss an alert.
            dirty.store(true, Ordering::Release);
            let _ = send.try_send(());
        }
    }));
    std::thread::spawn(move || {
        while running.load(Ordering::Acquire) {
            let result = (|| -> rusqlite::Result<_> {
                let state = app.state::<Database>();
                let mut db = state.lock().map_err(|_| rusqlite::Error::InvalidQuery)?;
                let now: String = db.query_row(
                    "SELECT strftime('%Y-%m-%dT%H:%M:%S','now','localtime')",
                    [],
                    |r| r.get(0),
                )?;
                let result = tick(&mut db, &now)?;
                pending.store(result.1.is_some(), Ordering::Release);
                Ok(result)
            })();
            let (count, delay) = result.unwrap_or((0, Some(60)));
            if count > 0 {
                #[cfg(not(feature = "demo"))]
                let _ = app
                    .notification()
                    .builder()
                    .title("OfferSteps")
                    .body(format!("🔔 {count}"))
                    .show();
                let _ = app.emit("reminders-due", count);
            }
            match delay {
                Some(seconds) => {
                    if matches!(
                        receive.recv_timeout(Duration::from_secs(seconds)),
                        Err(mpsc::RecvTimeoutError::Disconnected)
                    ) {
                        break;
                    }
                }
                None => {
                    if receive.recv().is_err() {
                        break;
                    }
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn db() -> Connection {
        let mut db = Connection::open_in_memory().unwrap();
        crate::migrate(&mut db).unwrap();
        db.execute(
            "INSERT INTO applications(company,position,status) VALUES('A','Dev','offer')",
            [],
        )
        .unwrap();
        db
    }
    #[test]
    fn skips_missed_repeats_without_duplicate_alerts() {
        let mut db = db();
        for days in [0, 7] {
            store(
                &db,
                Draft {
                    id: None,
                    application: None,
                    title: "Prepare".into(),
                    due: "2026-12-31T10:00".into(),
                    repeat_days: days,
                },
            )
            .unwrap();
        }
        assert_eq!(tick(&mut db, "2026-12-31T09:59:00").unwrap(), (0, Some(60)));
        assert_eq!(tick(&mut db, "2027-01-15T11:00:00").unwrap().0, 2);
        assert_eq!(tick(&mut db, "2027-01-15T11:01:00").unwrap().0, 0);
        let tasks = list(&db, false, 0).unwrap();
        assert_eq!(tasks[1].due, "2027-01-21T10:00");
        update(&db, tasks[1].id, Action::Complete).unwrap();
        assert_eq!(tick(&mut db, "2027-02-01T11:01:00").unwrap(), (0, None));
    }
    #[test]
    fn automatic_reminders_follow_stage_and_offer_edits() {
        let db = db();
        db.execute_batch(
            r#"INSERT INTO events(application_id,status) VALUES(1,'offer');
            UPDATE offers SET deadline='2099-07-01';
            INSERT INTO stage_versions(application_id,snapshot) VALUES
            (1,'[{"key":"a","name":"HR","scheduled":"2099-06-01T13:00","state":"scheduled"}]'),
            (1,'[{"key":"a","name":"HR","scheduled":"2099-06-02T13:00","state":"scheduled"}]');"#,
        )
        .unwrap();
        let tasks = list(&db, false, 0).unwrap();
        assert_eq!(tasks.len(), 2);
        assert_eq!(tasks[0].due, "2099-06-02T12:00");
        assert_eq!(tasks[1].due, "2099-07-01T09:00");
        db.execute_batch(
            "UPDATE applications SET status='accepted';
          INSERT INTO stage_versions(application_id,snapshot) VALUES(1,'[]');",
        )
        .unwrap();
        assert!(list(&db, false, 0).unwrap().is_empty());
    }
}

#[test]
fn moving_interview_into_past_removes_obsolete_future_alert() {
    let mut db = Connection::open_in_memory().unwrap();
    crate::migrate(&mut db).unwrap();
    db.execute_batch(
        r#"INSERT INTO applications(company,position) VALUES('A','Role');
         INSERT INTO stage_versions(application_id,snapshot) VALUES
         (1,'[{"key":"a","name":"HR","scheduled":"2099-07-01T13:00","state":"scheduled"}]');"#,
    )
    .unwrap();
    assert_eq!(list(&db, false, 0).unwrap().len(), 1);
    db.execute_batch(
        r#"INSERT INTO stage_versions(application_id,snapshot) VALUES
         (1,'[{"key":"a","name":"HR","scheduled":"2001-07-01T13:00","state":"scheduled"}]');"#,
    )
    .unwrap();
    assert!(list(&db, false, 0).unwrap().is_empty());
}
