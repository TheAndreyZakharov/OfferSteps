//! Synthetic development data, compiled only into the separately identified DEV app.
use crate::{
    app_mode::{marker, DEV_MARKER},
    applications::{write_row, Application},
    stages::{record, Stage},
};
use rusqlite::{params, Connection, Result, Transaction, TransactionBehavior};
use serde_json::{json, Value};

#[derive(Clone, Copy, PartialEq)]
enum Flow {
    Unstarted,
    Upcoming,
    Screened,
    Technical,
    FailedTech,
    Complete,
    SkippedScreen,
    DirectOffer,
}
use Flow::*;
const SCENARIOS: &[(&[&str], Flow)] = &[
    (&[], Unstarted),
    (&["applied"], Unstarted),
    (&["applied", "review"], Unstarted),
    (&["applied", "invited"], Upcoming),
    (&["applied", "invited", "scheduled"], Upcoming),
    (
        &["applied", "invited", "scheduled", "interviewed"],
        Screened,
    ),
    (
        &["applied", "invited", "scheduled", "interviewed", "waiting"],
        Screened,
    ),
    (&["applied", "invited", "interviewed", "task"], Technical),
    (
        &[
            "applied",
            "invited",
            "interviewed",
            "waiting",
            "interviewed",
            "negotiation",
        ],
        Complete,
    ),
    (
        &[
            "applied",
            "invited",
            "scheduled",
            "interviewed",
            "task",
            "negotiation",
            "offer",
        ],
        Complete,
    ),
    (
        &[
            "applied",
            "invited",
            "interviewed",
            "negotiation",
            "offer",
            "accepted",
        ],
        Complete,
    ),
    (
        &[
            "applied",
            "invited",
            "interviewed",
            "negotiation",
            "offer",
            "declined",
        ],
        Complete,
    ),
    (
        &["applied", "invited", "interviewed", "rejected"],
        FailedTech,
    ),
    (
        &["applied", "invited", "interviewed", "withdrawn"],
        Screened,
    ),
    (&["applied", "review", "silent"], Unstarted),
    (&["applied", "review", "closed"], Unstarted),
    (&["applied", "review", "Portfolio review"], Unstarted),
    (
        &["applied", "invited", "interviewed", "Paused by request"],
        Screened,
    ),
    (&["applied", "offer"], DirectOffer),
    (
        &[
            "applied",
            "invited",
            "interviewed",
            "waiting",
            "interviewed",
            "offer",
        ],
        SkippedScreen,
    ),
    (&["applied", "rejected"], Unstarted),
    (&["applied", "withdrawn"], Unstarted),
];
const COMPANIES: &[&str] = &[
    "Aster Quay (Demo)",
    "Birch Circuit (Demo)",
    "Cobalt Loom (Demo)",
    "Delta Harbor (Demo)",
    "Ember Atlas (Demo)",
    "Fable Forge (Demo)",
    "Glass Orchard (Demo)",
    "Horizon Kestrel (Demo)",
    "Ivory Tern (Demo)",
    "Juniper Relay (Demo)",
    "Kite Signal (Demo)",
    "Lumen Meadow (Demo)",
    "Маяк Лаб (Демо)",
    "Северный Контур (Демо)",
    "Полюс Мозаика (Демо)",
    "Речной Вектор (Демо)",
];
const ROLES: &[&str] = &[
    "Backend Engineer",
    "Product Designer",
    "Frontend Developer",
    "QA Automation Engineer",
    "Data Analyst",
    "Platform Engineer",
    "iOS Developer",
    "Product Manager",
    "Full-stack Engineer",
    "UX Researcher",
    "Site Reliability Engineer",
    "Business Analyst",
    "Rust Developer",
    "Technical Writer",
    "Mobile Engineer",
    "Security Analyst",
];
const SOURCES: &[&str] = &[
    "Referral",
    "Job board",
    "Company careers page",
    "Recruiter outreach",
    "Meetup",
    "Direct application",
    "",
];
const RESUMES: &[&str] = &[
    "Core v3",
    "Tailored portfolio",
    "Engineering v2",
    "Compact CV",
    "",
];
const QUESTIONS: &[&str] = &[
    "How do you investigate an unfamiliar production issue?",
    "Describe a decision you changed after receiving feedback.",
    "How do you prioritize conflicting requirements?",
    "How would you validate a solution before rollout?",
];
const REASONS: &[&str] = &[
    "Role requires different experience",
    "Budget changed",
    "Scope no longer matches",
    "Another position was a better fit",
];
const COMPANY_NOTES: &[&str] = &[
    "Cross-functional team; ask how design reviews work.",
    "Small platform team; clarify on-call rotation and mentorship.",
    "Distributed collaboration; ask about overlap hours and onboarding.",
    "Research-led product group; scope may change next quarter.",
];

fn day(db: &Connection, today: &str, offset: i32) -> Result<String> {
    db.query_row(
        "SELECT date(?1,?2)",
        params![today, format!("{offset} days")],
        |r| r.get(0),
    )
}
fn stamp(db: &Connection, date: &str) -> Result<i64> {
    db.query_row("SELECT unixepoch(?||'T11:00','utc')", [date], |r| r.get(0))
}
fn decode<T: serde::de::DeserializeOwned>(value: Value) -> Result<T> {
    serde_json::from_value(value).map_err(|_| rusqlite::Error::InvalidQuery)
}
fn set_stage(
    items: &mut [Value],
    n: usize,
    state: &str,
    scheduled: &str,
    feedback: &str,
    index: usize,
) {
    let row = &mut items[n];
    row["state"] = json!(state);
    row["scheduled"] = json!(scheduled);
    if matches!(state, "passed" | "failed") {
        row["feedback_at"] = json!(feedback);
        row["participants"] = json!("Demo interviewer; hiring panel");
        row["minutes"] = json!(if n == 2 {
            120
        } else {
            30 + 15 * ((index + n) % 4)
        });
        row["interview_rating"] = json!(2 + (index + n) % 4);
        row["rating"] = json!(if state == "failed" {
            2
        } else {
            3 + (index + n) % 3
        });
        row["preparation"] = json!(2 + (index + n * 2) % 4);
        row["questions"] = json!(format!(
            "{}\n{}",
            QUESTIONS[(index + n) % QUESTIONS.len()],
            QUESTIONS[(index + n + 2) % QUESTIONS.len()]
        ));
        row["answers"]=json!("Outlined alternatives, discussed trade-offs and validated assumptions with a small example.");
        row["feedback"] = json!(if state == "failed" {
            "The solution needed clearer evaluation criteria."
        } else {
            "Good reasoning and a clear explanation. Add a measurable follow-up."
        });
        row["notes"]=json!("## Follow-up\n- Review the trade-offs\n- Record open questions\n- Prepare a concise example");
        row["result"] = json!(if state == "failed" {
            "Not progressed"
        } else {
            "Progressed"
        });
        row["reason"] = json!(if state == "failed" {
            REASONS[index % REASONS.len()]
        } else {
            ""
        });
        row["recommendations"] = json!("Practice explaining complexity and failure modes.");
    }
}
fn stages(
    tx: &Transaction,
    id: i64,
    flow: Flow,
    today: &str,
    start: i32,
    spacing: i32,
    index: usize,
) -> Result<()> {
    if matches!(flow, Unstarted | DirectOffer) {
        return Ok(());
    }
    let when = |offset: i32, clock: &str| -> Result<String> {
        Ok(format!("{}T{clock}", day(tx, today, offset)?))
    };
    let mut items = vec![
        json!({"key":"hr","name":"HR screen","kind":"interview","state":"pending"}),
        json!({"key":"technical","name":"Technical interview","kind":"interview","state":"pending"}),
        json!({"key":"exercise","name":"Case exercise","kind":"other","state":"pending"}),
        json!({"key":"final","name":"Final interview","kind":"interview","state":"pending"}),
    ];
    let planned: Vec<Stage> = decode(json!(items))?;
    record(tx, id, &planned, 0)?;
    let version: i64 = tx.query_row(
        "SELECT max(id) FROM stage_versions WHERE application_id=?",
        [id],
        |r| r.get(0),
    )?;
    tx.execute(
        "UPDATE stage_versions SET created_at=? WHERE id=?",
        params![
            stamp(tx, &day(tx, today, start + spacing.min(2))?)?,
            version
        ],
    )?;
    let passed_day = (start + spacing * 2).min(-3);
    if flow == Upcoming {
        let offset = if index / SCENARIOS.len() == 2 {
            -2
        } else {
            1 + (index % 12) as i32
        };
        set_stage(
            &mut items,
            0,
            "scheduled",
            &when(
                offset,
                if index.is_multiple_of(2) {
                    "10:00"
                } else {
                    "15:30"
                },
            )?,
            "",
            index,
        );
    } else {
        if flow == SkippedScreen {
            set_stage(&mut items, 0, "skipped", "", "", index);
        } else {
            set_stage(
                &mut items,
                0,
                "passed",
                &when(passed_day, "10:00")?,
                &when(passed_day + 1, "12:00")?,
                index,
            );
        }
        if matches!(flow, Technical | FailedTech | Complete | SkippedScreen) {
            let technical = (passed_day + spacing).min(-2);
            set_stage(
                &mut items,
                1,
                if flow == FailedTech {
                    "failed"
                } else {
                    "passed"
                },
                &when(technical, "14:00")?,
                &when(technical + 1, "12:00")?,
                index,
            );
        }
        if matches!(flow, Complete | SkippedScreen) {
            if index.is_multiple_of(3) {
                set_stage(&mut items, 2, "skipped", "", "", index);
            } else {
                let exercise = (passed_day + spacing * 2).min(-2);
                set_stage(
                    &mut items,
                    2,
                    "passed",
                    &when(exercise, "09:00")?,
                    &when(exercise + 1, "15:00")?,
                    index,
                );
            }
            let last = (passed_day + spacing * 3).min(-2);
            set_stage(
                &mut items,
                3,
                "passed",
                &when(last, "11:30")?,
                &when(last + 1, "16:00")?,
                index,
            );
        } else if flow == Technical {
            set_stage(
                &mut items,
                2,
                "scheduled",
                &when(2 + (index % 5) as i32, "12:00")?,
                "",
                index,
            );
        } else if flow == Screened
            && !matches!(index % SCENARIOS.len(), 13 | 17)
            && index.is_multiple_of(3)
        {
            set_stage(
                &mut items,
                1,
                "scheduled",
                &when(1 + (index % 8) as i32, "14:30")?,
                "",
                index,
            );
        }
    }
    let current: Vec<Stage> = decode(json!(items))?;
    record(tx, id, &current, version)?;
    let recorded = if matches!(flow, Upcoming | Technical | Screened) {
        -1
    } else {
        (passed_day + spacing * 3 + 1).min(-1)
    };
    tx.execute(
        "UPDATE stage_versions SET created_at=? WHERE application_id=? AND id!=?",
        params![stamp(tx, &day(tx, today, recorded)?)?, id, version],
    )?;
    Ok(())
}

fn sample_age(i: usize) -> i32 {
    let cycle = i / SCENARIOS.len();
    let (history, flow) = SCENARIOS[i % SCENARIOS.len()];
    let status = history.last().copied().unwrap_or("saved");
    let terminal = matches!(
        status,
        "accepted" | "declined" | "rejected" | "withdrawn" | "closed" | "silent"
    );
    if flow == Unstarted && !terminal && status != "saved" && cycle <= 2 {
        1 + ((i * 3 + cycle) % 8) as i32
    } else if cycle == 0 {
        10 + (i % 4) as i32
    } else if terminal {
        35 + ((i * 43) % 210) as i32
    } else if cycle.is_multiple_of(3) {
        45 + ((i * 13) % 75) as i32
    } else {
        12 + ((i * 19) % 28) as i32
    }
}

fn content(tx: &Transaction, today: &str) -> Result<()> {
    for i in 0..176usize {
        let (history, flow) = SCENARIOS[i % SCENARIOS.len()];
        let status = history.last().copied().unwrap_or("saved");
        let cycle = i / SCENARIOS.len();
        let terminal = matches!(
            status,
            "accepted" | "declined" | "rejected" | "withdrawn" | "closed" | "silent"
        );
        let age = sample_age(i);
        let spacing = (age / (history.len() as i32 + 2)).clamp(1, 28);
        let start = -age;
        let submitted = day(tx, today, start)?;
        let created = day(tx, today, start - 1)?;
        let last_day = day(
            tx,
            today,
            (start + spacing * (history.len().saturating_sub(1) as i32)).min(-1),
        )?;
        let archived = (terminal && cycle % 3 == 1)
            || (cycle == 6 && matches!(status, "applied" | "review" | "waiting"));
        let company = COMPANIES[(i * 5 + cycle) % COMPANIES.len()];
        let role = ROLES[(i * 3 + cycle * 2) % ROLES.len()];
        let (currency, base, location) = match (i + cycle) % 4 {
            0 => ("USD", 6500, "Remote / US time zones"),
            1 => ("EUR", 5100, "Berlin"),
            2 => ("GBP", 4400, "London"),
            _ => ("RUB", 220_000, "Москва"),
        };
        let amount = base + base / 20 * (i % 8) as i64;
        let rating = (1 + (i * 3 + cycle) % 5) as i64;
        let (low, high, expected) = if i.is_multiple_of(9) {
            (
                Option::<i64>::None,
                Option::<i64>::None,
                Option::<i64>::None,
            )
        } else {
            (
                Some(amount),
                Some(amount + base / 4),
                Some(amount + base / 8),
            )
        };
        let reason = match status {
            "rejected" | "withdrawn" | "declined" | "closed" => {
                REASONS[(i + cycle) % REASONS.len()]
            }
            _ => "",
        };
        let title = if cycle.is_multiple_of(3) {
            role.to_owned()
        } else {
            format!(
                "{role} · {}",
                ["Associate", "Mid", "Senior", "Lead"][cycle % 4]
            )
        };
        let item: Application = decode(json!({
            "company":company,"position":title,"status":"saved","notes":
            if i.is_multiple_of(5) { "## Заметки\n- Проверить формат работы\n- Уточнить размер команды\n- Подготовить вопросы к интервью" }
            else {"## Preparation\n- Ask about product ownership\n- Clarify working hours\n- Review relevant examples\n\nAll names and recruitment history are fictional."},
            "details":{
                "grade":(["Junior","Middle","Senior","Lead"][i%4]),"url":format!("https://example.invalid/demo-vacancy/{i}"),
                "description":format!("Fictional opening for {role}. Work with a small team; scope includes design review, collaboration and measurable delivery."),
                "source":SOURCES[(i+cycle)%SOURCES.len()],"applied_on":if status=="saved"||i.is_multiple_of(7){""}else{&submitted},
                "resume":RESUMES[(i*3+cycle)%RESUMES.len()],
                "salary_min":low,"salary_max":high,"expected":expected,"currency":currency,"work_mode":(["Remote","Hybrid","Office"][i%3]),
                "location":location,"recruiter":if i.is_multiple_of(7){String::new()}else{format!("Demo recruiter {} · recruiter-{}@example.invalid",i%16+1,i+1)},
                "last_contact":if status=="saved"{""}else{&last_day},"rating":if i.is_multiple_of(11){Option::<i64>::None}else{Some(rating)},"company_rating":(i%5)+1,
                "outcome":match status{"accepted"=>"Accepted after reviewing the terms","declined"=>"Declined after comparing alternatives","rejected"=>"Employer ended the process","withdrawn"=>"Candidate withdrew","silent"=>"No confirmed response","closed"=>"Opening closed",_=>""},
                "reason":reason,
                "tags":match i%5{0=>"Priority, Remote",1=>"Portfolio, Product",2=>"Preparation, Hybrid",3=>"Follow-up, Referral",_=>"Long-term, Research"}
            }
        }))?;
        let id = write_row(tx, item, Option::None)?;
        let created_at = stamp(tx, &created)?;
        tx.execute(
            "UPDATE applications SET created_at=? WHERE id=?",
            params![created_at, id],
        )?;
        tx.execute(
            "UPDATE events SET created_at=? WHERE application_id=?",
            params![created_at, id],
        )?;
        for (n, event) in history.iter().enumerate() {
            if !crate::statuses::BUILTIN.contains(event) {
                crate::statuses::register(tx, event)?;
            }
            let lag = if n == 1 && i.is_multiple_of(13) {
                0
            } else {
                spacing * n as i32
            };
            let at = stamp(tx, &day(tx, today, (start + lag).min(-1))?)?;
            tx.execute(
                "INSERT INTO events(application_id,status,created_at) VALUES(?,?,?)",
                params![id, event, at],
            )?;
        }
        tx.execute(
            "UPDATE applications SET status=?,archived=? WHERE id=?",
            params![status, archived, id],
        )?;
        if archived {
            tx.execute(
                "INSERT INTO events(application_id,status,created_at) VALUES(?,'archived',?)",
                params![id, stamp(tx, &day(tx, today, -1)?)?],
            )?;
        }
        stages(tx, id, flow, today, start, spacing, i)?;
        if history.contains(&"offer") {
            let deadline = if status == "offer" {
                day(tx, today, if cycle == 4 { -2 } else { 1 + (i % 12) as i32 })?
            } else {
                last_day.clone()
            };
            tx.execute("UPDATE offers SET salary=?,currency=?,basis=?,deadline=?,conditions=?,responsibilities=?,prospects=?,rating=? WHERE application_id=?",
                params![amount+base/5,currency,if i.is_multiple_of(3){"net"}else{"gross"},deadline,
                    "Monthly pay; annual review; learning budget. Fictional terms.",
                    "Own a small project; work with the team on quality and delivery.",
                    "Mentorship, a clearer career path and periodic scope reviews.",rating,id])?;
        }
        if !terminal && !archived && i.is_multiple_of(8) {
            let due = format!("{}T09:00", day(tx, today, 1 + (i % 6) as i32)?);
            tx.execute(
                "INSERT INTO reminders(application_id,title,due,repeat_days) VALUES(?,?,?,?)",
                params![
                    id,
                    if i.is_multiple_of(16) {
                        "Prepare for interview"
                    } else {
                        "Request feedback"
                    },
                    due,
                    if i.is_multiple_of(16) { 7 } else { 0 }
                ],
            )?;
        }
    }
    for (i, company) in COMPANIES.iter().enumerate() {
        tx.execute(
            "INSERT INTO company_profiles(company,notes,rating) VALUES(?,?,?)",
            params![
                company,
                format!(
                    "## Demo company profile\n{}\n\nAll details are hypothetical.",
                    COMPANY_NOTES[i % COMPANY_NOTES.len()]
                ),
                2 + i % 4
            ],
        )?;
    }
    for (title, offset, repeat, done) in [
        ("Review this week's application strategy", 1, 7, false),
        ("Compare offer terms", 3, 0, false),
        ("Practice behavioural interview examples", 2, 3, false),
        ("Update tailored resume", -2, 0, true),
        ("Send a follow-up draft", -1, 0, false),
        ("Подготовить портфолио", 4, 0, false),
    ] {
        let due = format!("{}T10:00", day(tx, today, offset)?);
        tx.execute(
            "INSERT INTO reminders(title,due,repeat_days,done,notified) VALUES(?,?,?,?,?)",
            params![title, due, repeat, done, offset <= 0],
        )?;
    }
    tx.execute(
        "UPDATE reminders SET notified=1 WHERE due<=strftime('%Y-%m-%dT%H:%M','now','localtime')",
        [],
    )?;
    Ok(())
}

// Run once, inside the fresh seed or the v11 → v12 migration of an already
// marked DEV database. Do not recreate deleted records, infer a role from free
// text, touch user-created applications, or overwrite previously assigned IDs.
pub(crate) fn enrich_resumes(tx: &Transaction, upgrading: bool) -> Result<()> {
    const PROFILES: [&str; 3] = [
        "Software Engineering",
        "Product and Design",
        "Data and Operations",
    ];
    // The feature was requested for DEV even when existing jobs were edited or
    // removed. Populate the new catalog once, independently of attribution.
    let mut versions = [[0_i64; 2]; 3];
    for (group, name) in PROFILES.iter().enumerate() {
        tx.execute("INSERT INTO resume_profiles(name) VALUES(?)", [name])?;
        let profile = tx.last_insert_rowid();
        for (v, id) in versions[group].iter_mut().enumerate() {
            let label = format!("v{}", v + 1);
            tx.execute(
                "INSERT INTO resume_versions(profile_id,label,pdf) VALUES(?,?,?)",
                params![profile, label, crate::resumes::sample_pdf(name, &label)],
            )?;
            *id = tx.last_insert_rowid();
        }
    }
    // The old seed didn't record its anchor day separately. Recover it from
    // known sample URLs and their deterministic creation offsets; never infer
    // an attachment for a user card. A changed timestamp can't shift the whole
    // baseline if the other intact examples agree.
    let baseline = if upgrading {
        let mut days = std::collections::BTreeMap::<String, usize>::new();
        let mut q=tx.prepare("SELECT date(created_at,'unixepoch','localtime',?3) FROM applications WHERE id=?1 AND url=?2")?;
        for i in 0..176usize {
            let values = params![
                i as i64 + 1,
                format!("https://example.invalid/demo-vacancy/{i}"),
                format!("+{} days", sample_age(i) + 1)
            ];
            let mut row = q.query(values)?;
            if let Some(date) = row
                .next()?
                .and_then(|r| r.get::<_, Option<String>>(0).ok().flatten())
            {
                *days.entry(date).or_default() += 1;
            }
        }
        let Some((day, _)) = days.into_iter().max_by_key(|(_, n)| *n) else {
            return Ok(());
        };
        let mut db = Connection::open_in_memory()?;
        crate::migrate(&mut db)?;
        let reference = db.transaction()?;
        content(&reference, &day)?;
        reference.commit()?;
        Some(db)
    } else {
        None
    };
    for i in 0..176usize {
        let cycle = i / SCENARIOS.len();
        let n = (i * 3 + cycle * 2) % ROLES.len();
        let company = COMPANIES[(i * 5 + cycle) % COMPANIES.len()];
        let role = ROLES[n];
        let position = if cycle.is_multiple_of(3) {
            role.to_owned()
        } else {
            format!(
                "{role} · {}",
                ["Associate", "Mid", "Senior", "Lead"][cycle % 4]
            )
        };
        let resume = RESUMES[(i * 3 + cycle) % RESUMES.len()];
        let url = format!("https://example.invalid/demo-vacancy/{i}");
        let id = i as i64 + 1;
        let notes = if i.is_multiple_of(5) {
            "## Заметки\n- Проверить формат работы\n- Уточнить размер команды\n- Подготовить вопросы к интервью"
        } else {
            "## Preparation\n- Ask about product ownership\n- Clarify working hours\n- Review relevant examples\n\nAll names and recruitment history are fictional."
        };
        let matched:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM applications WHERE id=? AND company=? AND position=? AND url=? AND resume=? AND notes=? AND resume_version_id IS NULL)",
            params![id,company,position,url,resume,notes],|r|r.get(0))?;
        // Keep a visible unassigned cohort in the sample, too.
        if !matched || i.is_multiple_of(17) {
            continue;
        }
        if let Some(reference) = &baseline {
            // Compare every stored card field (including salary, notes,
            // status, links and free text) to a fresh fictional row. A
            // partial match is not enough, even if a sample URL is retained.
            let card = |c: &Connection| {
                c.query_row("SELECT * FROM applications WHERE id=?", [id], |r| {
                    (0..r.as_ref().column_count())
                        .map(|i| r.get::<_, rusqlite::types::Value>(i))
                        .collect::<Result<Vec<_>>>()
                })
            };
            if card(tx)? != card(reference)? {
                continue;
            }
        }
        let group = match n {
            1 | 7 | 9 | 13 => 1,
            4 | 11 | 15 => 2,
            _ => 0,
        };
        let v = (i / 4 + cycle) % 2;
        crate::resumes::assign(tx, id, Some(versions[group][v]))?;
    }
    Ok(())
}

pub(crate) fn initialize(db: &mut Connection) -> Result<()> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    match marker(&tx)? {
        DEV_MARKER => return tx.commit(),
        0 => (),
        _ => return Err(rusqlite::Error::InvalidQuery),
    }
    if !crate::app_mode::empty_records(&tx)? {
        return Err(rusqlite::Error::InvalidQuery);
    }
    let today: String = tx.query_row("SELECT date('now','localtime')", [], |r| r.get(0))?;
    content(&tx, &today)?;
    enrich_resumes(&tx, false)?;
    tx.pragma_update(None, "application_id", DEV_MARKER)?;
    tx.commit()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn count(db: &Connection, sql: &str) -> i64 {
        db.query_row(sql, [], |r| r.get(0)).unwrap()
    }
    #[test]
    fn diverse_seed_is_integral_and_useful_to_all_views() {
        let mut db = Connection::open_in_memory().unwrap();
        crate::migrate(&mut db).unwrap();
        assert!(crate::app_mode::check_database(&db).is_ok()); // interrupted first launch
        initialize(&mut db).unwrap();
        assert_eq!(marker(&db).unwrap(), DEV_MARKER);
        assert_eq!(count(&db, "SELECT count(*) FROM applications"), 176);
        assert!(count(&db, "SELECT count(*) FROM applications WHERE archived=0") > 100);
        assert!(count(&db, "SELECT count(*) FROM applications WHERE archived=1") > 10);
        assert_eq!(
            count(&db, "SELECT count(DISTINCT status) FROM applications"),
            18
        );
        assert!(count(&db, "SELECT count(DISTINCT source) FROM applications") >= 6);
        assert!(count(&db,"SELECT count(DISTINCT substr(coalesce(nullif(applied_on,''),submitted_on),1,7)) FROM applications")>=5);
        assert!(count(&db,"SELECT count(*) FROM applications WHERE applied_on='' AND submitted_on IS NOT NULL")>5);
        assert_eq!(
            count(
                &db,
                "SELECT count(DISTINCT currency) FROM offers WHERE salary IS NOT NULL"
            ),
            4
        );
        assert!(count(&db, "SELECT count(*) FROM stage_versions") > 100);
        assert_eq!(count(&db,"SELECT count(DISTINCT j.value->>'state') FROM stage_versions v,json_each(v.snapshot) j"),5);
        assert!(count(&db, "SELECT count(*) FROM visible_reminders WHERE done=0") > 20);
        assert_eq!(
            count(&db, "SELECT count(*) FROM pragma_foreign_key_check"),
            0
        );
        assert_eq!(
            db.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
                .unwrap(),
            "ok"
        );
        let data = crate::analytics::reports::report(&db, &Default::default()).unwrap();
        assert!(data["summary"]["submitted"].as_u64().unwrap() > 120);
        assert!(data["summary"]["offers"].as_u64().unwrap() > 20);
        for name in [
            "sources",
            "resumes",
            "outcomes",
            "trend",
            "days",
            "waits",
            "flow",
            "stages",
            "paths",
            "salary",
            "ratings",
            "scatter",
            "reasons",
            "questions",
        ] {
            assert!(
                !data[name].as_array().unwrap().is_empty(),
                "Missing chart series: {name}"
            );
        }
        let funnel =
            serde_json::to_value(crate::funnel::calculate(&db, &Default::default()).unwrap())
                .unwrap();
        let buckets = funnel["progress"]["rows"].as_array().unwrap();
        for bucket in [
            "accepted",
            "rejected",
            "withdrawn",
            "silent",
            "closed",
            "archived",
            "unmapped",
            "overdue",
            "scheduled",
            "stale",
            "active",
        ] {
            assert!(
                buckets.iter().any(|row| row["bucket"] == bucket),
                "Missing progress bucket: {bucket}"
            );
        }
        let now: String = db
            .query_row(
                "SELECT strftime('%Y-%m-%dT%H:%M','now','localtime')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(!crate::calendar::next(&db, &now).unwrap().is_empty());
        let overview =
            serde_json::to_value(crate::dashboard::overview(&db, &now).unwrap()).unwrap();
        let activity = overview["activity"].as_array().unwrap();
        assert!(activity
            .iter()
            .rev()
            .take(7)
            .any(|day| day[1].as_u64().unwrap() > 0));
    }

    #[test]
    fn restart_never_reseeds_an_edited_or_cleared_profile() {
        let mut db = Connection::open_in_memory().unwrap();
        crate::migrate(&mut db).unwrap();
        initialize(&mut db).unwrap();
        db.execute(
            "UPDATE applications SET notes='Retain this edit' WHERE id=1",
            [],
        )
        .unwrap();
        initialize(&mut db).unwrap();
        assert_eq!(count(&db, "SELECT count(*) FROM applications"), 176);
        assert_eq!(
            count(
                &db,
                "SELECT count(*) FROM applications WHERE notes='Retain this edit'"
            ),
            1
        );
        db.execute("DELETE FROM applications", []).unwrap();
        initialize(&mut db).unwrap();
        assert_eq!(count(&db, "SELECT count(*) FROM applications"), 0);
    }

    #[test]
    fn seed_failure_rolls_back_the_whole_profile_and_retry_is_safe() {
        let mut db = Connection::open_in_memory().unwrap();
        crate::migrate(&mut db).unwrap();
        db.execute_batch("CREATE TRIGGER fail_seed BEFORE INSERT ON applications
          WHEN (SELECT count(*) FROM applications)>3 BEGIN SELECT RAISE(ABORT,'synthetic error'); END;").unwrap();
        assert!(crate::app_mode::check_database(&db).is_err()); // Unexpected schema is not trusted.
        assert!(initialize(&mut db).is_err());
        assert_eq!(marker(&db).unwrap(), 0);
        assert_eq!(count(&db, "SELECT count(*) FROM applications"), 0);
        assert_eq!(count(&db, "SELECT count(*) FROM events"), 0);
        db.execute_batch("DROP TRIGGER fail_seed;").unwrap();
        assert!(crate::app_mode::check_database(&db).is_ok());
        initialize(&mut db).unwrap();
        assert_eq!(count(&db, "SELECT count(*) FROM applications"), 176);
        assert_eq!(marker(&db).unwrap(), DEV_MARKER);
    }

    #[test]
    fn unmarked_nonempty_data_is_never_changed() {
        let mut db = Connection::open_in_memory().unwrap();
        crate::migrate(&mut db).unwrap();
        db.execute(
            "INSERT INTO applications(company,position) VALUES('Synthetic existing','Unchanged')",
            [],
        )
        .unwrap();
        assert!(crate::app_mode::check_database(&db).is_err());
        assert!(initialize(&mut db).is_err());
        assert_eq!(marker(&db).unwrap(), 0);
        assert_eq!(count(&db, "SELECT count(*) FROM applications"), 1);
    }

    #[test]
    fn sample_registry_has_three_roles_two_distinct_valid_pdfs_and_nonempty_cohorts() {
        let mut db = Connection::open_in_memory().unwrap();
        crate::migrate(&mut db).unwrap();
        initialize(&mut db).unwrap();
        assert_eq!(count(&db, "SELECT count(*) FROM resume_profiles"), 3);
        assert_eq!(
            count(&db, "SELECT count(DISTINCT pdf) FROM resume_versions"),
            6
        );
        let mut q=db.prepare("SELECT pdf,(SELECT count(*) FROM applications WHERE resume_version_id=v.id) FROM resume_versions v").unwrap();
        for row in q
            .query_map([], |r| Ok((r.get::<_, Vec<u8>>(0)?, r.get::<_, i64>(1)?)))
            .unwrap()
        {
            let (pdf, n) = row.unwrap();
            assert!(n > 0);
            crate::resumes::validate_pdf(&pdf).unwrap();
        }
        assert!(
            count(
                &db,
                "SELECT count(*) FROM applications WHERE resume_version_id IS NULL"
            ) > 0
        );
    }

    #[test]
    fn existing_marked_v11_demo_is_enriched_once_without_replacing_any_user_data() {
        let mut db = Connection::open_in_memory().unwrap();
        crate::prepare_connection(&db).unwrap();
        for sql in &crate::MIGRATIONS[..11] {
            db.execute_batch(sql).unwrap();
        }
        let tx = db.transaction().unwrap();
        content(&tx, "2027-01-01").unwrap();
        tx.pragma_update(None, "application_id", DEV_MARKER)
            .unwrap();
        tx.execute_batch("UPDATE applications SET notes='User edit' WHERE id=2;
            DELETE FROM applications WHERE id=3; UPDATE applications SET salary_min=2 WHERE id=6;
            INSERT INTO applications(id,company,position,url,resume) VALUES(1000,'User data','Engineer','https://example.invalid/demo-vacancy/8','Core v3');").unwrap();
        tx.commit().unwrap();
        crate::migrate(&mut db).unwrap();
        assert_eq!(count(&db, "SELECT count(*) FROM resume_versions"), 6);
        assert_eq!(count(&db,"SELECT count(*) FROM applications WHERE (id=2 AND notes='User edit' OR id=1000 OR id=6 AND salary_min=2) AND resume_version_id IS NULL"),3);
        assert_eq!(
            count(&db, "SELECT count(*) FROM applications WHERE id=3"),
            0
        );
        assert!(
            count(
                &db,
                "SELECT count(*) FROM applications WHERE resume_version_id IS NOT NULL"
            ) > 100
        );
        db.execute_batch("UPDATE applications SET resume_version_id=NULL WHERE id=4; UPDATE resume_profiles SET archived=1;").unwrap();
        crate::migrate(&mut db).unwrap();
        initialize(&mut db).unwrap();
        assert_eq!(
            count(&db, "SELECT count(*) FROM resume_profiles WHERE archived=1"),
            3
        );
        assert_eq!(
            count(
                &db,
                "SELECT count(*) FROM applications WHERE id=4 AND resume_version_id IS NULL"
            ),
            1
        );
    }

    #[test]
    fn empty_applications_but_user_resume_registry_is_not_an_empty_dev_database() {
        let mut db = Connection::open_in_memory().unwrap();
        crate::migrate(&mut db).unwrap();
        db.execute(
            "INSERT INTO resume_profiles(name) VALUES('Unmarked role')",
            [],
        )
        .unwrap();
        assert!(crate::app_mode::check_database(&db).is_err());
        assert!(initialize(&mut db).is_err());
        assert_eq!(marker(&db).unwrap(), 0);
    }
    #[test]
    fn empty_marked_v11_demo_gets_all_pdfs_but_no_recreated_applications() {
        let mut db = Connection::open_in_memory().unwrap();
        for sql in &crate::MIGRATIONS[..11] {
            db.execute_batch(sql).unwrap();
        }
        db.pragma_update(None, "application_id", DEV_MARKER)
            .unwrap();
        crate::migrate(&mut db).unwrap();
        assert_eq!(
            count(
                &db,
                "SELECT count(*) FROM resume_versions WHERE pdf IS NOT NULL"
            ),
            6
        );
        assert_eq!(count(&db, "SELECT count(*) FROM applications"), 0);
        initialize(&mut db).unwrap();
        assert_eq!(
            count(
                &db,
                "SELECT count(*) FROM resume_versions WHERE pdf IS NOT NULL"
            ),
            6
        );
    }
}
