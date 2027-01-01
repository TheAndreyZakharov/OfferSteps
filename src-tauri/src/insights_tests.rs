use super::*;
use serde_json::json;

fn database() -> Connection {
    let mut db = Connection::open_in_memory().unwrap();
    crate::migrate(&mut db).unwrap();
    db.execute_batch(r#"
    INSERT INTO applications(company,position,applied_on,status,tags,source,resume,grade,currency,salary_min,salary_max,work_mode,location,rating,reason,archived) VALUES
    ('Альфа','Developer','2026-03-01','rejected','Tech, Дизайн','Board','CV 2','Senior','USD',100,200,'Hybrid','Paris',4,'Budget',1),
    ('Second','Developer','2026-03-01','accepted','Technical','Referral','','Mid','USD',300,NULL,'Remote','Lyon',NULL,'',0),
    ('Other','QA','2026-03-10','silent','','Board','','','EUR',0,100,'','',NULL,'',0),
    ('Saved','QA','','saved','','','','','',NULL,NULL,'','',NULL,'',0);
    "#).unwrap();
    db.execute_batch(r#"
    INSERT INTO events(application_id,status,created_at) VALUES
      (1,'invited',unixepoch('2026-02-28T12:00','utc')),(1,'invited',unixepoch('2026-03-01T12:00','utc')),
      (1,'archived',unixepoch('2026-03-02T12:00','utc')),(1,'restored',unixepoch('2026-03-03T12:00','utc')),
      (1,'rejected',unixepoch('2026-03-03T12:00','utc')),(2,'accepted',unixepoch('2026-03-06T12:00','utc')),
      (3,'silent',unixepoch('2026-03-10T12:00','utc'));
    INSERT INTO stage_versions(application_id,snapshot) VALUES
      (1,'[{"name":"Obsolete","state":"failed","minutes":900}]'),
      (1,'[{"name":"Screen","state":"passed","kind":"interview","scheduled":"2026-03-01T10:00","feedback_at":"2026-03-01T11:30","minutes":30,"preparation":3,"rating":4,"interview_rating":5,"questions":"Why?\nwhy?\nNext?"},{"name":"Task","state":"failed","kind":"other","minutes":180,"reason":"Budget","questions":"Task-only question?"},{"name":"Final","state":"skipped","minutes":10}]'),
      (2,'[{"name":"Screen","state":"scheduled","kind":"interview","minutes":30,"questions":"Planned question?"}]');
    UPDATE offers SET salary=200,currency='USD',basis='gross',rating=5 WHERE application_id=2;
    "#).unwrap();
    db
}

#[test]
fn evidence_denominators_and_no_implied_milestones() {
    let db = database();
    let r = report(&db, &InsightFilter::default()).unwrap();
    let s = &r["summary"];
    assert_eq!(s["submitted"], 3);
    assert_eq!(s["offers"], 1);
    assert_eq!(s["offerMean"], 5.0);
    assert_eq!(s["replyMean"], 2.5);
    assert_eq!(s["replyMedian"], 2.5);
    assert_eq!(s["replyN"], 2);
    assert_eq!(s["interviewN"], 1);
    assert_eq!(s["interviewSum"], 30);
    assert_eq!(s["interviewMean"], 30.0);
    assert_eq!(
        r["stages"][0],
        json!(["Screen", 2, 1, 0, 1, 0, 30.0, 1, 1.0, 1, 0])
    );
    assert_eq!(r["paths"], json!([["Screen", "Task", 1, 1]]));
    assert_eq!(r["questions"], json!([["Next?", 1], ["Why?", 1]]));
    assert_eq!(r["salary"], json!([["USD", "gross", 1, 200.0]]));
    assert_eq!(r["flow"], json!([["invited", "rejected", 1]]));
    assert_eq!(r["scatter"], json!([[3, 4, 1]]));
    assert_eq!(r["trend"], json!([["2026-03", 3, 1]]));
    for (kind, key, extra, n) in [
        ("cohort", "", "", 3),
        ("stage", "Screen", "", 2),
        ("question", "why?", "", 1),
        ("scatter", "3", "4", 1),
        ("flow", "invited", "rejected", 1),
        ("reason", "budget", "employer", 1),
        ("path", "Screen", "Task", 1),
        ("interview", "", "", 1),
        ("outcome", "silent", "", 1),
        ("day", "2026-03-01", "", 2),
        ("salary", "USD", "gross", 1),
        ("rating", "vacancy", "", 1),
        ("reply", "", "", 2),
    ] {
        let f = Facet {
            kind: kind.into(),
            key: key.into(),
            extra: extra.into(),
        };
        assert_eq!(
            f.members(&db, &InsightFilter::default(), 0).unwrap().len(),
            n,
            "{kind}"
        );
    }
}

#[test]
fn filters_intersect_validate_and_do_not_mix_currencies_or_tag_prefixes() {
    let db = database();
    let mut f:InsightFilter=serde_json::from_value(json!({
        "from":"2026-03-01","until":"2026-03-01","tag":"дизайн","company":"аль","position":"velo","grade":"senior","location":"par",
        "source":"board","resume":"CV 2","workMode":"hybrid","stage":"screen","reason":"budget","minRating":4,
        "minSalary":150,"maxSalary":150,"currency":"usd"
    })).unwrap();
    assert_eq!(report(&db, &f).unwrap()["summary"]["submitted"], 1);
    f.tag = Some("Te".into());
    let empty = report(&db, &f).unwrap();
    assert_eq!(empty["summary"]["submitted"], 0);
    assert!(empty["summary"]["replyMedian"].is_null());
    assert_eq!(empty["stages"], json!([]));
    for bad in [
        json!({"from":"2026-02-30"}),
        json!({"from":"2026-03-02","until":"2026-03-01"}),
        json!({"minSalary":50}),
        json!({"minRating":0}),
    ] {
        assert!(report(&db, &serde_json::from_value(bad).unwrap()).is_err());
    }
}

#[test]
fn unlike_salaries_unknown_times_and_separate_rating_dimensions() {
    let db = database();
    db.execute_batch(r#"
    INSERT INTO applications(company,position,applied_on,status,company_rating) VALUES
    ('Second','A','2026-03-01','offer',1),('Third','B','2026-03-02','offer',2),('Fourth','C','2026-03-03','offer',4),('Fifth','D','2026-03-04','offer',5);
    INSERT INTO events(application_id,status,created_at) VALUES
    (5,'offer',unixepoch('2026-03-01T12:00','utc')),(6,'offer',unixepoch('2026-03-02T12:00','utc')),
    (7,'offer',unixepoch('2026-03-03T12:00','utc')),(8,'offer',unixepoch('2026-02-01T12:00','utc'));
    UPDATE offers SET salary=80,currency='USD',basis='net' WHERE application_id=5;
    UPDATE offers SET salary=100,currency='eur',basis='gross' WHERE application_id=6;
    UPDATE offers SET salary=100,currency='USD',basis='' WHERE application_id=7;
    UPDATE offers SET salary=160,currency='USD',basis='gross' WHERE application_id=8;
    INSERT INTO company_profiles(company,rating) VALUES('Second',3);
    INSERT INTO stage_versions(application_id,snapshot) VALUES
    (5,'[{"name":"Screen","state":"passed","scheduled":"2026-04-01T09:00","feedback_at":"2026-04-01T08:00","minutes":60},{"name":"Interview","state":"failed","kind":"interview"}]');
    "#).unwrap();
    let r = report(&db, &InsightFilter::default()).unwrap();
    assert_eq!(
        r["salary"],
        json!([
            ["USD", "gross", 2, 180.0],
            ["EUR", "gross", 1, 100.0],
            ["USD", "net", 1, 80.0]
        ])
    );
    assert_eq!(r["summary"]["offers"], 5);
    assert_eq!(r["summary"]["offerN"], 4);
    assert_eq!(r["summary"]["completedInterviews"], 2);
    assert_eq!(r["summary"]["interviewN"], 1);
    let screen = &r["stages"][0];
    assert_eq!(&screen[0], "Screen");
    assert_eq!(screen[8], 1.0);
    assert_eq!(screen[9], 1);
    assert_eq!(r["milestones"], json!([7, 1, 0, 5, 1]));
    assert_eq!(r["adjacent"], json!([1, 0, 0, 1]));
    assert!(r["ratings"]
        .as_array()
        .unwrap()
        .contains(&json!(["company", 5, 3.4])));
    assert!(r["sources"]
        .as_array()
        .unwrap()
        .contains(&json!(["Board", 2, 1, 0])));
}

#[test]
fn stable_paging_and_chart_limits() {
    let db = database();
    db.execute_batch("WITH RECURSIVE seq(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM seq WHERE n<68)
        INSERT INTO applications(company,position,applied_on,source) SELECT 'Page','P','2026-03-03','Source '||n FROM seq").unwrap();
    let f = InsightFilter {
        company: Some("Page".into()),
        ..Default::default()
    };
    let report = report(&db, &f).unwrap();
    assert_eq!(report["summary"]["submitted"], 68);
    assert_eq!(report["sources"].as_array().unwrap().len(), 20);
    let facet = Facet {
        kind: "cohort".into(),
        key: String::new(),
        extra: String::new(),
    };
    let a = facet.members(&db, &f, 0).unwrap();
    let b = facet.members(&db, &f, 30).unwrap();
    assert_eq!(a.len(), 31);
    assert_eq!(b.len(), 31);
    assert_eq!(a[30], b[0]);
    assert!(a[0].0 > a[29].0);
    assert_eq!(facet.members(&db, &f, 60).unwrap().len(), 8);
}

#[test]
fn pre_submission_milestones_are_not_forward_conversions_or_measured_responses() {
    let mut db = Connection::open_in_memory().unwrap();
    crate::migrate(&mut db).unwrap();
    db.execute_batch("INSERT INTO applications(company,position,applied_on) VALUES
       ('A','Prior events',''),('B','Later invite',''),('C','Prior day','2026-03-03'),
       ('D','Same manual day','2026-03-03'),('E','Invited twice','2026-03-03');
       INSERT INTO events(application_id,status,created_at) VALUES
       (1,'invited',unixepoch('2026-03-02T09:00','utc')),(1,'offer',unixepoch('2026-03-02T10:00','utc')),(1,'applied',unixepoch('2026-03-02T11:00','utc')),
       (2,'applied',unixepoch('2026-03-02T09:00','utc')),(2,'invited',unixepoch('2026-03-02T11:00','utc')),
       (3,'invited',unixepoch('2026-03-02T11:00','utc')),(4,'invited',unixepoch('2026-03-03T11:00','utc')),
       (5,'invited',unixepoch('2026-03-02T11:00','utc')),(5,'invited',unixepoch('2026-03-05T11:00','utc'));").unwrap();
    let r = report(&db, &InsightFilter::default()).unwrap();
    let funnel =
        serde_json::to_value(crate::funnel::calculate(&db, &Default::default()).unwrap()).unwrap();
    assert_eq!(r["milestones"], json!([5, 5, 0, 1, 0]));
    assert_eq!(r["adjacent"], json!([3, 0, 0, 0]));
    assert_eq!(r["milestones"], funnel["counts"]);
    assert_eq!(r["adjacent"], funnel["overlap"]);
    assert_eq!(r["summary"]["replyN"], 3);
    assert_eq!(r["summary"]["offerN"], 0);
}

#[test]
fn every_detail_and_all_time_overview_respects_role_version_and_unassigned_scope() {
    use crate::resumes::{scoped, Scope::*};
    let mut db = database();
    db.execute_batch(
        "INSERT INTO resume_profiles(id,name) VALUES(1,'Role'),(2,'Other');
       INSERT INTO resume_versions(id,profile_id,label) VALUES(11,1,'v1'),(21,2,'v1');
       UPDATE applications SET resume_version_id=11 WHERE id IN (1,4);
       UPDATE applications SET resume_version_id=21 WHERE id=2;",
    )
    .unwrap();
    for (s, expected, metrics_n) in [
        (Profile { id: 1 }, vec![1], 2),
        (Version { id: 11 }, vec![1], 2),
        (Version { id: 21 }, vec![2], 1),
        (Unassigned, vec![3], 1),
        (Version { id: 99 }, vec![], 0),
    ] {
        scoped(&mut db, Some(s), |c| {
            let f = InsightFilter::default();
            let r = report(c, &f)?;
            let facet = Facet {
                kind: "cohort".into(),
                key: String::new(),
                extra: String::new(),
            };
            let detail = facet
                .members(c, &f, 0)?
                .into_iter()
                .map(|r| r.0)
                .collect::<Vec<_>>();
            assert_eq!(detail, expected);
            assert_eq!(r["summary"]["submitted"], json!(expected.len()));
            assert_eq!(crate::analytics::calculate(c)?.total, metrics_n);
            Ok(())
        })
        .unwrap();
    }
}
