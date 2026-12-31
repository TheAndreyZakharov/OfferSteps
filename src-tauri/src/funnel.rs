use crate::Database;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use tauri::State;

// Count recorded milestones independently. A direct offer is not evidence
// of an interview or invitation. Dates belong to the application cohort.
const COHORT: &str = "
WITH history AS (
 SELECT application_id,
   min(CASE WHEN status='applied' THEN date(created_at,'unixepoch','localtime') END) AS submitted,
   min(CASE WHEN status='invited' THEN id END) AS invitation_id,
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
        coalesce(nullif(a.applied_on,''),h.submitted) AS applied,
        h.invitation_id,h.interview_id,h.last_interview_id,h.offer_id,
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

#[derive(Serialize, Debug, Default)]
struct Group {
    name: String,
    count: u32,
    offers: u32,
    invited: u32,
}

#[derive(Serialize, Default)]
pub struct Report {
    counts: [u32; 5],
    overlap: [u32; 4],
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

pub(super) fn calculate(db: &Connection, f: &Filter) -> rusqlite::Result<Report> {
    use std::collections::HashMap;
    let mut stmt=db.prepare(&format!("{COHORT}
      SELECT source,resume,count(*),count(*) FILTER(WHERE invited),count(*) FILTER(WHERE interviewed),
      count(*) FILTER(WHERE offered),count(*) FILTER(WHERE accepted),
      count(*) FILTER(WHERE invitation_id<last_interview_id),
      count(*) FILTER(WHERE interview_id<offer_id),
      count(*) FILTER(WHERE NOT archived AND status NOT IN ('closed','rejected','withdrawn','declined','accepted','silent')),
      count(*) FILTER(WHERE status='rejected'),
      count(*) FILTER(WHERE status IN ('withdrawn','declined')),
      count(*) FILTER(WHERE status='silent')
      FROM selected GROUP BY source,resume"))?;
    let mut rows = stmt.query(f.args())?;
    let mut report = Report::default();
    let mut sources = HashMap::<String, Group>::new();
    let mut resumes = HashMap::<String, Group>::new();
    while let Some(row) = rows.next()? {
        for (i, amount) in report.counts.iter_mut().enumerate() {
            *amount += row.get::<_, u32>(i + 2)?;
        }
        report.overlap[1] += row.get::<_, u32>(7)?;
        report.overlap[2] += row.get::<_, u32>(8)?;
        report.open += row.get::<_, u32>(9)?;
        report.rejected += row.get::<_, u32>(10)?;
        report.withdrawn += row.get::<_, u32>(11)?;
        report.silent += row.get::<_, u32>(12)?;
        for (index, map) in [&mut sources, &mut resumes].into_iter().enumerate() {
            let name = row.get::<_, String>(index)?;
            let group = map.entry(name.clone()).or_insert_with(|| Group {
                name,
                ..Default::default()
            });
            group.count += row.get::<_, u32>(2)?;
            group.invited += row.get::<_, u32>(3)?;
            group.offers += row.get::<_, u32>(5)?;
        }
    }
    report.overlap[0] = report.counts[1];
    report.overlap[3] = report.counts[4];
    let sorted = |map: HashMap<String, Group>| {
        let mut groups = map.into_values().collect::<Vec<_>>();
        groups.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
        groups
    };
    report.sources = sorted(sources);
    report.resumes = sorted(resumes);
    Ok(report)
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
    let db = db.lock().map_err(|_| "Unavailable")?;
    calculate(&db, &filter).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn funnel_members(
    db: State<'_, Database>,
    filter: Filter,
    step: usize,
    offset: u32,
) -> Result<Vec<Member>, String> {
    let db = db.lock().map_err(|_| "Unavailable")?;
    members(&db, &filter, step, offset).map_err(|e| e.to_string())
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
