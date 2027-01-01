use super::*;
use calamine::{DataRef, Reader, Xlsx};
use rusqlite::{params, types::ValueRef, OptionalExtension, Transaction};
use rust_xlsxwriter::{Format as CellFormat, Workbook};
use serde_json::{Map, Value};
use std::{collections::HashSet, io::Cursor};
const HEAD: &[&str] = &[
    "company",
    "position",
    "status",
    "archived",
    "grade",
    "url",
    "description",
    "source",
    "applied_on",
    "resume",
    "salary_min",
    "salary_max",
    "expected",
    "currency",
    "work_mode",
    "location",
    "recruiter",
    "last_contact",
    "rating",
    "company_rating",
    "notes",
    "outcome",
    "reason",
    "tags",
    "resume_profile",
    "resume_version",
];
fn numeric(k: &str) -> bool {
    matches!(
        k,
        "salary_min" | "salary_max" | "expected" | "rating" | "company_rating"
    )
}
fn unsafe_start(s: &str) -> bool {
    s.starts_with(['\t', '\r', '\n'])
        || s.trim_start()
            .starts_with(['=', '+', '-', '@', '＝', '＋', '－', '＠'])
}
fn csv_escape(s: &str) -> String {
    if s.starts_with('\'') || unsafe_start(s) {
        format!("'{s}")
    } else {
        s.to_owned()
    }
}
fn csv_unescape(s: &str) -> &str {
    s.strip_prefix('\'')
        .filter(|v| v.starts_with('\'') || unsafe_start(v))
        .unwrap_or(s)
}

pub(super) struct Card {
    app: Value,
    link: Option<(String, String)>,
}
fn card(headers: &[String], cells: &[String]) -> R<Card> {
    let (mut profile, mut version) = (String::new(), String::new());
    let mut main = Map::new();
    let mut details = Map::new();
    main.insert("notes".into(), Value::from(""));
    main.insert("status".into(), Value::from("saved"));
    for (k, s) in headers.iter().zip(cells) {
        if s.len() > TEXT {
            return Err(LIMIT);
        }
        if s.contains('\0') {
            return Err(INVALID);
        }
        let key = k.as_str();
        match key {
            "company" | "position" => {
                let label = s.trim();
                if label.is_empty() {
                    return Err(INVALID);
                }
                main.insert(k.clone(), Value::from(label));
            }
            "resume_profile" => profile = s.trim().into(),
            "resume_version" => version = s.trim().into(),
            "notes" => {
                main.insert(k.clone(), Value::from(s.as_str()));
            }
            "status" => {
                if !s.trim().is_empty() {
                    main.insert(k.clone(), Value::from(s.trim()));
                }
            }
            "archived" => {
                let b = match s.trim().to_ascii_lowercase().as_str() {
                    "" | "0" | "false" => false,
                    "1" | "true" => true,
                    _ => return Err(INVALID),
                };
                main.insert(k.clone(), Value::from(b));
            }
            k if numeric(k) => {
                if !s.trim().is_empty() {
                    details.insert(
                        k.into(),
                        Value::from(s.trim().parse::<i64>().map_err(|_| INVALID)?),
                    );
                }
            }
            _ => {
                details.insert(k.clone(), Value::from(s.as_str()));
            }
        }
    }
    main.insert("details".into(), Value::Object(details));
    if profile.is_empty() != version.is_empty() {
        return Err("resume_link");
    }
    let link = (!profile.is_empty()).then_some((profile, version));
    Ok(Card {
        link,
        app: Value::Object(main),
    })
}
fn check_header(h: &[String]) -> R<()> {
    if h.len() > HEAD.len()
        || !h.iter().any(|k| k == "company")
        || !h.iter().any(|k| k == "position")
    {
        return Err("headers");
    }
    let mut seen = HashSet::new();
    if h.iter()
        .any(|s| !HEAD.contains(&s.as_str()) || !seen.insert(s))
    {
        return Err("headers");
    }
    Ok(())
}
pub(super) fn insert(tx: &Transaction, cards: &[Card]) -> R<Counts> {
    let mut result = Counts::default();
    let mut exists=tx.prepare("SELECT 1 FROM applications WHERE company=? AND position=? AND url=? AND applied_on=? LIMIT 1").map_err(|_|DB)?;
    for card in cards {
        let a = &card.app;
        let d = &a["details"];
        if exists
            .exists(params![
                a["company"].as_str(),
                a["position"].as_str(),
                d["url"].as_str().unwrap_or(""),
                d["applied_on"].as_str().unwrap_or("")
            ])
            .map_err(|_| DB)?
        {
            result.skipped += 1;
            continue;
        }
        let mut app = a.clone();
        if let Some((profile, version)) = &card.link {
            let id: Option<i64> = tx
                .query_row(
                    "SELECT v.id FROM resume_versions v JOIN resume_profiles p ON p.id=v.profile_id
             WHERE p.name=?1 AND v.label=?2 AND p.archived=0 AND v.archived=0",
                    params![profile, version],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|_| DB)?;
            app["details"]["resume_version_id"] = Value::from(id.ok_or("resume_link")?);
        }
        let application = serde_json::from_value(app).map_err(|_| INVALID)?;
        crate::applications::write_row(tx, application, None).map_err(|_| INVALID)?;
        result.applications += 1
    }
    Ok(result)
}
pub(super) fn read(buf: &[u8], format: Format) -> R<Vec<Card>> {
    if buf.len() > BYTES {
        return Err(LIMIT);
    }
    if format == Format::Xlsx {
        return xlsx(buf);
    }
    let mut csv =
        csv::ReaderBuilder::new().from_reader(buf.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(buf));
    let headers: Vec<_> = csv
        .headers()
        .map_err(|_| "headers")?
        .iter()
        .map(|s| s.trim().into())
        .collect();
    check_header(&headers)?;
    let mut cards = Vec::new();
    for rec in csv.records() {
        let rec = rec.map_err(|_| INVALID)?;
        if cards.len() >= ROWS {
            return Err(LIMIT);
        }
        cards.push(card(
            &headers,
            &rec.iter()
                .map(|s| csv_unescape(s).into())
                .collect::<Vec<_>>(),
        )?)
    }
    Ok(cards)
}
pub(super) fn check_workbook_size(buf: &[u8], expanded_limit: usize) -> R<()> {
    // Check each member's actual size before handing the workbook to its parser. No entries are extracted.
    {
        let mut zip = zip::ZipArchive::new(Cursor::new(buf)).map_err(|_| INVALID)?;
        if zip.len() > 256 {
            return Err(LIMIT);
        }
        let mut left = expanded_limit as u64;
        for i in 0..zip.len() {
            let file = zip.by_index(i).map_err(|_| INVALID)?;
            let size = file.size();
            if size > left {
                return Err(LIMIT);
            }
            if file
                .name()
                .map_err(|_| INVALID)?
                .to_ascii_lowercase()
                .ends_with("vbaproject.bin")
            {
                return Err(INVALID);
            }
            let n = std::io::copy(&mut file.take(size + 1), &mut std::io::sink())
                .map_err(|_| INVALID)?;
            if n != size {
                return Err(INVALID);
            }
            left -= n;
        }
    }
    Ok(())
}
fn xlsx(buf: &[u8]) -> R<Vec<Card>> {
    check_workbook_size(buf, BYTES)?;
    let mut book = Xlsx::new(Cursor::new(buf)).map_err(|_| INVALID)?;
    let names = book.sheet_names();
    if names.len() != 1 {
        return Err("sheets");
    }
    let mut cells = book
        .worksheet_cells_reader(&names[0])
        .map_err(|_| INVALID)?;
    let mut grid: Vec<Vec<String>> = Vec::new();
    let mut bytes = 0;
    let mut previous = None;
    while let Some(cell) = cells
        .next_cell_with_formula_metadata()
        .map_err(|_| INVALID)?
    {
        if cell.formula.is_some() {
            return Err("formula");
        }
        if cell.value == DataRef::Empty {
            continue;
        }
        let (r, c) = cell.pos;
        if r > ROWS as u32 || c >= HEAD.len() as u32 {
            return Err(LIMIT);
        }
        if previous.is_some_and(|p| p >= cell.pos) {
            return Err(INVALID);
        }
        previous = Some(cell.pos);
        let value = match cell.value {
            DataRef::SharedString(s) => s.to_owned(),
            DataRef::String(s) | DataRef::DateTimeIso(s) => s,
            DataRef::Int(n) => n.to_string(),
            DataRef::Float(n) if n.is_finite() => n.to_string(),
            DataRef::Bool(b) => b.to_string(),
            DataRef::DateTime(dt) => {
                let (y, m, d, h, min, s, ms) = dt.to_ymd_hms_milli();
                if (h, min, s, ms) != (0, 0, 0, 0) {
                    return Err(INVALID);
                }
                format!("{y:04}-{m:02}-{d:02}")
            }
            _ => return Err(INVALID),
        };
        bytes += value.len();
        if bytes > BYTES || value.len() > TEXT {
            return Err(LIMIT);
        }
        let r = r as usize;
        let c = c as usize;
        grid.resize_with(r + 1, Vec::new);
        grid[r].resize(c + 1, String::new());
        grid[r][c] = value;
    }
    let mut rows = grid.into_iter();
    let headers = rows.next().ok_or("headers")?;
    check_header(&headers)?;
    let mut out = Vec::new();
    for mut row in rows {
        if row.iter().all(String::is_empty) {
            continue;
        }
        if row.len() > headers.len() {
            return Err("headers");
        }
        row.resize(headers.len(), String::new());
        out.push(card(&headers, &row)?)
    }
    Ok(out)
}
pub(super) fn export(db: &Connection, format: Format, scope: Scope) -> R<(Vec<u8>, Counts)> {
    let scope = match scope {
        Scope::All => "1",
        Scope::Active => "a.archived=0",
        Scope::Archived => "a.archived=1",
    };
    let projection = HEAD
        .iter()
        .map(|&h| match h {
            "resume_profile" => "p.name".into(),
            "resume_version" => "v.label".into(),
            _ => format!("a.{h}"),
        })
        .collect::<Vec<_>>()
        .join(",");
    let mut st = db
        .prepare(&format!(
            "SELECT {projection} FROM applications a LEFT JOIN resume_versions v ON v.id=a.resume_version_id
                LEFT JOIN resume_profiles p ON p.id=v.profile_id WHERE {scope} ORDER BY a.id"
        ))
        .map_err(|_| DB)?;
    let mut records = st.query([]).map_err(|_| DB)?;
    let mut csvbuf = vec![0xEF, 0xBB, 0xBF];
    let mut csv = csv::Writer::from_writer(Bounded(&mut csvbuf));
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    sheet.set_name("Applications").map_err(|_| IO)?;
    if format == Format::Csv {
        csv.write_record(HEAD.iter()).map_err(|_| LIMIT)?
    } else {
        let header = CellFormat::new().set_bold().set_font_color("#1F4773");
        for (c, name) in HEAD.iter().enumerate() {
            sheet
                .write_string_with_format(0, c as u16, *name, &header)
                .map_err(|_| IO)?;
            sheet
                .set_column_width(c as u16, if c < 2 { 26.0 } else { 17.0 })
                .map_err(|_| IO)?;
        }
        sheet.set_freeze_panes(1, 2).map_err(|_| IO)?;
    }
    let mut total = 0;
    let mut size = 0;
    while let Some(row) = records.next().map_err(|_| DB)? {
        total += 1;
        if total > ROWS {
            return Err(LIMIT);
        }
        let mut record = Vec::new();
        for (i, k) in HEAD.iter().enumerate() {
            let value = match row.get_ref(i).map_err(|_| DB)? {
                ValueRef::Text(s) => std::str::from_utf8(s).map_err(|_| INVALID)?.to_owned(),
                ValueRef::Integer(n) => n.to_string(),
                ValueRef::Null => String::new(),
                _ => return Err(INVALID),
            };
            size += value.len() + 1;
            if size > BYTES || value.len() > TEXT {
                return Err(LIMIT);
            }
            if format == Format::Csv {
                record.push(csv_escape(&value));
            } else if !value.is_empty() {
                if numeric(k) || *k == "archived" {
                    let n = value.parse::<i64>().map_err(|_| INVALID)?;
                    if n.unsigned_abs() > 9_999_999_999_999 {
                        return Err(LIMIT);
                    }
                    sheet
                        .write_number(total as u32, i as u16, n as f64)
                        .map_err(|_| LIMIT)?;
                } else {
                    if value.encode_utf16().count() > 32767 {
                        return Err("cell");
                    }
                    sheet
                        .write_string(total as u32, i as u16, &value)
                        .map_err(|_| LIMIT)?;
                }
            }
        }
        if format == Format::Csv {
            csv.write_record(&record).map_err(|_| LIMIT)?;
        }
    }
    csv.flush().map_err(|_| LIMIT)?;
    drop(csv);
    let bytes = if format == Format::Csv {
        csvbuf
    } else {
        sheet
            .autofilter(0, 0, total as u32, HEAD.len() as u16 - 1)
            .map_err(|_| IO)?;
        let bytes = book.save_to_buffer().map_err(|_| IO)?;
        check_workbook_size(&bytes, BYTES)?;
        bytes
    };
    if bytes.len() > BYTES {
        return Err(LIMIT);
    }
    Ok((
        bytes,
        Counts {
            applications: total,
            ..Counts::default()
        },
    ))
}
