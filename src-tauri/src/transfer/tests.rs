use super::*;
fn db() -> Connection {
    let mut db = Connection::open_in_memory().unwrap();
    crate::migrate(&mut db).unwrap();
    db
}
fn seed(db: &Connection) {
    db.execute_batch(r#"
 INSERT INTO applications(id,company,position,notes,status,applied_on,salary_min,salary_max,tags) VALUES(8,'Тест, S.A.','Engineer',' =addition','offer','2026-12-30',150,270,'Research, Local'),(12,'Archive','Other','''quoted','saved','',NULL,NULL,'');
 UPDATE applications SET archived=1 WHERE id=12;
 INSERT INTO events(application_id,status,created_at) VALUES(8,'applied',12345678),(8,'offer',12345679),(12,'saved',12345680);
 INSERT INTO custom_statuses VALUES('Reference check');
 INSERT INTO stage_versions(application_id,snapshot,created_at) VALUES(8,'[{"key":"s","name":"Interview","state":"scheduled","scheduled":"2099-06-12T15:00"}]',3456789),(8,'[{"key":"s","name":"Interview","state":"passed"}]',3456799);
 INSERT INTO company_profiles VALUES('Тест, S.A.','{"example":true}',4);
 UPDATE offers SET conditions='Synthetic agreement',rating=4,deadline='2099-05-01' WHERE application_id=8;
 INSERT INTO reminders(title,due,repeat_days) VALUES('Reminder','2099-03-21T12:00',3);
 UPDATE reminders SET notified=1,done=1 WHERE origin='offer';
 "#).unwrap();
}
fn count(db: &Connection) -> usize {
    db.query_row("SELECT count(*) FROM applications", [], |r| r.get(0))
        .unwrap()
}
#[test]
fn every_json_record_round_trips_and_refuses_nonempty_target() {
    let source = db();
    seed(&source);
    let (bytes, c) = encode(&source, Format::Json, Scope::All).unwrap();
    assert_eq!(c.applications, 2);
    assert!(c.related >= 8);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("portable.json");
    save_file(&path, Format::Json, &bytes).unwrap();
    let (fmt, data) = read_file(&path).unwrap();
    assert_eq!(fmt, Format::Json);
    let mut target = db();
    assert_eq!(data.perform(&mut target, false).unwrap(), c);
    assert_eq!(count(&target), 0);
    assert_eq!(data.perform(&mut target, true).unwrap(), c);
    assert_eq!(encode(&target, fmt, Scope::All).unwrap().0, bytes);
    assert_eq!(data.perform(&mut target, true), Err("occupied"));
    assert!(target
        .db_config(rusqlite::config::DbConfig::SQLITE_DBCONFIG_ENABLE_TRIGGER)
        .unwrap());
}
#[test]
fn invalid_json_links_rollback_all_tables_and_restore_triggers() {
    let source = db();
    seed(&source);
    let (bytes, _) = encode(&source, Format::Json, Scope::All).unwrap();
    let mut json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    json["tables"]["events"]["rows"][0][1] = 77777.into();
    let bad = Import::Full(serde_json::from_value(json).unwrap());
    let mut target = db();
    assert_eq!(bad.perform(&mut target, true), Err(INVALID));
    assert_eq!(count(&target), 0);
    assert!(target
        .db_config(rusqlite::config::DbConfig::SQLITE_DBCONFIG_ENABLE_TRIGGER)
        .unwrap());
}
#[test]
fn each_tabular_format_exports_literal_text_and_skips_duplicates() {
    for fmt in [Format::Csv, Format::Xlsx] {
        let source = db();
        seed(&source);
        let (bytes, c) = encode(&source, fmt, Scope::Active).unwrap();
        assert_eq!(c.applications, 1);
        if fmt == Format::Csv {
            assert!(String::from_utf8_lossy(&bytes).contains("' =addition"))
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(format!("file.{}", fmt.ext()));
        save_file(&path, fmt, &bytes).unwrap();
        let (_, import) = read_file(&path).unwrap();
        let mut target = db();
        assert_eq!(import.perform(&mut target, false).unwrap(), c);
        assert_eq!(count(&target), 0);
        assert_eq!(import.perform(&mut target, true).unwrap(), c);
        assert_eq!(import.perform(&mut target, true).unwrap().skipped, 1);
        let terms = target
            .query_row("SELECT notes,tags,salary_max FROM applications", [], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                ))
            })
            .unwrap();
        assert_eq!(terms, (" =addition".into(), "Research, Local".into(), 270));
        assert_eq!(
            target
                .query_row("SELECT count(*) FROM offers", [], |r| r.get::<_, usize>(0))
                .unwrap(),
            1
        );
        assert_eq!(
            encode(&source, fmt, Scope::Archived)
                .unwrap()
                .1
                .applications,
            1
        );
    }
}
#[test]
fn tabular_validation_is_atomic_and_does_not_treat_status_labels_as_sql() {
    let mut target = db();
    let text = b"company,position,status,salary_min\nA,B,Next step,200\nC,D,applied,-1\n";
    let data = Import::Cards(sheets::read(text, Format::Csv).unwrap());
    assert_eq!(data.perform(&mut target, true), Err(INVALID));
    assert_eq!(count(&target), 0);
    let count: usize = target
        .query_row("SELECT count(*) FROM custom_statuses", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 0);
    assert!(sheets::read(b"company,position,stage\nA,B,C", Format::Csv).is_err());
    assert!(sheets::read(b"company,company,position\nA,B,C", Format::Csv).is_err());
}
#[test]
fn excel_rejects_formulas_extra_sheets_and_oversized_positions() {
    use rust_xlsxwriter::Workbook;
    for mode in [0, 1, 2] {
        let mut b = Workbook::new();
        let s = b.add_worksheet();
        s.write_string(0, 0, "company").unwrap();
        s.write_string(0, 1, "position").unwrap();
        s.write_string(1, 0, "Sample").unwrap();
        match mode {
            0 => {
                s.write_formula(1, 1, "=1+2").unwrap();
            }
            1 => {
                b.add_worksheet();
            }
            _ => {
                s.write_string(1, 500, "unexpected").unwrap();
            }
        }
        let bytes = b.save_to_buffer().unwrap();
        let err = sheets::read(&bytes, Format::Xlsx).err().unwrap();
        assert_eq!(err, ["formula", "sheets", LIMIT][mode]);
    }
}
#[test]
fn preview_tokens_are_one_shot_and_failed_exports_keep_existing_files() {
    let s = ImportSlot::default();
    let p = s
        .store(Import::Cards(vec![]), Format::Csv, Counts::default())
        .unwrap();
    assert!(s.take(p.token + 1).is_err());
    assert!(s.take(p.token).is_ok());
    assert!(s.take(p.token).is_err());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("keep.json");
    fs::write(&path, b"already here").unwrap();
    assert_eq!(save_file(&path, Format::Csv, b"not csv"), Err("extension"));
    assert_eq!(fs::read(&path).unwrap(), b"already here");
    let path = dir.path().join("large.csv");
    fs::File::create(&path)
        .unwrap()
        .set_len(BYTES as u64 + 1)
        .unwrap();
    assert_eq!(read_file(&path).err(), Some(LIMIT));
}

#[test]
fn preview_keeps_the_selected_bytes_and_rechecks_new_matches() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("records.csv");
    fs::write(&path, b"company,position\nA,Designer\nB,Lead\n").unwrap();
    let (_, data) = read_file(&path).unwrap();
    let mut target = db();
    assert_eq!(data.perform(&mut target, false).unwrap().applications, 2);
    fs::write(&path, b"company,position\nC,Unreviewed\n").unwrap();
    target.execute("INSERT INTO applications(company,position,notes) VALUES('A','Designer','Existing note')",[]).unwrap();
    let counts = data.perform(&mut target, true).unwrap();
    assert_eq!((counts.applications, counts.skipped), (1, 1));
    let names: String = target
        .query_row(
            "SELECT group_concat(company,',') FROM (SELECT company FROM applications ORDER BY id)",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(names, "A,B");
    assert_eq!(
        target
            .query_row(
                "SELECT notes FROM applications WHERE company='A'",
                [],
                |r| r.get::<_, String>(0)
            )
            .unwrap(),
        "Existing note"
    );
}
#[test]
fn json_refuses_unknown_tables_duplicate_keys_and_nested_cells() {
    let (bytes, _) = encode(&db(), Format::Json, Scope::All).unwrap();
    let text = String::from_utf8(bytes).unwrap();
    let twice = text.replacen(
        "\"tables\":{",
        "\"tables\":{\"events\":{\"columns\":[],\"rows\":[]},",
        1,
    );
    assert!(serde_json::from_str::<archive::Archive>(&twice).is_err());
    let mut j: serde_json::Value = serde_json::from_str(&text).unwrap();
    j["tables"]["applications"]["rows"] = serde_json::json!([[{"unexpected":[1,2]}]]);
    assert!(serde_json::from_value::<archive::Archive>(j).is_err());
    let target = db();
    target
        .execute("CREATE TABLE later_version_data(value TEXT)", [])
        .unwrap();
    assert_eq!(
        encode(&target, Format::Json, Scope::All).err(),
        Some("version")
    );
}
#[test]
fn csv_quotes_remain_reversible_for_apostrophes_formulas_and_multiline_notes() {
    let source = db();
    let notes = [
        "'ordinary",
        "'=literal",
        "  =formula",
        "\t+value",
        "＠named",
        "line one,\"quoted\"\nline two",
    ];
    for (i, note) in notes.iter().enumerate() {
        source
            .execute(
                "INSERT INTO applications(company,position,notes) VALUES(?,'Role',?)",
                rusqlite::params![format!("Sample {i}"), note],
            )
            .unwrap();
    }
    let (bytes, _) = encode(&source, Format::Csv, Scope::All).unwrap();
    let text = std::str::from_utf8(&bytes).unwrap();
    for pattern in [
        "''ordinary",
        "''=literal",
        "'  =formula",
        "'\t+value",
        "'＠named",
    ] {
        assert!(text.contains(pattern));
    }
    let mut target = db();
    Import::Cards(sheets::read(&bytes, Format::Csv).unwrap())
        .perform(&mut target, true)
        .unwrap();
    let mut stmt = target
        .prepare("SELECT notes FROM applications ORDER BY id")
        .unwrap();
    let saved = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .unwrap()
        .collect::<rusqlite::Result<Vec<_>>>()
        .unwrap();
    assert_eq!(saved, notes);
}

fn complete_fixture() -> Connection {
    let source = db();
    seed(&source);
    source.execute_batch(r#"
      INSERT INTO applications(id,company,position,notes,status,tags,created_at) VALUES(1000000000000017,'=Synthetic','Lead','@literal','Reference check','Blue, Red',1735689600);
      INSERT INTO company_profiles VALUES('Profile only','+Private preparation',3);
      INSERT INTO events(id,application_id,status,created_at) VALUES(1000000000000017,1000000000000017,'Reference check',1735689600);
      INSERT INTO stage_versions(id,application_id,snapshot,created_at) VALUES
        (10,8,'[{"key":"technical","name":"Technical interview","kind":"interview","state":"passed","scheduled":"2026-12-31T10:30","minutes":45,"participants":"Panel","questions":"=questions","answers":"-answers","feedback":"Feedback","feedback_at":"2026-12-31T15:20","interview_rating":4,"rating":5,"preparation":3,"notes":"Notes","result":"Passed","reason":"","recommendations":"Practice"},{"key":"final","name":"Final round","state":"pending"}]',1735689600),
        (11,12,'[]',1735689601);
      UPDATE offers SET salary=123456,currency='GBP',basis='gross',responsibilities='@literal formula trigger' WHERE application_id=8;
      INSERT INTO reminders(application_id,title,due,repeat_days,done,notified) VALUES(8,'=Manual reminder','2099-10-31T09:00',1,1,1);
    "#).unwrap();
    source
}
#[test]
fn complete_workbook_includes_all_business_entities_and_ordered_stage_history() {
    use calamine::{Data, Reader, Xlsx};
    use std::io::Cursor;
    let source = complete_fixture();
    let (archive, expected) = capture(&source).unwrap();
    let (xlsx, counts) = encode(&source, Format::Workbook, Scope::All).unwrap();
    assert_eq!(counts, expected);
    assert_eq!(counts.applications, 3);
    assert_eq!(
        encode(&source, Format::Workbook, Scope::Archived).err(),
        Some("scope")
    );
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("complete.xlsx");
    save_file(&path, Format::Workbook, &xlsx).unwrap();
    assert_eq!(read_file(&path).err(), Some("sheets"));
    let mut book = Xlsx::new(Cursor::new(xlsx)).unwrap();
    assert_eq!(
        book.sheet_names(),
        [
            "Read me",
            "Applications",
            "Companies",
            "Status history",
            "Stage revisions",
            "Stages",
            "Offers",
            "Reminders",
            "Statuses"
        ]
    );
    for name in book.sheet_names() {
        assert!(book.worksheet_formula(&name).unwrap().is_empty());
    }
    let apps = book.worksheet_range("Applications").unwrap();
    assert_eq!(apps.height(), 4);
    let get = |name: &str| {
        apps.rows()
            .next()
            .unwrap()
            .iter()
            .position(|d| *d == Data::String(name.into()))
            .unwrap()
    };
    for name in &archive.tables["applications"].columns {
        assert!(
            apps.rows()
                .next()
                .unwrap()
                .contains(&Data::String(name.clone())),
            "missing {name}"
        );
    }
    assert_eq!(
        apps[(3, get("id"))],
        Data::String("1000000000000017".into())
    );
    assert_eq!(apps[(3, get("company"))], Data::String("=Synthetic".into()));
    assert_eq!(apps[(3, get("notes"))], Data::String("@literal".into()));
    assert_eq!(apps[(3, get("tags"))], Data::String("Blue, Red".into()));
    let Data::DateTime(dt) = apps[(3, get("created_at_utc"))] else {
        panic!("expected UTC datetime")
    };
    assert_eq!(dt.to_ymd_hms_milli(), (2025, 1, 1, 0, 0, 0, 0));
    let companies = book.worksheet_range("Companies").unwrap();
    assert_eq!(companies.height(), 5);
    assert!(companies
        .rows()
        .any(|r| r.contains(&Data::String("+Private preparation".into()))));
    for (table_name, sheet) in [
        ("events", "Status history"),
        ("offers", "Offers"),
        ("reminders", "Reminders"),
        ("stage_versions", "Stage revisions"),
    ] {
        let data = book.worksheet_range(sheet).unwrap();
        assert_eq!(
            data.height(),
            archive.tables[table_name].rows.len() + 1,
            "{sheet}"
        );
        if table_name != "stage_versions" {
            for name in &archive.tables[table_name].columns {
                assert!(
                    data.rows()
                        .next()
                        .unwrap()
                        .contains(&Data::String(name.clone())),
                    "{sheet}.{name}"
                );
            }
        }
    }
    let revisions = book.worksheet_range("Stage revisions").unwrap();
    assert!(revisions
        .rows()
        .any(|r| r[0] == Data::Float(11.) && r[4] == Data::Float(1.) && r[7] == Data::Float(0.)));
    let stages = book.worksheet_range("Stages").unwrap();
    assert_eq!(stages.height(), 5);
    let current: Vec<_> = stages
        .rows()
        .skip(1)
        .filter(|r| r[4] == Data::Float(1.))
        .collect();
    assert_eq!(current.len(), 2);
    assert_eq!(current[0][7], Data::Float(1.));
    assert_eq!(current[1][7], Data::Float(2.));
    assert!(current[0].contains(&Data::String("=questions".into())));
    assert!(current[0].contains(&Data::String("-answers".into())));
    assert!(current[0].contains(&Data::String("2026-12-31T15:20".into())));
    assert!(current[0].contains(&Data::String("Practice".into())));
    let statuses = book.worksheet_range("Statuses").unwrap();
    assert!(statuses.rows().any(|r| r
        == [
            Data::String("Reference check".into()),
            Data::String("custom".into())
        ]));
}
#[test]
fn complete_workbook_is_useful_empty_and_refuses_nonrepresentable_text() {
    use calamine::{Reader, Xlsx};
    use std::io::Cursor;
    let source = db();
    let (bytes, counts) = encode(&source, Format::Workbook, Scope::All).unwrap();
    assert_eq!(counts.applications, 0);
    let mut sheet = Xlsx::new(Cursor::new(bytes)).unwrap();
    assert_eq!(sheet.sheet_names().len(), 9);
    assert_eq!(sheet.worksheet_range("Stages").unwrap().height(), 1);
    source
        .execute(
            "INSERT INTO applications(company,position,notes) VALUES('Example','Lead',?)",
            ["😀".repeat(16384)],
        )
        .unwrap();
    assert_eq!(
        encode(&source, Format::Workbook, Scope::All).err(),
        Some("cell")
    );
    assert!(encode(&source, Format::Json, Scope::All).is_ok());
}
/// Run explicitly from an already-built test binary to inspect ZIP/XML independently.
#[test]
#[ignore = "optional synthetic workbook artifacts in ignored target directory"]
fn write_synthetic_exchange_fixtures() {
    let source = complete_fixture();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/transfer-qa");
    fs::create_dir_all(&dir).unwrap();
    for (name, fmt) in [
        ("complete.xlsx", Format::Workbook),
        ("complete.json", Format::Json),
    ] {
        let (bytes, _) = encode(&source, fmt, Scope::All).unwrap();
        save_file(&dir.join(name), fmt, &bytes).unwrap();
    }
}
