use crate::Database;
use rusqlite::{params, Connection};
use serde::Serialize;
use tauri::State;

#[derive(Serialize)]
pub struct Activity {
    application: i64,
    company: String,
    position: String,
    time: i64,
    status: Option<String>,
    stages: Vec<String>,
}

fn history(conn: &Connection, query: &str, offset: u32) -> rusqlite::Result<Vec<Activity>> {
    let mut stmt = conn.prepare(
        "WITH log AS (
       SELECT e.created_at stamp,e.id seq,e.application_id job,e.status,0 kind
       FROM events e
       UNION ALL
       SELECT v.created_at,v.id,v.application_id,NULL,1 FROM stage_versions v
      )
      SELECT a.id,a.company,a.position,l.stamp,l.status,l.seq
      FROM log l JOIN applications a ON a.id=l.job
      WHERE ?1='' OR instr(fold(a.company||char(10)||a.position),?1)>0
      ORDER BY l.stamp DESC,l.kind DESC,l.seq DESC LIMIT 51 OFFSET ?2",
    )?;
    let mut changes=conn.prepare(
      "WITH current AS (SELECT key ord,value item FROM json_each((SELECT snapshot FROM stage_versions WHERE id=?1))),
       previous AS (SELECT key ord,value item FROM json_each((SELECT snapshot FROM stage_versions WHERE application_id=?2 AND id<?1 ORDER BY id DESC LIMIT 1))),
       common AS (SELECT c.item->>'key' id,row_number() OVER(ORDER BY c.ord) new_rank,
             row_number() OVER(ORDER BY p.ord) old_rank FROM current c JOIN previous p
             ON c.item->>'key'=p.item->>'key')
       SELECT DISTINCT coalesce(c.item->>'name',p.item->>'name')
       FROM current c FULL OUTER JOIN previous p ON c.item->>'key'=p.item->>'key'
       WHERE c.item IS NOT p.item OR (c.item->>'key') IN (
          SELECT id FROM common WHERE new_rank!=old_rank)
       ORDER BY 1")?;
    let mut rows = stmt.query(params![query.trim().to_lowercase(), offset])?;
    let mut result = Vec::new();
    while let Some(row) = rows.next()? {
        let application = row.get(0)?;
        let status: Option<String> = row.get(4)?;
        let stages = if status.is_none() {
            let seq: i64 = row.get(5)?;
            changes
                .query_map(params![seq, application], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?
        } else {
            vec![]
        };
        result.push(Activity {
            application,
            company: row.get(1)?,
            position: row.get(2)?,
            time: row.get(3)?,
            status,
            stages,
        });
    }
    Ok(result)
}

#[tauri::command]
pub async fn timeline(
    scope: Option<crate::resumes::Scope>,
    db: State<'_, Database>,
    query: String,
    offset: u32,
) -> Result<Vec<Activity>, String> {
    crate::resumes::read(db, scope, move |conn| history(conn, &query, offset)).await
}

#[test]
fn interleaves_status_changes_with_stage_revisions() {
    let mut db = Connection::open_in_memory().unwrap();
    crate::migrate(&mut db).unwrap();
    db.execute_batch(r#"INSERT INTO applications(company,position) VALUES('Команда','Dev'),('Other','QA');
       INSERT INTO events(application_id,status,created_at) VALUES(1,'applied',1),(2,'saved',1),(1,'invited',3);
       INSERT INTO stage_versions(application_id,created_at,snapshot) VALUES
       (1,2,'[{"key":"one","name":"HR"}]'),
       (1,4,'[{"key":"one","name":"HR"},{"key":"two","name":"Final"}]'),
       (1,5,'[{"key":"two","name":"Final"}]');"#).unwrap();
    let records = history(&db, "команд", 0).unwrap();
    assert_eq!(records.len(), 5);
    assert_eq!(records[0].stages, ["HR"]);
    assert_eq!(records[1].stages, ["Final"]);
    assert_eq!(records[2].status.as_deref(), Some("invited"));
    assert_eq!(history(&db, "", 5).unwrap().len(), 1);
    db.execute_batch(
        r#"INSERT INTO stage_versions(application_id,created_at,snapshot) VALUES
      (1,6,'[{"key":"one","name":"HR"},{"key":"two","name":"Final"}]'),
      (1,7,'[{"key":"two","name":"Final"},{"key":"one","name":"HR"}]');"#,
    )
    .unwrap();
    assert_eq!(
        history(&db, "команд", 0).unwrap()[0].stages,
        ["Final", "HR"]
    );
}
