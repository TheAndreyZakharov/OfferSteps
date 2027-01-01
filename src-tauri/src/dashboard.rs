use crate::{calendar, Database};
use rusqlite::Connection;
use serde::Serialize;
use tauri::State;

#[derive(Serialize)]
pub struct Dashboard {
    activity: Vec<(String, u32)>,
    upcoming: Vec<calendar::Entry>,
    recent: Vec<(i64, String, String, String, i64)>,
    active: u32,
    active_jobs: Vec<(i64, String, String, String)>,
    funnel_counts: [u32; 5],
    offers: u32,
    awaiting: u32,
}

pub(super) fn overview(db: &Connection, now: &str) -> rusqlite::Result<Dashboard> {
    const ACTIVE: &str =
        "status NOT IN ('saved','closed','rejected','withdrawn','declined','accepted','silent')";
    let mut jobs=db.prepare(&format!("SELECT id,company,position,status FROM applications WHERE archived=0 AND {ACTIVE} ORDER BY id DESC LIMIT 5"))?;
    let active_jobs = jobs
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let (active, offers, awaiting) = db.query_row(
        &format!(
            "SELECT count(*) FILTER(WHERE {ACTIVE}),
              count(*) FILTER(WHERE status='offer'),count(*) FILTER(WHERE status='waiting')
       FROM applications WHERE archived=0"
        ),
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let mut stmt=db.prepare(
      "WITH RECURSIVE days(day) AS (
          SELECT date(?1,'-13 days') UNION ALL SELECT date(day,'+1 day') FROM days WHERE day<date(?1)
       ), daily AS (
          SELECT coalesce(nullif(applied_on,''),submitted_on) day,count(*) n FROM applications
          WHERE coalesce(nullif(applied_on,''),submitted_on) BETWEEN date(?1,'-13 days') AND date(?1)
          GROUP BY 1
       )
       SELECT days.day,coalesce(daily.n,0) FROM days LEFT JOIN daily USING(day) ORDER BY days.day")?;
    let activity = stmt
        .query_map([now], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut stmt = db.prepare(
        "SELECT a.id,a.company,a.position,e.status,e.created_at FROM events e
       JOIN applications a ON a.id=e.application_id ORDER BY e.created_at DESC,e.id DESC LIMIT 6",
    )?;
    let recent = stmt
        .query_map([], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Dashboard {
        activity,
        active,
        active_jobs,
        funnel_counts: crate::funnel::milestone_counts(db)?,
        offers,
        awaiting,
        recent,
        upcoming: calendar::next(db, now)?,
    })
}

#[tauri::command]
pub async fn dashboard(
    scope: Option<crate::resumes::Scope>,
    db: State<'_, Database>,
) -> Result<Dashboard, String> {
    crate::resumes::read(db, scope, move |db| {
        let now: String = db.query_row(
            "SELECT strftime('%Y-%m-%dT%H:%M','now','localtime')",
            [],
            |r| r.get(0),
        )?;
        overview(db, &now)
    })
    .await
}

#[test]
fn recent_changes_follow_recorded_times_with_stable_ties() {
    let mut db = Connection::open_in_memory().unwrap();
    crate::migrate(&mut db).unwrap();
    db.execute_batch("INSERT INTO applications(company,position) VALUES('Synthetic A','Role'),('Synthetic B','Role');
        INSERT INTO events(application_id,status,created_at) VALUES
        (1,'applied',10),(1,'offer',30),(2,'invited',20),(2,'interviewed',30),(2,'saved',1);").unwrap();
    let view = overview(&db, "2027-01-01T12:00").unwrap();
    assert_eq!(
        view.recent
            .iter()
            .map(|row| (row.3.as_str(), row.4))
            .collect::<Vec<_>>(),
        vec![
            ("interviewed", 30),
            ("offer", 30),
            ("invited", 20),
            ("applied", 10),
            ("saved", 1)
        ]
    );
}

#[test]
fn activity_crosses_year_boundary_and_excludes_finished_meetings() {
    let mut db = Connection::open_in_memory().unwrap();
    crate::migrate(&mut db).unwrap();
    db.execute_batch(
        r#"INSERT INTO applications(company,position,status,applied_on,archived) VALUES
     ('A','X','offer','2026-12-31',0),('B','Y','waiting','2027-01-01',0),
     ('C','Z','offer','2027-01-01',1),('D','Z','saved','',0);
     INSERT INTO events(application_id,status) VALUES (1,'applied'),(1,'offer');
     INSERT INTO stage_versions(application_id,snapshot) VALUES
     (2,'[{"name":"Past","scheduled":"2027-01-01T09:00","state":"scheduled"},
         {"name":"Done","scheduled":"2027-01-01T13:00","state":"passed"},
         {"name":"Next","scheduled":"2027-01-02T12:00","state":"pending"}]');"#,
    )
    .unwrap();
    let data = overview(&db, "2027-01-01T12:00").unwrap();
    assert_eq!((data.active, data.offers, data.awaiting), (2, 1, 1));
    assert_eq!(
        data.active_jobs.iter().map(|a| a.0).collect::<Vec<_>>(),
        [2, 1]
    );
    assert_eq!(data.funnel_counts, [3, 0, 0, 1, 0]);
    assert_eq!(data.activity.len(), 14);
    assert_eq!(data.activity[12].1, 1);
    assert_eq!(data.activity[13].1, 2);
    assert_eq!(data.upcoming.len(), 1);
    assert_eq!(data.recent[0].3, "offer");
}
