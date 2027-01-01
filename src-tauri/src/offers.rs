use crate::{db_tasks::run_db, Database};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use tauri::State;

#[derive(Serialize, Deserialize, Default)]
pub struct Terms {
    salary: Option<i64>,
    currency: String,
    basis: String,
    deadline: String,
    conditions: String,
    responsibilities: String,
    prospects: String,
    rating: Option<u8>,
}

#[derive(Serialize)]
pub struct Offer {
    id: i64,
    company: String,
    position: String,
    status: String,
    archived: bool,
    location: String,
    work_mode: String,
    terms: Terms,
}

fn get(db: &Connection, offset: u32, include_archive: bool) -> rusqlite::Result<Vec<Offer>> {
    let mut stmt=db.prepare(
        "SELECT a.id,a.company,a.position,a.status,a.archived,a.location,a.work_mode,
                o.salary,o.currency,o.basis,o.deadline,o.conditions,o.responsibilities,o.prospects,o.rating
         FROM offers o JOIN applications a ON a.id=o.application_id
         WHERE ?1 OR NOT a.archived
         ORDER BY a.archived,a.status='offer' DESC,o.deadline='',o.deadline,o.rating DESC,a.id DESC LIMIT 31 OFFSET ?2")?;
    let rows = stmt.query_map(params![include_archive, offset], |r| {
        Ok(Offer {
            id: r.get(0)?,
            company: r.get(1)?,
            position: r.get(2)?,
            status: r.get(3)?,
            archived: r.get(4)?,
            location: r.get(5)?,
            work_mode: r.get(6)?,
            terms: Terms {
                salary: r.get(7)?,
                currency: r.get(8)?,
                basis: r.get(9)?,
                deadline: r.get(10)?,
                conditions: r.get(11)?,
                responsibilities: r.get(12)?,
                prospects: r.get(13)?,
                rating: r.get(14)?,
            },
        })
    })?;
    rows.collect()
}

fn save(db: &Connection, id: i64, terms: Terms) -> rusqlite::Result<()> {
    if (!terms.deadline.is_empty() && !crate::validation::day(&terms.deadline))
        || !crate::validation::bounded(&terms.currency, 32)
        || [&terms.conditions, &terms.responsibilities, &terms.prospects]
            .into_iter()
            .any(|s| !crate::validation::bounded(s, 1_048_576))
    {
        return Err(rusqlite::Error::InvalidQuery);
    }
    let updated=db.execute(
      "UPDATE offers SET salary=?,currency=?,basis=?,deadline=?,conditions=?,responsibilities=?,prospects=?,rating=?
       WHERE application_id=?",
       params![terms.salary,terms.currency.trim().to_uppercase(),terms.basis,terms.deadline,terms.conditions,
               terms.responsibilities,terms.prospects,terms.rating,id])?;
    if updated == 0 {
        return Err(rusqlite::Error::QueryReturnedNoRows);
    }
    Ok(())
}

#[tauri::command]
pub async fn offers(
    scope: Option<crate::resumes::Scope>,
    db: State<'_, Database>,
    offset: u32,
    include_archive: bool,
) -> Result<Vec<Offer>, String> {
    crate::resumes::read(db, scope, move |conn| get(conn, offset, include_archive)).await
}

#[tauri::command]
pub async fn save_offer(db: State<'_, Database>, id: i64, terms: Terms) -> Result<(), String> {
    run_db(db, move |conn| save(conn, id, terms)).await
}

#[test]
fn terms_survive_decisions_and_never_use_advertised_pay() {
    let mut db = Connection::open_in_memory().unwrap();
    crate::migrate(&mut db).unwrap();
    db.execute_batch(
        "INSERT INTO applications(company,position,salary_max) VALUES('A','Role',100);
        INSERT INTO events(application_id,status) VALUES(1,'applied'),(1,'offer');",
    )
    .unwrap();
    assert_eq!(get(&db, 0, false).unwrap()[0].terms.salary, None);
    save(
        &db,
        1,
        Terms {
            salary: Some(120),
            currency: " eur ".into(),
            rating: Some(4),
            ..Default::default()
        },
    )
    .unwrap();
    db.execute_batch(
        "INSERT INTO events(application_id,status) VALUES(1,'accepted');
        UPDATE applications SET status='accepted',archived=1;",
    )
    .unwrap();
    assert!(get(&db, 0, false).unwrap().is_empty());
    let records = get(&db, 0, true).unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].terms.salary, Some(120));
    assert_eq!(records[0].terms.currency, "EUR");
    assert!(save(
        &db,
        1,
        Terms {
            rating: Some(9),
            ..Default::default()
        }
    )
    .is_err());
    db.execute("DELETE FROM applications", []).unwrap();
    assert_eq!(
        db.query_row("SELECT count(*) FROM offers", [], |r| r.get::<_, u32>(0))
            .unwrap(),
        0
    );
}
