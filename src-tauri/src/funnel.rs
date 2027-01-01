use crate::Database;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use tauri::State;

// Count recorded milestones independently. A direct offer is not evidence
// of an interview or invitation. Dates belong to the application cohort.
const COHORT: &str = "
WITH history AS (
 SELECT application_id,
   min(CASE WHEN status='applied' THEN id END) AS submission_id,
   min(CASE WHEN status='invited' THEN id END) AS invitation_id,
   max(CASE WHEN status='invited' THEN id END) AS last_invitation_id,
   date(max(CASE WHEN status='invited' THEN created_at END),'unixepoch','localtime') AS last_invitation_day,
   min(CASE WHEN status='interviewed' THEN id END) AS interview_id,
   max(CASE WHEN status='interviewed' THEN id END) AS last_interview_id,
   max(CASE WHEN status IN ('offer','accepted','declined') THEN id END) AS offer_id,
   max(status='invited') AS invited,
   max(status='interviewed') AS interviewed,
   max(status IN ('offer','accepted','declined')) AS offered,
   max(status='accepted') AS accepted
 FROM events GROUP BY application_id
), cohort AS (
 SELECT a.id,a.company,a.position,a.status,a.archived,trim(a.source) source,trim(a.resume) resume,
        coalesce(nullif(a.applied_on,''),a.submitted_on) AS applied,
        h.invitation_id,h.interview_id,h.last_interview_id,h.offer_id,
        CASE WHEN a.applied_on='' AND h.submission_id IS NOT NULL THEN h.last_invitation_id>h.submission_id
             ELSE h.last_invitation_day>=coalesce(nullif(a.applied_on,''),a.submitted_on) END AS submitted_invited,
        coalesce(h.invited,0) invited,coalesce(h.interviewed,0) interviewed,
        coalesce(h.offered,0) offered,coalesce(h.accepted,0) accepted
 FROM applications a LEFT JOIN history h ON a.id=h.application_id
), selected AS (
 SELECT * FROM cohort
 WHERE applied IS NOT NULL AND (?1='' OR applied>=?1) AND (?2='' OR applied<=?2)
 AND (?3 IS NULL OR source=?3) AND (?4 IS NULL OR resume=?4)
)";

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Filter {
    from: String,
    until: String,
    source: Option<String>,
    resume: Option<String>,
    #[serde(rename = "attentionDays")]
    attention_days: Option<u32>,
}

#[derive(Deserialize, Serialize, Debug, Default)]
pub struct Group {
    name: String,
    count: u32,
    offers: u32,
    invited: u32,
}

#[derive(Serialize, Default)]
pub struct Report {
    counts: [u32; 5],
    // Latest 24 non-empty months suffice for any shared 24-calendar-month window.
    trend: Vec<(String, u32, u32)>,
    overlap: [u32; 4],
    source_total: u32,
    resume_total: u32,
    sources: Vec<Group>,
    resumes: Vec<Group>,
    open: u32,
    rejected: u32,
    withdrawn: u32,
    silent: u32,
    progress: Progress,
}

impl Filter {
    fn args(&self) -> [&dyn rusqlite::ToSql; 4] {
        [&self.from, &self.until, &self.source, &self.resume]
    }
}

#[derive(Copy, Clone, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dimension {
    Source,
    Resume,
}

impl Dimension {
    fn query(self, paging: bool) -> String {
        let column = match self {
            Self::Source => "source",
            Self::Resume => "resume",
        };
        let offset = if paging { " OFFSET ?5" } else { "" };
        format!(
            "SELECT {column} name,count(*) n,count(*) FILTER(WHERE offered) offers,
            count(*) FILTER(WHERE invited) invited FROM selected GROUP BY {column}
            ORDER BY n DESC,{column} COLLATE BINARY LIMIT 20{offset}"
        )
    }
    fn initial_page(self) -> String {
        format!("(SELECT json_group_array(json_object('name',name,'count',n,'offers',offers,'invited',invited))
            FROM ({}))",self.query(false))
    }
}

const MILESTONES: &str =
    "count(*),count(*) FILTER(WHERE invited),count(*) FILTER(WHERE interviewed),
    count(*) FILTER(WHERE offered),count(*) FILTER(WHERE accepted)";

pub(super) fn milestone_counts(db: &Connection) -> rusqlite::Result<[u32; 5]> {
    db.query_row(
        &format!("{COHORT} SELECT {MILESTONES} FROM selected"),
        Filter::default().args(),
        |r| Ok([r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?]),
    )
}

const PROGRESS: &str = include_str!("funnel_progress.sql");

#[derive(Serialize, Default)]
struct Progress {
    as_of: String,
    attention_days: u32,
    rows: Vec<ProgressCount>,
}

#[derive(Serialize)]
struct ProgressCount {
    phase: usize,
    bucket: String,
    count: u32,
}

fn as_of(db: &Connection, value: Option<&str>) -> rusqlite::Result<String> {
    match value {
        Some(day) if crate::validation::day(day) => Ok(day.to_owned()),
        Some(_) => Err(rusqlite::Error::InvalidQuery),
        None => db.query_row("SELECT date('now','localtime')", [], |r| r.get(0)),
    }
}
fn threshold(f: &Filter) -> rusqlite::Result<u32> {
    let days = f.attention_days.unwrap_or(14);
    if (1..=365).contains(&days) {
        Ok(days)
    } else {
        Err(rusqlite::Error::InvalidQuery)
    }
}

fn progress(db: &Connection, f: &Filter, today: &str) -> rusqlite::Result<Progress> {
    let days = threshold(f)?;
    let mut stmt=db.prepare(&format!("{COHORT}{PROGRESS} SELECT phase,bucket,count(*) FROM classified GROUP BY phase,bucket ORDER BY phase,bucket"))?;
    let rows = stmt
        .query_map(
            params![f.from, f.until, f.source, f.resume, today, days],
            |r| {
                Ok(ProgressCount {
                    phase: r.get(0)?,
                    bucket: r.get(1)?,
                    count: r.get(2)?,
                })
            },
        )?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(Progress {
        as_of: today.into(),
        attention_days: days,
        rows,
    })
}

#[cfg(test)]
pub(super) fn calculate(db: &Connection, f: &Filter) -> rusqlite::Result<Report> {
    calculate_at(db, f, &as_of(db, None)?)
}

fn calculate_at(db: &Connection, f: &Filter, today: &str) -> rusqlite::Result<Report> {
    let sql=format!("{COHORT} SELECT {MILESTONES},
      count(*) FILTER(WHERE invitation_id<last_interview_id),count(*) FILTER(WHERE interview_id<offer_id),
      count(*) FILTER(WHERE NOT archived AND status NOT IN ('closed','rejected','withdrawn','declined','accepted','silent')),
      count(*) FILTER(WHERE status='rejected'),count(*) FILTER(WHERE status IN ('withdrawn','declined')),
      count(*) FILTER(WHERE status='silent'),count(DISTINCT source),count(DISTINCT resume),{},{},count(*) FILTER(WHERE submitted_invited),
      (SELECT json_group_array(json_array(month,n,o)) FROM (SELECT * FROM (
         SELECT substr(applied,1,7) month,count(*) n,count(*) FILTER(WHERE offered) o
         FROM selected GROUP BY month ORDER BY month DESC LIMIT 24) ORDER BY month))
      FROM selected",Dimension::Source.initial_page(),Dimension::Resume.initial_page());
    db.query_row(&sql, f.args(), |row| {
        let groups = |col| {
            serde_json::from_str(&row.get::<_, String>(col)?)
                .map_err(|_| rusqlite::Error::InvalidQuery)
        };
        let counts = [
            row.get(0)?,
            row.get(1)?,
            row.get(2)?,
            row.get(3)?,
            row.get(4)?,
        ];
        Ok(Report {
            counts,
            trend: serde_json::from_str(&row.get::<_, String>(16)?)
                .map_err(|_| rusqlite::Error::InvalidQuery)?,
            overlap: [row.get(15)?, row.get(5)?, row.get(6)?, counts[4]],
            open: row.get(7)?,
            rejected: row.get(8)?,
            withdrawn: row.get(9)?,
            silent: row.get(10)?,
            source_total: row.get(11)?,
            resume_total: row.get(12)?,
            sources: groups(13)?,
            resumes: groups(14)?,
            progress: Progress::default(),
        })
    })
    .and_then(|mut report| {
        report.progress = progress(db, f, today)?;
        Ok(report)
    })
}

fn groups(
    db: &Connection,
    f: &Filter,
    dimension: Dimension,
    offset: u32,
) -> rusqlite::Result<Vec<Group>> {
    let mut stmt = db.prepare(&format!("{COHORT} {}", dimension.query(true)))?;
    let rows = stmt.query_map(
        params![f.from, f.until, f.source, f.resume, offset],
        |row| {
            Ok(Group {
                name: row.get(0)?,
                count: row.get(1)?,
                offers: row.get(2)?,
                invited: row.get(3)?,
            })
        },
    )?;
    rows.collect()
}

#[tauri::command]
pub async fn funnel_groups(
    db: State<'_, Database>,
    scope: Option<crate::resumes::Scope>,
    filter: Filter,
    dimension: Dimension,
    offset: u32,
) -> Result<Vec<Group>, String> {
    crate::resumes::read(db, scope, move |conn| {
        groups(conn, &filter, dimension, offset)
    })
    .await
}

#[derive(Serialize)]
pub struct Member {
    id: i64,
    company: String,
    position: String,
    applied: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_activity: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    planned_day: Option<String>,
}

fn members(db: &Connection, f: &Filter, step: usize, offset: u32) -> rusqlite::Result<Vec<Member>> {
    let condition = [
        "1",
        "invited",
        "interviewed",
        "offered",
        "accepted",
        "status='silent'",
    ]
    .get(step)
    .ok_or(rusqlite::Error::InvalidQuery)?;
    let mut stmt = db.prepare(&format!(
        "{COHORT} SELECT id,company,position,applied FROM selected
        WHERE {condition} ORDER BY applied DESC,id DESC LIMIT 50 OFFSET ?5"
    ))?;
    let rows = stmt.query_map(params![f.from, f.until, f.source, f.resume, offset], |r| {
        Ok(Member {
            id: r.get(0)?,
            company: r.get(1)?,
            position: r.get(2)?,
            applied: r.get(3)?,
            status: None,
            last_activity: None,
            planned_day: None,
        })
    })?;
    rows.collect()
}

#[tauri::command]
pub async fn funnel(
    db: State<'_, Database>,
    scope: Option<crate::resumes::Scope>,
    as_of: Option<String>,
    filter: Filter,
) -> Result<Report, String> {
    crate::resumes::read(db, scope, move |conn| {
        calculate_at(conn, &filter, &self::as_of(conn, as_of.as_deref())?)
    })
    .await
}

fn progress_members(
    db: &Connection,
    f: &Filter,
    step: usize,
    bucket: &str,
    today: &str,
    offset: u32,
) -> rusqlite::Result<Vec<Member>> {
    if step > 5
        || !matches!(
            bucket,
            "active"
                | "stale"
                | "scheduled"
                | "overdue"
                | "accepted"
                | "rejected"
                | "withdrawn"
                | "silent"
                | "closed"
                | "archived"
                | "unmapped"
        )
    {
        return Err(rusqlite::Error::InvalidQuery);
    }
    let mut stmt=db.prepare(&format!("{COHORT}{PROGRESS}
       SELECT id,company,position,applied,status,nullif(last_activity,''),planned_day FROM classified
       WHERE phase=?7 AND bucket=?8 ORDER BY applied DESC,id DESC LIMIT 50 OFFSET ?9"))?;
    let rows = stmt.query_map(
        params![
            f.from,
            f.until,
            f.source,
            f.resume,
            today,
            threshold(f)?,
            step,
            bucket,
            offset
        ],
        |r| {
            Ok(Member {
                id: r.get(0)?,
                company: r.get(1)?,
                position: r.get(2)?,
                applied: r.get(3)?,
                status: r.get(4)?,
                last_activity: r.get(5)?,
                planned_day: r.get(6)?,
            })
        },
    )?;
    rows.collect()
}

#[tauri::command]
pub async fn funnel_members(
    db: State<'_, Database>,
    scope: Option<crate::resumes::Scope>,
    filter: Filter,
    step: usize,
    offset: u32,
    bucket: Option<String>,
    as_of: Option<String>,
) -> Result<Vec<Member>, String> {
    crate::resumes::read(db, scope, move |conn| match bucket {
        Some(bucket) => progress_members(
            conn,
            &filter,
            step,
            &bucket,
            &self::as_of(conn, as_of.as_deref())?,
            offset,
        ),
        None => members(conn, &filter, step, offset),
    })
    .await
}

#[test]
fn compares_only_recorded_applications_and_distinct_milestones() {
    let mut db = Connection::open_in_memory().unwrap();
    crate::migrate(&mut db).unwrap();
    db.execute_batch("INSERT INTO applications(company,position,status,source,resume,applied_on,archived) VALUES
     ('A','X','accepted',' Board ','A','2026-01-10',1),
     ('B','Y','offer','Board','B','2026-01-11',0),
     ('C','Z','silent','','A','2026-01-12',0),
     ('D','Z','offer','','','',0),
     ('E','W','rejected','','','',0);
     INSERT INTO events(application_id,status) VALUES (1,'invited'),(1,'invited'),(1,'interviewed'),(1,'accepted'),
     (2,'offer'),(3,'silent'),(4,'offer'),(5,'applied'),(5,'rejected');").unwrap();
    let all = calculate(&db, &Filter::default()).unwrap();
    assert_eq!(all.counts, [4, 1, 1, 2, 1]);
    assert_eq!(all.overlap, [1, 1, 1, 1]);
    assert_eq!((all.rejected, all.silent, all.open), (1, 1, 1));
    let f = Filter {
        from: "2026-01-10".into(),
        until: "2026-01-11".into(),
        source: Some("Board".into()),
        resume: None,
        attention_days: None,
    };
    let data = calculate(&db, &f).unwrap();
    assert_eq!(data.counts, [2, 1, 1, 2, 1]);
    assert_eq!(data.sources[0].offers, 2);
    assert_eq!(data.resumes.len(), 2);
    assert_eq!(members(&db, &f, 3, 1).unwrap()[0].company, "A");
    assert_eq!(members(&db, &f, 4, 0).unwrap().len(), 1);
    let empty = Filter {
        resume: Some("Unknown".into()),
        ..f
    };
    assert_eq!(calculate(&db, &empty).unwrap().counts, [0; 5]);
}

#[test]
fn reversed_events_are_not_forward_transitions() {
    let mut db = Connection::open_in_memory().unwrap();
    crate::migrate(&mut db).unwrap();
    db.execute_batch("INSERT INTO applications(company,position,applied_on) VALUES('A','X','2026-01-10');
       INSERT INTO events(application_id,status) VALUES(1,'offer'),(1,'interviewed'),(1,'invited');").unwrap();
    let report = calculate(&db, &Filter::default()).unwrap();
    assert_eq!(report.counts, [1, 1, 1, 1, 0]);
    assert_eq!(report.overlap, [1, 0, 0, 0]);
}

#[test]
fn pages_all_groups_in_stable_count_name_order_without_inflating_totals() {
    let mut db = Connection::open_in_memory().unwrap();
    crate::migrate(&mut db).unwrap();
    db.execute_batch("WITH RECURSIVE seq(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM seq WHERE n<46)
       INSERT INTO applications(company,position,source,resume,applied_on)
       SELECT 'Test','Role',printf('Src %02d',n),'CV','2026-04-01' FROM seq;
       INSERT INTO applications(company,position,source,resume,applied_on) VALUES('X','Y','Src 42','CV','2026-04-02'),('X','Y','','','2026-04-02');").unwrap();
    let f = Filter::default();
    let r = calculate(&db, &f).unwrap();
    assert_eq!(r.counts[0], 48);
    assert_eq!(milestone_counts(&db).unwrap(), r.counts);
    assert_eq!(r.source_total, 47);
    assert_eq!(r.resume_total, 2);
    assert_eq!(r.sources.len(), 20);
    assert_eq!(r.sources[0].name, "Src 42");
    assert_eq!(r.sources[1].name, "");
    let mut names = r.sources.into_iter().map(|g| g.name).collect::<Vec<_>>();
    names.extend(
        groups(&db, &f, Dimension::Source, 20)
            .unwrap()
            .into_iter()
            .map(|g| g.name),
    );
    let last = groups(&db, &f, Dimension::Source, 40).unwrap();
    assert_eq!(last.len(), 7);
    names.extend(last.into_iter().map(|g| g.name));
    let mut expected = vec!["Src 42".to_owned(), String::new()];
    expected.extend((1..=46).filter(|n| *n != 42).map(|n| format!("Src {n:02}")));
    assert_eq!(names, expected);
    assert!(groups(&db, &f, Dimension::Source, 47).unwrap().is_empty());
    let limited = Filter {
        resume: Some("CV".into()),
        ..f
    };
    assert_eq!(calculate(&db, &limited).unwrap().source_total, 46);
    assert_eq!(
        groups(&db, &limited, Dimension::Resume, 0).unwrap()[0].count,
        47
    );
}

#[test]
fn current_phase_counts_are_disjoint_and_drill_down_without_imputing_skips() {
    let mut db = Connection::open_in_memory().unwrap();
    crate::migrate(&mut db).unwrap();
    db.execute_batch(r#"
    INSERT INTO applications(company,position,status,applied_on,source,resume,archived,last_contact) VALUES
       ('Stale','Role','applied','2026-03-01','Board','CV A',0,''),
       ('Recent contact','Role','review','2026-02-01','Board','CV A',0,'2026-03-10'),
       ('Invited','Role','invited','2026-02-01','Board','CV A',0,''),
       ('Upcoming','Role','scheduled','2026-02-01','Board','CV A',0,''),
       ('Past interview','Role','interviewed','2026-02-01','Board','CV A',0,''),
       ('Upcoming offer','Role','offer','2026-02-01','Board','CV B',0,''),
       ('Past offer','Role','offer','2026-02-01','Board','CV B',0,''),
       ('Accepted','Role','accepted','2026-02-01','Board','CV B',1,''),
       ('Rejected','Role','rejected','2026-02-01','Other','CV B',0,''),
       ('Withdrawn','Role','withdrawn','2026-02-01','Other','CV B',0,''),
       ('Silent','Role','silent','2026-02-01','Other','CV B',0,''),
       ('Archive','Role','applied','2026-02-01','Other','CV B',1,''),
       ('Custom','Role','my-status','2026-02-01','Other','CV B',0,''),
       ('Unsubmitted','Role','saved','','Other','CV B',0,''),
       ('Declined','Role','declined','2026-02-01','Other','CV B',0,''),
       ('Closed','Role','closed','2026-02-01','Other','CV B',0,''),
       ('Offer old','Role','offer','2026-02-01','Other','CV B',0,''),
       ('Stage edited','Role','task','2026-02-01','Other','CV B',0,''),
       ('Future contact','Role','review','2026-02-01','Other','CV B',0,'2026-03-20'),
       ('Archive custom','Role','my-status','2026-02-01','Other','CV B',1,''),
       ('Direct offer','Role','offer','2026-03-10','Board','CV B',0,''),
       ('Today','Role','scheduled','2026-02-01','Board','CV B',0,''),
       ('Saved with date','Role','saved','2026-02-01','Board','CV B',0,'');
    INSERT INTO events(application_id,status,created_at) VALUES
       (3,'invited',unixepoch('2026-02-02T12:00','utc')),
       (3,'invited',unixepoch('2026-02-03T12:00','utc')),
       (4,'scheduled',unixepoch('2026-02-03T12:00','utc')),
       (5,'interviewed',unixepoch('2026-02-03T12:00','utc')),
       (6,'offer',unixepoch('2026-02-04T12:00','utc')),
       (7,'offer',unixepoch('2026-02-04T12:00','utc')),
       (8,'accepted',unixepoch('2026-02-04T12:00','utc')),
       (9,'invited',unixepoch('2026-02-04T12:00','utc')),
       (9,'rejected',unixepoch('2026-02-05T12:00','utc')),
       (10,'interviewed',unixepoch('2026-02-04T12:00','utc')),
       (10,'withdrawn',unixepoch('2026-02-05T12:00','utc')),
       (15,'declined',unixepoch('2026-02-04T12:00','utc')),
       (16,'review',unixepoch('2026-02-04T12:00','utc')),
       (16,'closed',unixepoch('2026-02-05T12:00','utc')),
       (17,'offer',unixepoch('2026-02-04T12:00','utc')),
       (20,'offer',unixepoch('2026-02-04T12:00','utc')),
       (20,'my-status',unixepoch('2026-02-05T12:00','utc')),
       (21,'offer',unixepoch('2026-03-10T12:00','utc')),
       (22,'scheduled',unixepoch('2026-02-04T12:00','utc'));
    INSERT INTO stage_versions(application_id,snapshot,created_at) VALUES
       (4,'[{"name":"Meet","state":"scheduled","scheduled":"2026-03-20T10:00"}]',unixepoch('2026-02-03T12:00','utc')),
       (5,'[{"name":"Feedback","state":"pending","scheduled":"2026-03-12T10:00"}]',unixepoch('2026-02-03T12:00','utc')),
       (18,'[{"name":"Task","state":"pending"}]',unixepoch('2026-03-13T12:00','utc')),
       (22,'[{"name":"Today","state":"scheduled","scheduled":"2026-03-15T10:00"}]',unixepoch('2026-02-03T12:00','utc'));
    UPDATE offers SET deadline='2026-03-19' WHERE application_id=6;
    UPDATE offers SET deadline='2026-03-10' WHERE application_id=7;
    "#).unwrap();
    let day = "2026-03-15";
    let f = Filter::default();
    let report = calculate_at(&db, &f, day).unwrap();
    assert_eq!(report.counts[0], 22);
    let expected = [
        (0, "stale", vec![1, 19]),
        (0, "active", vec![2]),
        (0, "silent", vec![11]),
        (0, "archived", vec![12]),
        (0, "closed", vec![16]),
        (1, "stale", vec![3]),
        (1, "scheduled", vec![4, 22]),
        (1, "rejected", vec![9]),
        (2, "overdue", vec![5]),
        (2, "withdrawn", vec![10]),
        (2, "active", vec![18]),
        (3, "scheduled", vec![6]),
        (3, "overdue", vec![7]),
        (3, "withdrawn", vec![15]),
        (3, "stale", vec![17]),
        (3, "archived", vec![20]),
        (3, "active", vec![21]),
        (4, "accepted", vec![8]),
        (5, "unmapped", vec![13, 23]),
    ];
    assert_eq!(report.progress.rows.len(), expected.len());
    let mut all = std::collections::BTreeSet::new();
    for (phase, bucket, ids) in expected {
        let row = report
            .progress
            .rows
            .iter()
            .find(|r| r.phase == phase && r.bucket == bucket)
            .unwrap();
        assert_eq!(row.count as usize, ids.len(), "{phase} {bucket}");
        let mut entries = progress_members(&db, &f, phase, bucket, day, 0)
            .unwrap()
            .into_iter()
            .map(|r| r.id)
            .collect::<Vec<_>>();
        entries.sort_unstable();
        assert_eq!(entries, ids, "{phase} {bucket}");
        assert!(entries.into_iter().all(|id| all.insert(id)));
    }
    assert_eq!(all.len(), 22);
    assert_eq!(report.counts[1], 2); // Direct offers and scheduled statuses do not infer invitations.
    assert_eq!(report.counts[2], 2);
    assert!(report.counts[3] > report.counts[2]); // Skipped recorded milestones can widen the chart.
    let narrowed = Filter {
        from: "2026-03-01".into(),
        source: Some("Board".into()),
        resume: Some("CV A".into()),
        attention_days: Some(30),
        ..Default::default()
    };
    let r = calculate_at(&db, &narrowed, day).unwrap();
    assert_eq!(r.counts[0], 1);
    assert_eq!(
        (r.progress.rows[0].phase, r.progress.rows[0].bucket.as_str()),
        (0, "active")
    );
    assert!(progress_members(&db, &narrowed, 0, "stale", day, 0)
        .unwrap()
        .is_empty());
    assert!(progress_members(&db, &f, 6, "active", day, 0).is_err());
    assert!(progress_members(&db, &f, 0, "unknown", day, 0).is_err());
    assert!(threshold(&Filter {
        attention_days: Some(0),
        ..Default::default()
    })
    .is_err());
}

#[test]
fn current_phase_members_page_stably_for_large_cohorts() {
    let mut db = Connection::open_in_memory().unwrap();
    crate::migrate(&mut db).unwrap();
    db.execute_batch("WITH RECURSIVE seq(n) AS(VALUES(1) UNION ALL SELECT n+1 FROM seq WHERE n<127)
       INSERT INTO applications(company,position,status,applied_on) SELECT 'Test','Role','applied','2026-01-01' FROM seq").unwrap();
    let f = Filter::default();
    let data = calculate_at(&db, &f, "2026-03-15").unwrap();
    assert_eq!(data.progress.rows.len(), 1);
    assert_eq!(data.progress.rows[0].count, 127);
    let a = progress_members(&db, &f, 0, "stale", "2026-03-15", 0).unwrap();
    let b = progress_members(&db, &f, 0, "stale", "2026-03-15", 50).unwrap();
    let c = progress_members(&db, &f, 0, "stale", "2026-03-15", 100).unwrap();
    assert_eq!((a.len(), b.len(), c.len()), (50, 50, 27));
    assert_eq!((a[49].id, b[0].id, b[49].id, c[0].id), (78, 77, 28, 27));
}

#[test]
fn profile_version_cohorts_match_totals_trends_members_and_explicit_no_response() {
    use crate::resumes::{scoped, Scope::*};
    let mut db = Connection::open_in_memory().unwrap();
    crate::migrate(&mut db).unwrap();
    db.execute_batch("INSERT INTO resume_profiles(id,name) VALUES(1,'Engineer'),(2,'Design');
       INSERT INTO resume_versions(id,profile_id,label) VALUES(11,1,'v1'),(12,1,'v2'),(21,2,'v1'),(22,2,'v2');
       INSERT INTO applications(id,company,position,status,resume,resume_version_id,source,applied_on,archived) VALUES
         (1,'A','Other','offer','same text',11,'Board','2026-01-15',1),
         (2,'A','Other','silent','same text',11,'Board','2026-03-20',0),
         (3,'B','Other','invited','same text',12,'Board','2026-03-18',0),
         (4,'B','Other','offer','same text',21,'Board','2026-02-12',0),
         (5,'C','Other','applied','same text',NULL,'Board','2026-03-03',0),
         (6,'D','Other','accepted','same text',11,'Other','2026-03-03',0),
         (7,'E','Other','saved','same text',12,'Board','',0);
       INSERT INTO events(application_id,status,created_at) VALUES
         (1,'offer',unixepoch('2026-01-18')), (1,'offer',unixepoch('2026-01-19')),
         (2,'silent',unixepoch('2026-03-21')), (3,'invited',unixepoch('2026-03-19')),
         (4,'offer',unixepoch('2026-02-15')), (6,'accepted',unixepoch('2026-03-09'));").unwrap();
    let f = Filter {
        source: Some("Board".into()),
        from: "2026-01-10".into(),
        until: "2026-03-23".into(),
        attention_days: Some(30),
        ..Default::default()
    };
    let day = "2026-03-31";
    for (s, ids, offers, silent) in [
        (All, vec![1, 2, 3, 4, 5], vec![1, 4], vec![2]),
        (Unassigned, vec![5], vec![], vec![]),
        (Profile { id: 1 }, vec![1, 2, 3], vec![1], vec![2]),
        (Profile { id: 2 }, vec![4], vec![4], vec![]),
        (Version { id: 11 }, vec![1, 2], vec![1], vec![2]),
        (Version { id: 12 }, vec![3], vec![], vec![]),
        (Version { id: 21 }, vec![4], vec![4], vec![]),
        (Version { id: 22 }, vec![], vec![], vec![]),
        (Version { id: 99 }, vec![], vec![], vec![]),
    ] {
        scoped(&mut db, Some(s), |c| {
            let r = calculate_at(c, &f, day)?;
            assert_eq!(
                (
                    r.counts[0] as usize,
                    r.counts[3] as usize,
                    r.silent as usize
                ),
                (ids.len(), offers.len(), silent.len())
            );
            assert_eq!(r.trend.iter().map(|m| m.1).sum::<u32>(), r.counts[0]);
            assert_eq!(r.trend.iter().map(|m| m.2).sum::<u32>(), r.counts[3]);
            assert_eq!(
                r.progress.rows.iter().map(|r| r.count).sum::<u32>(),
                r.counts[0]
            );
            for (step, subset) in [(0, &ids), (3, &offers), (5, &silent)] {
                let mut actual = members(c, &f, step, 0)?
                    .into_iter()
                    .map(|r| r.id)
                    .collect::<Vec<_>>();
                actual.sort();
                assert_eq!(&actual, subset);
            }
            let reference = crate::analytics::reports::report(
                c,
                &serde_json::from_value(
                    serde_json::json!({"source":"Board","from":"2026-01-10","until":"2026-03-23"}),
                )
                .unwrap(),
            )?;
            assert_eq!(reference["milestones"], serde_json::json!(r.counts));
            assert_eq!(reference["trend"], serde_json::json!(r.trend));
            Ok(())
        })
        .unwrap();
    }
    let march = Filter {
        from: "2026-03-01".into(),
        ..f
    };
    scoped(&mut db, Some(Version { id: 11 }), |c| {
        let report = calculate_at(c, &march, day)?;
        assert_eq!(report.trend, [("2026-03".to_owned(), 1, 0)]);
        assert_eq!(progress_members(c, &march, 0, "silent", day, 0)?[0].id, 2);
        Ok(())
    })
    .unwrap();
}
