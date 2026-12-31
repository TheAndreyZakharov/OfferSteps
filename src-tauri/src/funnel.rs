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
    overlap: [u32; 4],
    source_total: u32,
    resume_total: u32,
    sources: Vec<Group>,
    resumes: Vec<Group>,
    open: u32,
    rejected: u32,
    withdrawn: u32,
    silent: u32,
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

pub(super) fn calculate(db: &Connection, f: &Filter) -> rusqlite::Result<Report> {
    let sql=format!("{COHORT} SELECT {MILESTONES},
      count(*) FILTER(WHERE invitation_id<last_interview_id),count(*) FILTER(WHERE interview_id<offer_id),
      count(*) FILTER(WHERE NOT archived AND status NOT IN ('closed','rejected','withdrawn','declined','accepted','silent')),
      count(*) FILTER(WHERE status='rejected'),count(*) FILTER(WHERE status IN ('withdrawn','declined')),
      count(*) FILTER(WHERE status='silent'),count(DISTINCT source),count(DISTINCT resume),{},{},count(*) FILTER(WHERE submitted_invited)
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
            overlap: [row.get(15)?, row.get(5)?, row.get(6)?, counts[4]],
            open: row.get(7)?,
            rejected: row.get(8)?,
            withdrawn: row.get(9)?,
            silent: row.get(10)?,
            source_total: row.get(11)?,
            resume_total: row.get(12)?,
            sources: groups(13)?,
            resumes: groups(14)?,
        })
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
    filter: Filter,
    dimension: Dimension,
    offset: u32,
) -> Result<Vec<Group>, String> {
    crate::db_tasks::run_db(db, move |conn| groups(conn, &filter, dimension, offset)).await
}

#[derive(Serialize)]
pub struct Member {
    id: i64,
    company: String,
    position: String,
    applied: String,
}

fn members(db: &Connection, f: &Filter, step: usize, offset: u32) -> rusqlite::Result<Vec<Member>> {
    let condition = ["1", "invited", "interviewed", "offered", "accepted"]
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
        })
    })?;
    rows.collect()
}

#[tauri::command]
pub async fn funnel(db: State<'_, Database>, filter: Filter) -> Result<Report, String> {
    crate::db_tasks::run_db(db, move |conn| calculate(conn, &filter)).await
}

#[tauri::command]
pub async fn funnel_members(
    db: State<'_, Database>,
    filter: Filter,
    step: usize,
    offset: u32,
) -> Result<Vec<Member>, String> {
    crate::db_tasks::run_db(db, move |conn| members(conn, &filter, step, offset)).await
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
