use crate::Database;
use rusqlite::{params, Connection, Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::State;

const COHORT: &str = include_str!("insights_cohort.sql");
const REPORT: &str = include_str!("insights_report.sql");

#[derive(Default, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct InsightFilter {
    from: Option<String>,
    until: Option<String>,
    company: Option<String>,
    position: Option<String>,
    grade: Option<String>,
    source: Option<String>,
    resume: Option<String>,
    work_mode: Option<String>,
    location: Option<String>,
    tag: Option<String>,
    stage: Option<String>,
    reason: Option<String>,
    currency: Option<String>,
    min_salary: Option<i64>,
    max_salary: Option<i64>,
    min_rating: Option<u8>,
}

impl InsightFilter {
    fn bind(&self, db: &Connection) -> Result<String> {
        for day in [&self.from, &self.until].into_iter().flatten() {
            // '+0 days' normalizes impossible dates consistently across SQLite versions.
            if day.len() != 10
                || !db.query_row("SELECT date(?,'+0 days') IS ?", params![day, day], |r| {
                    r.get::<_, bool>(0)
                })?
            {
                return Err(Error::InvalidQuery);
            }
        }
        if matches!((&self.from,&self.until),(Some(a),Some(b)) if a>b)
            || matches!((self.min_salary,self.max_salary),(Some(a),Some(b)) if a>b)
            || [self.min_salary, self.max_salary]
                .into_iter()
                .flatten()
                .any(|n| !(0..=999_999_999_999).contains(&n))
            || ((self.min_salary.is_some() || self.max_salary.is_some())
                && self
                    .currency
                    .as_ref()
                    .is_none_or(|c| c.len() != 3 || !c.bytes().all(|b| b.is_ascii_alphabetic())))
            || self.min_rating.is_some_and(|r| !(1..=5).contains(&r))
        {
            return Err(Error::InvalidQuery);
        }
        serde_json::to_string(self).map_err(|_| Error::InvalidQuery)
    }
}

pub(crate) fn report(db: &Connection, filter: &InsightFilter) -> Result<Value> {
    let data: String = db.query_row(&format!("{COHORT} {REPORT}"), [filter.bind(db)?], |r| {
        r.get(0)
    })?;
    serde_json::from_str(&data).map_err(|_| Error::InvalidQuery)
}

#[derive(Debug, Deserialize)]
pub struct Facet {
    kind: String,
    #[serde(default)]
    key: String,
    #[serde(default)]
    extra: String,
}

impl Facet {
    fn members(
        &self,
        db: &Connection,
        filter: &InsightFilter,
        offset: u32,
    ) -> Result<Vec<(i64, String, String, String)>> {
        // Fixed SQL fragments only. User values are always bound, including facet labels.
        let matches = match self.kind.as_str() {
            "cohort" => "1",
            "offers" => "offered",
            "invited" => "invited",
            "interviewed" => "interviewed",
            "accepted" => "accepted",
            "source" => "source=?2",
            "resume" => "resume=?2",
            "completedInterviews" => "id IN (SELECT app FROM st WHERE kind='interview' AND decided)",
            "reply" => "wait IS NOT NULL",
            "offerWait" => "offer_wait IS NOT NULL",
            "interview" => "id IN (SELECT app FROM st WHERE kind='interview' AND decided AND minutes>0)",
            "outcome" => "outcome=?2",
            "month" => "substr(day,1,7)=?2",
            "monthOffers" => "substr(day,1,7)=?2 AND offered",
            "day" => "day=?2",
            "bucket" => "id IN (SELECT id FROM waits WHERE bucket=?2)",
            "flow" => "id IN (SELECT app FROM flows WHERE src=?2 AND dest=?3)",
            "stage" => "id IN (SELECT app FROM st WHERE name=?2)",
            "path" => "id IN (SELECT app FROM paths WHERE prev=?2 AND name=?3 AND prev_state='passed' AND state IN ('passed','failed'))",
            "salary" => "id IN (SELECT app FROM terms WHERE currency=?2 AND basis=?3)",
            "rating" => "id IN (SELECT app FROM reviews WHERE dim=?2)",
            "scatter" => "id IN (SELECT app FROM st WHERE preparation=CAST(?2 AS INTEGER) AND performance=CAST(?3 AS INTEGER))",
            "reason" => "id IN (SELECT app FROM reasons WHERE fold(name)=fold(?2) AND party=?3)",
            "question" => "id IN (SELECT app FROM questions WHERE key=fold(?2))",
            _ => return Err(Error::InvalidQuery),
        };
        let sql=format!("{COHORT} SELECT id,company,position,day FROM facts WHERE {matches} ORDER BY day DESC,id DESC LIMIT 31 OFFSET ?4");
        let mut stmt = db.prepare(&sql)?;
        let rows = stmt.query_map(
            params![filter.bind(db)?, self.key, self.extra, offset],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )?;
        rows.collect()
    }
}

#[tauri::command]
pub async fn insights(
    db: State<'_, Database>,
    scope: Option<crate::resumes::Scope>,
    filter: InsightFilter,
) -> std::result::Result<Value, String> {
    crate::resumes::read(db, scope, move |conn| report(conn, &filter)).await
}

#[tauri::command]
pub async fn insight_members(
    db: State<'_, Database>,
    scope: Option<crate::resumes::Scope>,
    filter: InsightFilter,
    facet: Facet,
    offset: u32,
) -> std::result::Result<Vec<(i64, String, String, String)>, String> {
    crate::resumes::read(db, scope, move |conn| facet.members(conn, &filter, offset)).await
}

#[cfg(test)]
#[path = "insights_tests.rs"]
mod tests;
