use crate::{db_tasks::run_db, validation, Database};
use rusqlite::{Connection, OptionalExtension};
use tauri::State;

pub(crate) const BUILTIN: &[&str] = &[
    "saved",
    "applied",
    "review",
    "invited",
    "scheduled",
    "interviewed",
    "waiting",
    "task",
    "negotiation",
    "offer",
    "accepted",
    "declined",
    "rejected",
    "withdrawn",
    "silent",
    "closed",
];
pub(crate) fn register(conn: &Connection, name: &str) -> rusqlite::Result<()> {
    let folded = name.to_lowercase();
    if name != name.trim()
        || !validation::label(name, 128)
        || BUILTIN.contains(&folded.as_str())
        || matches!(folded.as_str(), "archived" | "restored")
    {
        return Err(rusqlite::Error::InvalidQuery);
    }
    let exists = conn
        .query_row(
            "SELECT name FROM custom_statuses WHERE fold(name)=?1 ORDER BY name=?2 DESC LIMIT 1",
            rusqlite::params![folded, name],
            |r| r.get::<_, String>(0),
        )
        .optional()?;
    if let Some(found) = exists {
        return if found == name {
            Ok(())
        } else {
            Err(rusqlite::Error::InvalidQuery)
        };
    }
    conn.execute("INSERT INTO custom_statuses(name) VALUES(?)", [name])?;
    Ok(())
}
fn list(conn: &Connection) -> rusqlite::Result<Vec<String>> {
    let mut stmt = conn.prepare("SELECT name FROM custom_statuses ORDER BY fold(name),name")?;
    let rows = stmt.query_map([], |r| r.get(0))?;
    rows.collect()
}

#[tauri::command]
pub async fn custom_statuses(db: State<'_, Database>) -> Result<Vec<String>, String> {
    run_db(db, move |conn| list(conn)).await
}
#[tauri::command]
pub async fn add_custom_status(
    db: State<'_, Database>,
    name: String,
) -> Result<Vec<String>, String> {
    run_db(db, move |conn| {
        let tx = conn.transaction()?;
        register(&tx, name.trim())?;
        let names = list(&tx)?;
        tx.commit()?;
        Ok(names)
    })
    .await
}

#[test]
fn statuses_preserve_history_spelling_and_reject_reserved_labels() {
    let mut db = Connection::open_in_memory().unwrap();
    crate::migrate(&mut db).unwrap();
    register(&db, "Проверка").unwrap();
    register(&db, "Проверка").unwrap();
    assert!(register(&db, "проверка").is_err());
    for value in ["Saved", "Archived", "restored", "", "one\ntwo"] {
        assert!(register(&db, value).is_err());
    }
    assert_eq!(list(&db).unwrap(), ["Проверка"]);
}
