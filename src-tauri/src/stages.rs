use super::Database;
use rusqlite::{params, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use tauri::State;

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(default)]
pub struct Stage {
    key: String,
    name: String,
    state: String,
    scheduled: String,
    minutes: Option<u32>,
    participants: String,
    questions: String,
    answers: String,
    feedback: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    feedback_at: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    interview_rating: Option<u8>,
    rating: Option<u8>,
    preparation: Option<u8>,
    notes: String,
    result: String,
    reason: String,
    recommendations: String,
}

pub(crate) fn validate(items: &[Stage]) -> rusqlite::Result<()> {
    use crate::validation::{bounded, label, minute};
    if items.len() > 256 {
        return Err(rusqlite::Error::InvalidQuery);
    }
    let mut seen = std::collections::HashSet::new();
    for s in items {
        if !label(&s.name, 512)
            || !label(&s.key, 128)
            || !matches!(s.kind.as_str(), "" | "interview" | "other")
            || [&s.scheduled, &s.feedback_at]
                .into_iter()
                .any(|v| !v.is_empty() && !minute(v))
            || s.minutes.is_some_and(|v| !(1..=10_080).contains(&v))
            || [
                &s.participants,
                &s.questions,
                &s.answers,
                &s.feedback,
                &s.notes,
                &s.result,
                &s.reason,
                &s.recommendations,
            ]
            .into_iter()
            .any(|v| !bounded(v, 262_144))
            || !seen.insert(&s.key)
            || !matches!(
                s.state.as_str(),
                "scheduled" | "passed" | "failed" | "skipped" | "pending"
            )
            || [s.rating, s.preparation, s.interview_rating]
                .into_iter()
                .flatten()
                .any(|v| !(1..=5).contains(&v))
        {
            return Err(rusqlite::Error::InvalidQuery);
        }
    }
    Ok(())
}

pub fn record(tx: &Transaction, id: i64, items: &[Stage], version: i64) -> rusqlite::Result<()> {
    validate(items)?;
    let previous=tx.query_row("SELECT id,snapshot FROM stage_versions WHERE application_id=? ORDER BY id DESC LIMIT 1",[id],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?))).optional()?.unwrap_or((0,"[]".into()));
    if previous.0 != version {
        return Err(rusqlite::Error::InvalidQuery);
    }
    let json = serde_json::to_string(items).map_err(|_| rusqlite::Error::InvalidQuery)?;
    if json.len() > 4_194_304 {
        return Err(rusqlite::Error::InvalidQuery);
    }
    if previous.1 != json {
        tx.execute(
            "INSERT INTO stage_versions(application_id,snapshot) VALUES(?,?)",
            params![id, json],
        )?;
    }
    Ok(())
}

#[derive(Serialize)]
pub struct Version {
    version: i64,
    time: i64,
    items: Vec<Stage>,
}

#[tauri::command]
pub async fn stages(
    db: State<'_, Database>,
    id: i64,
    before: Option<i64>,
) -> Result<Option<Version>, String> {
    let db = db.lock().map_err(|_| "Database unavailable")?;
    db.query_row("SELECT id,created_at,snapshot FROM stage_versions WHERE application_id=? AND id<? ORDER BY id DESC LIMIT 1",params![id,before.unwrap_or(i64::MAX)],|r|{
        let data:String=r.get(2)?;
        Ok(Version{version:r.get(0)?,time:r.get(1)?,items:serde_json::from_str(&data).map_err(|_|rusqlite::Error::InvalidQuery)?})
    }).optional().map_err(|e|e.to_string())
}

#[test]
fn retains_snapshots_and_rejects_stale_edits() {
    let mut db = rusqlite::Connection::open_in_memory().unwrap();
    super::migrate(&mut db).unwrap();
    db.execute(
        "INSERT INTO applications(company,position) VALUES('A','B')",
        [],
    )
    .unwrap();
    let tx = db.transaction().unwrap();
    let mut stage = Stage {
        key: "one".into(),
        name: "Interview".into(),
        state: "scheduled".into(),
        ..Default::default()
    };
    record(&tx, 1, &[stage.clone()], 0).unwrap();
    record(&tx, 1, &[stage.clone()], 1).unwrap();
    stage.state = "passed".into();
    assert!(record(&tx, 1, &[stage.clone()], 0).is_err());
    record(&tx, 1, &[stage], 1).unwrap();
    record(&tx, 1, &[], 2).unwrap();
    let count = || {
        tx.query_row("SELECT count(*) FROM stage_versions", [], |r| {
            r.get::<_, i64>(0)
        })
        .unwrap()
    };
    assert_eq!(count(), 3);
    tx.execute("DELETE FROM applications", []).unwrap();
    assert_eq!(count(), 0);
}
