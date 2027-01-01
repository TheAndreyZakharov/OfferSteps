use super::Database;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use tauri::State;

#[derive(Serialize, Deserialize)]
pub struct Application {
    id: Option<i64>,
    company: String,
    position: String,
    status: String,
    notes: String,
    #[serde(default)]
    archived: bool,
    #[serde(default)]
    details: Details,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Details {
    tags: String,
    grade: String,
    url: String,
    description: String,
    source: String,
    applied_on: String,
    resume: String,
    #[serde(
        default,
        deserialize_with = "crate::resumes::assignment",
        skip_serializing_if = "Option::is_none"
    )]
    resume_version_id: Option<Option<i64>>,
    salary_min: Option<i64>,
    salary_max: Option<i64>,
    expected: Option<i64>,
    currency: String,
    work_mode: String,
    location: String,
    recruiter: String,
    last_contact: String,
    rating: Option<i64>,
    company_rating: Option<i64>,
    outcome: String,
    reason: String,
}
use crate::db_tasks::run_db;

#[derive(Deserialize)]
pub struct Filter {
    archived: bool,
    offset: u32,
    query: String,
    status: String,
    sort: String,
}

#[derive(Serialize)]
pub struct Page {
    items: Vec<Summary>,
    total: i64,
}

#[derive(Serialize)]
struct Summary {
    id: i64,
    company: String,
    position: String,
    status: String,
    details: SummaryDetails,
    passed: u32,
    total: u32,
    current: Option<String>,
}

#[derive(Serialize)]
struct SummaryDetails {
    grade: String,
    location: String,
    source: String,
    resume: String,
    resume_version_id: Option<i64>,
    rating: Option<i64>,
    recruiter: String,
    applied_on: String,
}

fn summary(r: &rusqlite::Row<'_>) -> rusqlite::Result<Summary> {
    Ok(Summary {
        id: r.get(0)?,
        company: r.get(1)?,
        position: r.get(2)?,
        status: r.get(3)?,
        details: SummaryDetails {
            grade: r.get(4)?,
            location: r.get(5)?,
            source: r.get(6)?,
            resume: r.get(7)?,
            resume_version_id: r.get(14)?,
            rating: r.get(8)?,
            recruiter: r.get(9)?,
            applied_on: r.get(10)?,
        },
        passed: r.get(11)?,
        total: r.get(12)?,
        current: r.get(13)?,
    })
}

fn page(conn: &Connection, filter: Filter) -> rusqlite::Result<Page> {
    let order = match filter.sort.as_str() {
        "company" => "fold(company),id DESC",
        "position" => "fold(position),id DESC",
        "rating" => "rating DESC,id DESC",
        "applied_on" => "coalesce(nullif(applied_on,''),submitted_on) DESC,id DESC",
        "group_company" => "fold(company),company,id DESC",
        "group_source" => "fold(source),source,id DESC",
        "group_status" => "status,id DESC",
        "oldest" => "id ASC",
        _ => "id DESC",
    };
    let predicate = "archived=?1 AND (?2='' OR status=?2)
      AND (?3='' OR instr(fold(company || char(10) || position || char(10) || notes || char(10) || source || char(10) || location || char(10) || recruiter || char(10) || grade || char(10) || tags),?3)>0)";
    let query = filter.query.trim().to_lowercase();
    let total = conn.query_row(
        &format!("SELECT count(*) FROM applications WHERE {predicate}"),
        params![filter.archived, filter.status, query],
        |r| r.get(0),
    )?;
    let page_order = order
        .replace(
            "coalesce(nullif(applied_on,''),submitted_on)",
            "display_date",
        )
        .replace("id DESC", "a.id DESC")
        .replace("id ASC", "a.id ASC");
    let mut stmt = conn.prepare(&summary_query(predicate, order, &page_order, "100", "?4"))?;
    let rows = stmt.query_map(
        params![filter.archived, filter.status, query, filter.offset],
        summary,
    )?;
    Ok(Page {
        items: rows.collect::<rusqlite::Result<_>>()?,
        total,
    })
}

#[tauri::command]
pub async fn list(
    scope: Option<crate::resumes::Scope>,
    db: State<'_, Database>,
    filter: Filter,
) -> Result<Page, String> {
    crate::resumes::read(db, scope, move |conn| page(conn, filter)).await
}

#[test]
fn search_filters_before_pagination() {
    let db = Connection::open_in_memory().unwrap();
    let mut db = db;
    super::migrate(&mut db).unwrap();
    db.execute(
        "INSERT INTO applications(company,position) VALUES('Ёлка','Инженер')",
        [],
    )
    .unwrap();
    db.execute_batch(
        "WITH RECURSIVE nums(n) AS (SELECT 1 UNION ALL SELECT n+1 FROM nums WHERE n<101)
      INSERT INTO applications(company,position) SELECT 'A','B' FROM nums;",
    )
    .unwrap();
    let filter = |offset, q: &str| Filter {
        archived: false,
        offset,
        query: q.into(),
        status: "saved".into(),
        sort: "newest".into(),
    };
    assert_eq!(page(&db, filter(0, "ёлКА")).unwrap().total, 1);
    assert_eq!(page(&db, filter(100, "")).unwrap().items.len(), 2);
    assert_eq!(page(&db, filter(0, "%")).unwrap().total, 0);
}

fn write(
    conn: &mut Connection,
    item: Application,
    stages: Option<StageEdit>,
) -> rusqlite::Result<i64> {
    let tx = conn.transaction()?;
    let id = write_row(&tx, item, stages)?;
    tx.commit()?;
    Ok(id)
}

pub(crate) fn write_row(
    tx: &rusqlite::Transaction,
    item: Application,
    stages: Option<StageEdit>,
) -> rusqlite::Result<i64> {
    use crate::validation::{bounded, day, label, tags};
    let d = &item.details;
    let canonical_tags = tags(&d.tags)?;
    if !label(item.company.trim(), 512)
        || !label(item.position.trim(), 512)
        || !bounded(&item.notes, 1_048_576)
        || [&d.applied_on, &d.last_contact]
            .into_iter()
            .any(|s| !s.is_empty() && !day(s))
        || [d.salary_min, d.salary_max, d.expected]
            .into_iter()
            .flatten()
            .any(|v| !(0..=999_999_999_999).contains(&v))
        || [
            &d.grade,
            &d.url,
            &d.source,
            &d.resume,
            &d.currency,
            &d.work_mode,
            &d.location,
            &d.outcome,
        ]
        .into_iter()
        .any(|s| !bounded(s, 8192))
        || [&d.description, &d.recruiter, &d.reason]
            .into_iter()
            .any(|s| !bounded(s, 1_048_576))
    {
        return Err(rusqlite::Error::InvalidQuery);
    }
    if !crate::statuses::BUILTIN.contains(&item.status.as_str()) {
        crate::statuses::register(tx, &item.status)?;
    }
    let values = params![
        item.company.trim(),
        item.position.trim(),
        item.status,
        item.notes
    ];
    let (id, changed, was_archived) = if let Some(id) = item.id {
        let (old, was_archived): (String, bool) = tx.query_row(
            "SELECT status,archived FROM applications WHERE id=?",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        tx.execute(
            "UPDATE applications SET company=?,position=?,status=?,notes=? WHERE id=?",
            params![
                item.company.trim(),
                item.position.trim(),
                item.status,
                item.notes,
                id
            ],
        )?;
        (id, old != item.status, was_archived)
    } else {
        tx.execute(
            "INSERT INTO applications(company,position,status,notes) VALUES(?,?,?,?)",
            values,
        )?;
        (tx.last_insert_rowid(), true, false)
    };
    if let Some(version) = item.details.resume_version_id {
        crate::resumes::assign(tx, id, version)?;
    }
    let d = item.details;
    tx.execute("UPDATE applications SET grade=?,url=?,description=?,source=?,applied_on=?,resume=?,salary_min=?,salary_max=?,expected=?,currency=?,work_mode=?,location=?,recruiter=?,last_contact=?,rating=?,company_rating=?,outcome=?,reason=?,archived=?,tags=? WHERE id=?",
        params![d.grade,d.url,d.description,d.source,d.applied_on,d.resume,d.salary_min,d.salary_max,d.expected,d.currency,d.work_mode,d.location,d.recruiter,d.last_contact,d.rating,d.company_rating,d.outcome,d.reason,item.archived,canonical_tags,id])?;
    if changed {
        tx.execute(
            "INSERT INTO events(application_id,status) VALUES(?,?)",
            params![id, item.status],
        )?;
    }
    if was_archived != item.archived {
        let event = if item.archived {
            "archived"
        } else {
            "restored"
        };
        tx.execute(
            "INSERT INTO events(application_id,status) VALUES(?,?)",
            params![id, event],
        )?;
    }
    if let Some(edit) = stages {
        super::stages::record(tx, id, &edit.items, edit.version)?;
    }
    Ok(id)
}

#[derive(Deserialize)]
pub struct StageEdit {
    version: i64,
    items: Vec<super::stages::Stage>,
}

#[tauri::command]
pub async fn save(
    db: State<'_, Database>,
    item: Application,
    stages: Option<StageEdit>,
) -> Result<i64, String> {
    run_db(db, move |conn| write(conn, item, stages)).await
}

#[tauri::command]
pub async fn remove(db: State<'_, Database>, id: i64) -> Result<(), String> {
    run_db(db, move |conn| {
        conn.execute("DELETE FROM applications WHERE id=?", [id])
            .map(|_| ())
    })
    .await
}

#[tauri::command]
pub async fn history(
    db: State<'_, Database>,
    id: i64,
    offset: Option<u32>,
) -> Result<Vec<(i64, String)>, String> {
    run_db(db, move |conn| {
        let mut stmt = conn.prepare(
            "SELECT created_at,status FROM events WHERE application_id=? ORDER BY id DESC LIMIT 101 OFFSET ?",
        )?;
        let rows = stmt.query_map(params![id, offset.unwrap_or(0)], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?;
        rows.collect()
    }).await
}

#[test]
fn custom_fields_and_stage_feedback_roundtrip_without_partial_writes() {
    let mut db = Connection::open_in_memory().unwrap();
    super::migrate(&mut db).unwrap();
    let app = |id: Option<i64>, day: &str| {
        serde_json::from_value::<Application>(serde_json::json!({
            "id":id,"company":"Demo","position":"Role","status":"Portfolio review","notes":"",
            "details":{"tags":"Remote, remote, Senior","applied_on":day}
        }))
        .unwrap()
    };
    let stages = |when: &str| {
        serde_json::from_value::<StageEdit>(serde_json::json!({
        "version":0,"items":[{"key":"one","name":"Screen","state":"passed","kind":"interview",
            "interview_rating":5,"preparation":4,"rating":3,"scheduled":when,"feedback_at":"2028-02-29T15:00"}]
    })).unwrap()
    };
    let id = write(
        &mut db,
        app(None, "2028-02-29"),
        Some(stages("2028-02-29T14:00")),
    )
    .unwrap();
    assert!(write(&mut db, app(None, "2027-02-29"), None).is_err());
    assert!(write(&mut db, app(None, ""), Some(stages("not a time"))).is_err());
    let stored = db
        .query_row(
            &format!("{SELECT_APPLICATION} FROM applications WHERE id=?"),
            [id],
            read_application,
        )
        .unwrap();
    assert_eq!(stored.details.tags, "Remote, Senior");
    assert_eq!(
        db.query_row("SELECT name FROM custom_statuses", [], |r| r
            .get::<_, String>(0))
            .unwrap(),
        "Portfolio review"
    );
    assert_eq!(
        db.query_row("SELECT count(*) FROM events", [], |r| r.get::<_, u32>(0))
            .unwrap(),
        1
    );
    assert_eq!(
        db.query_row(
            "SELECT snapshot->>'$[0].interview_rating' FROM stage_versions",
            [],
            |r| r.get::<_, u32>(0)
        )
        .unwrap(),
        5
    );
}

#[test]
fn tracks_status_changes_only() {
    let mut db = Connection::open_in_memory().unwrap();
    super::migrate(&mut db).unwrap();
    let item = |id, status: &str| Application {
        id,
        company: "A".into(),
        position: "B".into(),
        status: status.into(),
        notes: String::new(),
        archived: false,
        details: Details::default(),
    };
    let id = write(&mut db, item(None, "saved"), None).unwrap();
    write(&mut db, item(Some(id), "saved"), None).unwrap();
    write(&mut db, item(Some(id), "applied"), None).unwrap();
    let count = |db: &Connection| {
        db.query_row("SELECT count(*) FROM events", [], |r| r.get::<_, i64>(0))
            .unwrap()
    };
    assert_eq!(count(&db), 2);
    db.execute("DELETE FROM applications", []).unwrap();
    assert_eq!(count(&db), 0);
    assert!(write(&mut db, item(Some(id), "offer"), None).is_err());
}

#[test]
fn invalid_salary_rolls_back_the_entire_change() {
    let mut db = Connection::open_in_memory().unwrap();
    super::migrate(&mut db).unwrap();
    let item = |id, maximum| Application {
        id,
        company: "A".into(),
        position: "B".into(),
        status: if id.is_none() { "saved" } else { "applied" }.into(),
        notes: String::new(),
        archived: false,
        details: Details {
            salary_min: Some(100),
            salary_max: Some(maximum),
            rating: Some(4),
            source: "Referral".into(),
            ..Default::default()
        },
    };
    let id = write(&mut db, item(None, 200), None).unwrap();
    assert!(write(&mut db, item(Some(id), 50), None).is_err());
    let data = page(
        &db,
        Filter {
            archived: false,
            offset: 0,
            query: "referral".into(),
            status: "saved".into(),
            sort: "rating".into(),
        },
    )
    .unwrap();
    assert_eq!(data.total, 1);
    assert_eq!(
        db.query_row(
            "SELECT salary_max FROM applications WHERE id=?",
            [id],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        200
    );
    assert_eq!(data.items[0].details.rating, Some(4));
}

#[test]
fn editor_payload_is_atomic_with_stage_versions() {
    let mut db = Connection::open_in_memory().unwrap();
    super::migrate(&mut db).unwrap();
    let payload = |id: Option<i64>, status: &str| {
        serde_json::from_value::<Application>(serde_json::json!({
            "id":id,"company":"Synthetic","position":"Engineer","status":status,"notes":"",
            "details":{"salary_min":120,"salary_max":150}
        }))
        .unwrap()
    };
    let stages = || {
        serde_json::from_value::<StageEdit>(serde_json::json!({
        "version":0,"items":[{"key":"one","name":"Screen","state":"passed","questions":"Sample question"}]
    })).unwrap()
    };
    let id = write(&mut db, payload(None, "saved"), Some(stages())).unwrap();
    assert!(write(&mut db, payload(Some(id), "accepted"), Some(stages())).is_err());
    let row = db
        .query_row(
            "SELECT a.status, a.salary_max, json_extract(v.snapshot,'$[0].questions'),
        (SELECT count(*) FROM events WHERE application_id=a.id)
        FROM applications a JOIN stage_versions v ON a.id=v.application_id WHERE a.id=?",
            [id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                ))
            },
        )
        .unwrap();
    assert_eq!(row, ("saved".into(), 150, "Sample question".into(), 1));
}

const SELECT_APPLICATION:&str="SELECT id,company,position,status,notes,grade,url,description,source,applied_on,resume,salary_min,salary_max,expected,currency,work_mode,location,recruiter,last_contact,rating,company_rating,outcome,reason,archived,tags,resume_version_id";

fn read_application(r: &rusqlite::Row<'_>) -> rusqlite::Result<Application> {
    Ok(Application {
        id: r.get(0)?,
        company: r.get(1)?,
        position: r.get(2)?,
        status: r.get(3)?,
        notes: r.get(4)?,
        archived: r.get(23)?,
        details: Details {
            tags: r.get(24)?,
            grade: r.get(5)?,
            url: r.get(6)?,
            description: r.get(7)?,
            source: r.get(8)?,
            applied_on: r.get(9)?,
            resume: r.get(10)?,
            resume_version_id: Some(r.get(25)?),
            salary_min: r.get(11)?,
            salary_max: r.get(12)?,
            expected: r.get(13)?,
            currency: r.get(14)?,
            work_mode: r.get(15)?,
            location: r.get(16)?,
            recruiter: r.get(17)?,
            last_contact: r.get(18)?,
            rating: r.get(19)?,
            company_rating: r.get(20)?,
            outcome: r.get(21)?,
            reason: r.get(22)?,
        },
    })
}

#[tauri::command]
pub async fn application(db: State<'_, Database>, id: i64) -> Result<Application, String> {
    run_db(db, move |conn| {
        conn.query_row(
            &format!("{SELECT_APPLICATION} FROM applications WHERE id=?"),
            [id],
            read_application,
        )
    })
    .await
}

#[test]
#[ignore = "manual synthetic workload"]
fn measure_local_workload() {
    use std::time::Instant;
    let mut db = Connection::open("").unwrap();
    super::migrate(&mut db).unwrap();
    db.execute_batch(r#"
      BEGIN;
      WITH RECURSIVE ids(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM ids WHERE i<10000)
      INSERT INTO applications(company,position,status,notes,source,location)
        SELECT 'Компания '||i, 'Rust Engineer', 'scheduled', 'Synthetic notes', 'Referral', 'Москва' FROM ids;
      WITH statuses(status) AS (VALUES('saved'),('applied'),('review'),('invited'),('scheduled'),('interviewed'),('waiting'),('task'),('interviewed'),('scheduled'))
      INSERT INTO events(application_id,status) SELECT id,s.status FROM applications CROSS JOIN statuses s;
      INSERT INTO stage_versions(application_id,snapshot)
      SELECT id,json_array(json_object('name','Screen','state','scheduled','scheduled',
             date('2026-01-01','+'||(id%365)||' days') || 'T09:00')) FROM applications;
      COMMIT;"#).unwrap();
    assert_eq!(
        db.query_row("SELECT count(*) FROM events", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        100000
    );
    let measure = |name: &str, run: &dyn Fn()| {
        let mut times = vec![];
        for _ in 0..7 {
            let start = Instant::now();
            run();
            times.push(start.elapsed());
        }
        times.sort();
        println!("{name} median {:?}", times[3]);
    };
    for (q, sort, total) in [
        ("", "newest", 10000),
        ("КОМПАНИЯ 9999", "newest", 1),
        ("", "company", 10000),
    ] {
        measure(&format!("list query={q} sort={sort}"), &|| {
            let result = page(
                &db,
                Filter {
                    archived: false,
                    offset: 0,
                    query: q.into(),
                    status: String::new(),
                    sort: sort.into(),
                },
            )
            .unwrap();
            assert_eq!(result.total, total);
            assert_eq!(result.items.len(), total.min(100) as usize);
        });
    }
    measure("metrics", &|| {
        let metrics = super::analytics::calculate(&db).unwrap();
        assert_eq!(serde_json::to_value(metrics).unwrap()["interviews"], 10000);
    });
    measure("funnel", &|| {
        let report = crate::funnel::calculate(&db, &Default::default()).unwrap();
        let data = serde_json::to_value(report).unwrap();
        assert_eq!(
            data["counts"],
            serde_json::json!([10000, 10000, 10000, 0, 0])
        );
        assert_eq!(data["sources"][0]["count"], 10000);
    });
    measure("detailed insights", &|| {
        let report = crate::analytics::reports::report(&db, &Default::default()).unwrap();
        assert_eq!(report["summary"]["submitted"].as_u64(), Some(10_000));
    });
    measure("dashboard", &|| {
        let data =
            serde_json::to_value(crate::dashboard::overview(&db, "2026-01-01T09:00").unwrap())
                .unwrap();
        assert_eq!(data["active"], 10000);
        assert_eq!(data["upcoming"].as_array().unwrap().len(), 5);
    });
    measure("calendar month counts", &|| {
        let days = super::calendar::counts(&db, "2026-01-01", "2026-02-01").unwrap();
        assert_eq!(days.len(), 31);
        assert_eq!(days.iter().map(|d| d.1).sum::<u32>(), 867);
    });
    measure("calendar day agenda", &|| {
        let entries = super::calendar::query(&db, "2026-01-01", "2026-01-02").unwrap();
        assert_eq!(entries.len(), 27);
    });
}

#[test]
fn archiving_preserves_status_and_records_both_transitions() {
    let mut db = Connection::open_in_memory().unwrap();
    super::migrate(&mut db).unwrap();
    let item = |id, archived| Application {
        id,
        archived,
        company: "A".into(),
        position: "B".into(),
        status: "offer".into(),
        notes: String::new(),
        details: Details::default(),
    };
    let id = write(&mut db, item(None, false), None).unwrap();
    write(&mut db, item(Some(id), true), None).unwrap();
    let filter = |archived| Filter {
        archived,
        offset: 0,
        query: String::new(),
        status: "offer".into(),
        sort: String::new(),
    };
    assert_eq!(page(&db, filter(false)).unwrap().total, 0);
    assert_eq!(page(&db, filter(true)).unwrap().items[0].status, "offer");
    write(&mut db, item(Some(id), false), None).unwrap();
    assert_eq!(page(&db, filter(false)).unwrap().total, 1);
    let events = db
        .query_row(
            "SELECT group_concat(status,',') FROM (SELECT status FROM events ORDER BY id)",
            [],
            |r| r.get::<_, String>(0),
        )
        .unwrap();
    assert_eq!(events, "offer,archived,restored");
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case", tag = "field", content = "value")]
pub enum Change {
    Company(String),
    Position(String),
    Status(String),
    Archive(bool),
    Grade(String),
    Source(String),
    Location(String),
    Resume(String),
    Rating(Option<u8>),
}

fn patch(conn: &mut Connection, ids: &[i64], change: Change) -> rusqlite::Result<()> {
    if ids.is_empty() || ids.len() > 100 {
        return Err(rusqlite::Error::InvalidQuery);
    }
    let tx = conn.transaction()?;
    let sql = format!("{SELECT_APPLICATION} FROM applications WHERE id=?");
    for id in ids {
        let mut row = tx.query_row(&sql, [id], read_application)?;
        match &change {
            Change::Company(value) => row.company = value.trim().into(),
            Change::Position(value) => row.position = value.trim().into(),
            Change::Status(value) => row.status = value.trim().into(),
            Change::Archive(value) => row.archived = *value,
            Change::Grade(value) => row.details.grade = value.trim().into(),
            Change::Source(value) => row.details.source = value.trim().into(),
            Change::Location(value) => row.details.location = value.trim().into(),
            Change::Resume(value) => row.details.resume = value.trim().into(),
            Change::Rating(value) => row.details.rating = value.map(i64::from),
        }
        if row.company.is_empty()
            || row.position.is_empty()
            || matches!(row.status.as_str(), "" | "archived" | "restored")
        {
            return Err(rusqlite::Error::InvalidQuery);
        }
        write_row(&tx, row, None)?;
    }
    tx.commit()
}

#[tauri::command]
pub async fn change_applications(
    db: State<'_, Database>,
    ids: Vec<i64>,
    change: Change,
) -> Result<(), String> {
    run_db(db, move |conn| patch(conn, &ids, change)).await
}

#[test]
fn bulk_edits_are_atomic_and_preserve_unrelated_fields() {
    let mut db = Connection::open_in_memory().unwrap();
    crate::migrate(&mut db).unwrap();
    db.execute_batch(
        "INSERT INTO applications(company,position,notes) VALUES('A','X','Keep'),('B','Y','Keep');
        INSERT INTO stage_versions(application_id,snapshot) VALUES(1,'[]');",
    )
    .unwrap();
    assert!(patch(&mut db, &[1, 3], Change::Status("applied".into())).is_err());
    assert_eq!(
        db.query_row("SELECT count(*) FROM events", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert!(patch(&mut db, &[1], Change::Company(" ".into())).is_err());
    patch(&mut db, &[1, 2], Change::Status("applied".into())).unwrap();
    patch(&mut db, &[1, 2], Change::Status("applied".into())).unwrap();
    patch(&mut db, &[1, 2], Change::Archive(true)).unwrap();
    patch(&mut db, &[1], Change::Position("Lead".into())).unwrap();
    assert_eq!(
        db.query_row("SELECT count(*) FROM events", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        4
    );
    assert_eq!(db.query_row("SELECT count(*) FROM applications WHERE archived AND status='applied' AND notes='Keep' AND submitted_on IS NOT NULL",[],|r|r.get::<_,i64>(0)).unwrap(),2);
    assert_eq!(
        db.query_row("SELECT count(*) FROM stage_versions", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        1
    );
}

#[test]
fn summaries_only_include_latest_progress_and_no_private_notes() {
    let mut db = Connection::open_in_memory().unwrap();
    crate::migrate(&mut db).unwrap();
    db.execute_batch(r#"INSERT INTO applications(company,position,source,notes,description) VALUES
      ('B','X','Z','private','sensitive'),('A','Y','A','','');
      INSERT INTO stage_versions(application_id,snapshot) VALUES(1,'[]'),
      (1,'[{"state":"passed","name":"Screen"},{"state":"skipped","name":"Test"},{"state":"scheduled","name":"Next"}]');"#).unwrap();
    let rows = page(
        &db,
        Filter {
            archived: false,
            offset: 0,
            query: String::new(),
            status: String::new(),
            sort: "group_source".into(),
        },
    )
    .unwrap();
    assert_eq!(rows.items[0].company, "A");
    let b = &rows.items[1];
    assert_eq!(
        (b.passed, b.total, b.current.as_deref()),
        (1, 3, Some("Next"))
    );
    let payload = serde_json::to_string(&rows).unwrap();
    assert!(!payload.contains("private") && !payload.contains("sensitive"));
}

fn summary_query(
    predicate: &str,
    order: &str,
    page_order: &str,
    limit: &str,
    offset: &str,
) -> String {
    format!("WITH visible AS MATERIALIZED (
        SELECT id,company,position,status,grade,location,source,resume,resume_version_id,rating,recruiter,
            coalesce(nullif(applied_on,''),submitted_on,'') AS display_date
        FROM applications WHERE {predicate} ORDER BY {order} LIMIT {limit} OFFSET {offset}
    )
    SELECT a.id,a.company,a.position,a.status,a.grade,a.location,a.source,a.resume,a.rating,a.recruiter,a.display_date,
        (SELECT count(*) FROM json_each(v.snapshot) WHERE value->>'state'='passed'),
        coalesce(json_array_length(v.snapshot),0),
        (SELECT value->>'name' FROM json_each(v.snapshot) WHERE value->>'state' IN ('scheduled','pending') ORDER BY key LIMIT 1), a.resume_version_id
    FROM visible a LEFT JOIN stage_versions v ON v.id=(
       SELECT id FROM stage_versions WHERE application_id=a.id ORDER BY id DESC LIMIT 1
    ) ORDER BY {page_order}")
}

#[derive(Deserialize)]
pub struct Lane {
    states: Vec<String>,
    limit: u32,
    #[serde(default)]
    offset: u32,
}

fn lane_page(conn: &Connection, lane: &Lane) -> rusqlite::Result<Page> {
    if lane.states.is_empty() || lane.states.len() > 256 || !(1..=100).contains(&lane.limit) {
        return Err(rusqlite::Error::InvalidQuery);
    }
    let states = serde_json::to_string(&lane.states).map_err(|_| rusqlite::Error::InvalidQuery)?;
    let predicate = "archived=0 AND status IN (SELECT value FROM json_each(?1))";
    let total = conn.query_row(
        &format!("SELECT count(*) FROM applications WHERE {predicate}"),
        [&states],
        |r| r.get(0),
    )?;
    let sql = summary_query(predicate, "id DESC", "a.id DESC", "?2", "?3");
    let mut stmt = conn.prepare_cached(&sql)?;
    let rows = stmt.query_map(params![states, lane.limit, lane.offset], summary)?;
    Ok(Page {
        items: rows.collect::<rusqlite::Result<_>>()?,
        total,
    })
}

#[tauri::command]
pub async fn board(
    scope: Option<crate::resumes::Scope>,
    db: State<'_, Database>,
    limits: Vec<Lane>,
) -> Result<std::collections::HashMap<String, Page>, String> {
    crate::resumes::read(db, scope, move |conn| {
        if limits.len() > 32 {
            return Err(rusqlite::Error::InvalidQuery);
        }
        limits
            .iter()
            .map(|lane| {
                let key = lane.states.first().ok_or(rusqlite::Error::InvalidQuery)?;
                Ok((key.clone(), lane_page(conn, lane)?))
            })
            .collect()
    })
    .await
}

#[test]
fn board_counts_multiple_statuses_before_applying_lane_limit() {
    let mut db = Connection::open_in_memory().unwrap();
    crate::migrate(&mut db).unwrap();
    db.execute_batch(
        "INSERT INTO applications(company,position,status,archived) VALUES
      ('A','X','review',0),('B','Y','applied',0),('C','Y','applied',1),('D','Y','saved',0);",
    )
    .unwrap();
    let lane = Lane {
        states: vec!["applied".into(), "review".into()],
        limit: 1,
        offset: 0,
    };
    let second = Lane {
        states: lane.states.clone(),
        limit: 1,
        offset: 1,
    };
    assert_eq!(lane_page(&db, &second).unwrap().items[0].company, "A");
    let result = lane_page(&db, &lane).unwrap();
    assert_eq!(result.total, 2);
    assert_eq!(result.items.len(), 1);
    assert_eq!(result.items[0].company, "B");
    patch(&mut db, &[2], Change::Status("invited".into())).unwrap();
    assert_eq!(lane_page(&db, &lane).unwrap().total, 1);
}

#[test]
fn legacy_editor_omission_keeps_version_null_clears_and_stale_saves_roll_back() {
    let mut db = Connection::open_in_memory().unwrap();
    crate::migrate(&mut db).unwrap();
    db.execute_batch(
        "INSERT INTO resume_profiles(name) VALUES('Engineering');
        INSERT INTO resume_versions(profile_id,label) VALUES(1,'v1');",
    )
    .unwrap();
    let save =
        |db: &mut Connection, id, details: serde_json::Value, status: &str| {
            write(db,serde_json::from_value(serde_json::json!({
        "id":id,"company":"A","position":"Role","notes":"","status":status,"details":details
    })).unwrap(),None)
        };
    let id = save(
        &mut db,
        Option::<i64>::None,
        serde_json::json!({"resume":"legacy","resume_version_id":1}),
        "saved",
    )
    .unwrap();
    let current = |db: &Connection| {
        db.query_row(
            "SELECT status,resume_version_id FROM applications WHERE id=?",
            [id],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<i64>>(1)?)),
        )
        .unwrap()
    };
    save(
        &mut db,
        Some(id),
        serde_json::json!({"resume":"legacy"}),
        "review",
    )
    .unwrap();
    assert_eq!(current(&db), ("review".into(), Some(1)));
    assert!(save(
        &mut db,
        Some(id),
        serde_json::json!({"resume_version_id":2}),
        "offer"
    )
    .is_err());
    assert_eq!(current(&db), ("review".into(), Some(1)));
    let list = page(
        &db,
        Filter {
            archived: false,
            offset: 0,
            query: "".into(),
            status: "".into(),
            sort: "".into(),
        },
    )
    .unwrap();
    assert_eq!(list.items[0].details.resume_version_id, Some(1));
    save(
        &mut db,
        Some(id),
        serde_json::json!({"resume_version_id":null}),
        "review",
    )
    .unwrap();
    assert_eq!(current(&db), ("review".into(), None));
}
