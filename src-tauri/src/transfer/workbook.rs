//! Human-readable, export-only workbook. JSON remains the lossless restore format.
use super::{
    archive::{Archive, Scalar, Table},
    sheets::check_workbook_size,
    *,
};
use rust_xlsxwriter::{ExcelDateTime, Format as Style, FormatAlign, Workbook, Worksheet};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
const MAX_EXPANDED: usize = 64 * 1024 * 1024;
const MAX_CELLS: usize = 1_000_000;
const STAGE_FIELDS: &[&str] = &[
    "key",
    "name",
    "state",
    "kind",
    "scheduled",
    "minutes",
    "participants",
    "questions",
    "answers",
    "feedback",
    "feedback_at",
    "interview_rating",
    "rating",
    "preparation",
    "notes",
    "result",
    "reason",
    "recommendations",
];

#[derive(Clone, Copy)]
enum Cell<'a> {
    Text(&'a str),
    Int(i64),
    Utc(i64),
    Empty,
}
impl<'a> From<&'a Scalar> for Cell<'a> {
    fn from(s: &'a Scalar) -> Self {
        match s {
            Scalar::Text(t) => Self::Text(t),
            Scalar::Int(n) => Self::Int(*n),
            Scalar::Null => Self::Empty,
        }
    }
}
impl<'a> TryFrom<&'a Value> for Cell<'a> {
    type Error = &'static str;
    fn try_from(v: &'a Value) -> R<Self> {
        match v {
            Value::String(s) => Ok(Self::Text(s)),
            Value::Number(n) => n.as_i64().map(Self::Int).ok_or(INVALID),
            Value::Null => Ok(Self::Empty),
            _ => Err(INVALID),
        }
    }
}
impl Cell<'_> {
    fn int(self) -> R<i64> {
        match self {
            Self::Int(n) => Ok(n),
            _ => Err(INVALID),
        }
    }
}
#[derive(Default)]
struct Budget {
    rows: usize,
    cells: usize,
    bytes: usize,
}
impl Budget {
    fn consume(&mut self, cells: &[Cell]) -> R<()> {
        self.rows += 1;
        self.cells += cells.len();
        for c in cells {
            self.bytes += match c {
                Cell::Text(t) => t.len(),
                Cell::Empty => 0,
                _ => 24,
            }
        }
        if self.rows > RECORDS || self.cells > MAX_CELLS || self.bytes > BYTES {
            return Err(LIMIT);
        }
        Ok(())
    }
}
struct Tab<'a> {
    sheet: &'a mut Worksheet,
    budget: &'a mut Budget,
    row: u32,
    cols: u16,
    wrap: Style,
    utc: Style,
}
impl<'a> Tab<'a> {
    fn new(
        book: &'a mut Workbook,
        budget: &'a mut Budget,
        name: &str,
        headers: &[&str],
        pinned: u16,
    ) -> R<Self> {
        let sheet = book.add_worksheet();
        sheet.set_name(name).map_err(|_| IO)?;
        sheet.set_tab_color("#527CA7");
        let style = Style::new()
            .set_background_color("#274D76")
            .set_font_color("#FFFFFF")
            .set_bold()
            .set_align(FormatAlign::VerticalCenter);
        sheet.set_row_height(0, 24).map_err(|_| IO)?;
        let cols = headers.len().try_into().map_err(|_| LIMIT)?;
        for (idx, head) in headers.iter().enumerate() {
            let col = u16::try_from(idx).map_err(|_| LIMIT)?;
            let width = match *head {
                "company" | "position" | "stage_name" | "title" | "name" => 30.,
                "notes" | "description" | "questions" | "answers" | "feedback" | "conditions"
                | "responsibilities" | "prospects" | "recommendations" | "recruiter"
                | "details" | "reason" => 48.,
                "value" => 100.,
                "item" => 26.,
                "created_at_utc" | "scheduled" | "due" | "feedback_at" => 23.,
                _ => 18.,
            };
            sheet
                .write_string_with_format(0, col, *head, &style)
                .map_err(|_| IO)?;
            sheet.set_column_width(col, width).map_err(|_| IO)?;
        }
        sheet
            .set_freeze_panes(1, pinned.min(cols))
            .map_err(|_| IO)?;
        Ok(Self {
            sheet,
            budget,
            row: 1,
            cols,
            wrap: Style::new().set_text_wrap().set_align(FormatAlign::Top),
            utc: Style::new().set_num_format("yyyy-mm-dd hh:mm:ss"),
        })
    }
    fn row(&mut self, cells: &[Cell]) -> R<()> {
        if cells.len() != usize::from(self.cols) {
            return Err(INVALID);
        }
        self.budget.consume(cells)?;
        for (i, c) in cells.iter().enumerate() {
            let col = i as u16;
            match c {
                Cell::Empty => {}
                Cell::Text(t) => {
                    if t.encode_utf16().count() > 32767 {
                        return Err("cell");
                    }
                    if t.contains('\0') {
                        return Err(INVALID);
                    }
                    if !t.is_empty() {
                        self.sheet
                            .write_string_with_format(self.row, col, *t, &self.wrap)
                            .map_err(|_| LIMIT)?;
                    }
                }
                Cell::Int(n) => {
                    if n.unsigned_abs() <= 999_999_999_999_999 {
                        self.sheet
                            .write_number(self.row, col, *n as f64)
                            .map_err(|_| LIMIT)?;
                    } else {
                        self.sheet
                            .write_string(self.row, col, n.to_string())
                            .map_err(|_| LIMIT)?;
                    }
                }
                Cell::Utc(n) => {
                    if let Ok(date) = ExcelDateTime::from_timestamp(*n) {
                        self.sheet
                            .write_datetime_with_format(self.row, col, date, &self.utc)
                            .map_err(|_| LIMIT)?;
                    }
                }
            }
        }
        let longest = cells
            .iter()
            .filter_map(|c| match c {
                Cell::Text(t) => Some(t.chars().count().max(t.lines().count() * 40)),
                _ => None,
            })
            .max()
            .unwrap_or(0);
        if longest > 100 {
            self.sheet
                .set_row_height(
                    self.row,
                    (15.0 * (longest as f64 / 48.0).ceil()).clamp(30.0, 105.0),
                )
                .map_err(|_| IO)?;
        }
        self.row += 1;
        Ok(())
    }
    fn finish(self) -> R<()> {
        self.sheet
            .autofilter(0, 0, self.row - 1, self.cols - 1)
            .map_err(|_| IO)?;
        Ok(())
    }
}
fn table<'a>(archive: &'a Archive, name: &str) -> R<&'a Table> {
    archive.tables.get(name).ok_or("version")
}
struct Row<'a> {
    table: &'a Table,
    cells: &'a [Scalar],
}
impl<'a> Row<'a> {
    fn get(&self, name: &str) -> R<Cell<'a>> {
        let c = self
            .table
            .columns
            .iter()
            .position(|h| h == name)
            .ok_or("version")?;
        self.cells.get(c).map(Cell::from).ok_or(INVALID)
    }
    fn text(&self, k: &str) -> R<&'a str> {
        match self.get(k)? {
            Cell::Text(t) => Ok(t),
            _ => Err(INVALID),
        }
    }
    fn int(&self, k: &str) -> R<i64> {
        self.get(k)?.int()
    }
}
fn rows(t: &Table) -> impl Iterator<Item = Row<'_>> {
    t.rows.iter().map(|cells| Row { table: t, cells })
}
type Labels<'a> = HashMap<i64, (&'a str, &'a str)>;
fn labels<'a>(apps: &'a Table) -> R<Labels<'a>> {
    let mut labels = HashMap::new();
    for row in rows(apps) {
        labels.insert(
            row.int("id")?,
            (row.text("company")?, row.text("position")?),
        );
    }
    Ok(labels)
}
fn related<'a>(labels: &Labels<'a>, id: Cell) -> R<(Cell<'a>, Cell<'a>)> {
    match id {
        Cell::Int(n) => {
            let (c, p) = labels.get(&n).ok_or(INVALID)?;
            Ok((Cell::Text(c), Cell::Text(p)))
        }
        Cell::Empty => Ok((Cell::Empty, Cell::Empty)),
        _ => Err(INVALID),
    }
}
// The version ID is stable across full JSON restores. Repeat the profile ID and both
// human labels beside it, so filtering the Applications sheet never needs a lookup formula.
type ResumeMap<'a> = HashMap<i64, (i64, &'a str, &'a str)>;
enum Links<'a> {
    None,
    Apps(&'a Labels<'a>),
    Resumes(&'a ResumeMap<'a>),
}
fn resume_map(archive: &Archive) -> R<ResumeMap<'_>> {
    let mut profiles = HashMap::new();
    for row in rows(table(archive, "resume_profiles")?) {
        profiles.insert(row.int("id")?, row.text("name")?);
    }
    let mut versions = HashMap::new();
    for row in rows(table(archive, "resume_versions")?) {
        let pid = row.int("profile_id")?;
        versions.insert(
            row.int("id")?,
            (pid, *profiles.get(&pid).ok_or(INVALID)?, row.text("label")?),
        );
    }
    Ok(versions)
}
// Keep every column in a source table. The preferred list controls the order only;
// new columns aren't silently lost. Relationship labels and UTC dates are additive.
fn raw_tab(
    book: &mut Workbook,
    budget: &mut Budget,
    table: &Table,
    name: &str,
    preferred: &[&str],
    links: Links,
) -> R<()> {
    let mut keys: Vec<&str> = preferred.to_vec();
    if keys.iter().any(|k| !table.columns.iter().any(|c| c == k)) {
        return Err("version");
    }
    for c in &table.columns {
        if !keys.contains(&c.as_str()) {
            keys.push(c)
        }
    }
    let mut headers = vec![];
    for k in &keys {
        headers.push(*k);
        if *k == "resume_version_id" && matches!(links, Links::Resumes(_)) {
            headers.extend(["resume_profile_id", "resume_profile", "resume_version"])
        }
        if *k == "application_id" && matches!(links, Links::Apps(_)) {
            headers.extend(["company", "position"])
        }
        if *k == "created_at" {
            headers.push("created_at_utc")
        }
    }
    let mut tab = Tab::new(
        book,
        budget,
        name,
        &headers,
        if matches!(links, Links::Apps(_)) {
            3
        } else {
            1
        },
    )?;
    for row in rows(table) {
        let mut values = Vec::with_capacity(headers.len());
        for k in &keys {
            let value = row.get(k)?;
            values.push(value);
            if *k == "application_id" {
                if let Links::Apps(l) = links {
                    let (c, p) = related(l, value)?;
                    values.extend([c, p]);
                }
            }
            if *k == "resume_version_id" {
                if let Links::Resumes(l) = links {
                    values.extend(match value {
                        Cell::Empty => [Cell::Empty; 3],
                        Cell::Int(id) => {
                            let (pid, p, v) = l.get(&id).ok_or(INVALID)?;
                            [Cell::Int(*pid), Cell::Text(p), Cell::Text(v)]
                        }
                        _ => return Err(INVALID),
                    });
                }
            }
            if *k == "created_at" {
                values.push(Cell::Utc(value.int()?));
            }
        }
        tab.row(&values)?;
    }
    tab.finish()
}
#[derive(Default)]
struct Company<'a> {
    profile: Option<(Cell<'a>, Cell<'a>)>,
    total: i64,
    archived: i64,
}
fn company_tab(book: &mut Workbook, budget: &mut Budget, archive: &Archive) -> R<()> {
    let profiles = table(archive, "company_profiles")?;
    let apps = table(archive, "applications")?;
    let mut companies: BTreeMap<&str, Company> = BTreeMap::new();
    for r in rows(apps) {
        let c = companies.entry(r.text("company")?).or_default();
        c.total += 1;
        c.archived += r.int("archived")?;
    }
    for r in rows(profiles) {
        companies.entry(r.text("company")?).or_default().profile =
            Some((r.get("rating")?, r.get("notes")?));
    }
    let mut tab = Tab::new(
        book,
        budget,
        "Companies",
        &[
            "company",
            "profile_saved",
            "applications",
            "active",
            "archived",
            "rating",
            "notes",
        ],
        1,
    )?;
    for (name, c) in companies {
        let (rating, notes) = c.profile.unwrap_or((Cell::Empty, Cell::Empty));
        tab.row(&[
            Cell::Text(name),
            Cell::Int(i64::from(c.profile.is_some())),
            Cell::Int(c.total),
            Cell::Int(c.total - c.archived),
            Cell::Int(c.archived),
            rating,
            notes,
        ])?;
    }
    tab.finish()
}
fn stage_rows(row: &Row) -> R<Vec<Value>> {
    serde_json::from_str(row.text("snapshot")?).map_err(|_| INVALID)
}
fn stage_tabs(
    book: &mut Workbook,
    budget: &mut Budget,
    archive: &Archive,
    labels: &Labels,
) -> R<()> {
    let versions = table(archive, "stage_versions")?;
    let mut latest: HashMap<i64, i64> = HashMap::new();
    for r in rows(versions) {
        let v = r.int("id")?;
        let a = r.int("application_id")?;
        latest
            .entry(a)
            .and_modify(|old| *old = (*old).max(v))
            .or_insert(v);
    }
    let common = [
        "revision_id",
        "application_id",
        "company",
        "position",
        "latest",
        "created_at",
        "created_at_utc",
    ];
    let prefix = |r: &Row| -> R<Vec<Cell>> {
        let revision = r.int("id")?;
        let app = r.int("application_id")?;
        let (c, p) = related(labels, Cell::Int(app))?;
        let time = r.int("created_at")?;
        Ok(vec![
            Cell::Int(revision),
            Cell::Int(app),
            c,
            p,
            Cell::Int(i64::from(latest.get(&app) == Some(&revision))),
            Cell::Int(time),
            Cell::Utc(time),
        ])
    };
    {
        let mut headers = common.to_vec();
        headers.push("stage_count");
        let mut sheet = Tab::new(book, budget, "Stage revisions", &headers, 4)?;
        for r in rows(versions) {
            let mut cells = prefix(&r)?;
            cells.push(Cell::Int(stage_rows(&r)?.len() as i64));
            sheet.row(&cells)?;
        }
        sheet.finish()?;
    }
    {
        let mut headers = common.to_vec();
        headers.push("stage_order");
        headers.extend_from_slice(STAGE_FIELDS);
        let mut sheet = Tab::new(book, budget, "Stages", &headers, 4)?;
        for r in rows(versions) {
            let base = prefix(&r)?;
            for (i, stage) in stage_rows(&r)?.iter().enumerate() {
                let obj = stage.as_object().ok_or(INVALID)?;
                if obj.keys().any(|k| !STAGE_FIELDS.contains(&k.as_str())) {
                    return Err("version");
                }
                let mut cells = base.clone();
                cells.push(Cell::Int((i + 1) as i64));
                for field in STAGE_FIELDS {
                    cells.push(Cell::try_from(obj.get(*field).unwrap_or(&Value::Null))?);
                }
                sheet.row(&cells)?;
            }
        }
        sheet.finish()?;
    }
    Ok(())
}
fn statuses(book: &mut Workbook, budget: &mut Budget, archive: &Archive) -> R<()> {
    let mut tab = Tab::new(book, budget, "Statuses", &["status", "kind"], 1)?;
    for status in crate::statuses::BUILTIN {
        tab.row(&[Cell::Text(status), Cell::Text("built-in")])?;
    }
    for r in rows(table(archive, "custom_statuses")?) {
        tab.row(&[Cell::Text(r.text("name")?), Cell::Text("custom")])?;
    }
    tab.finish()
}

pub(super) fn export(archive: &Archive, counts: &Counts) -> R<Vec<u8>> {
    // Explicit projections must refuse unknown future fields rather than omit them.
    for (name, expected) in [
        ("company_profiles", &["company", "notes", "rating"][..]),
        (
            "stage_versions",
            &["id", "application_id", "snapshot", "created_at"][..],
        ),
        ("custom_statuses", &["name"][..]),
    ] {
        let columns = &table(archive, name)?.columns;
        if columns.len() != expected.len()
            || columns.iter().any(|c| !expected.contains(&c.as_str()))
        {
            return Err("version");
        }
    }
    let mut book = Workbook::new();
    let mut budget = Budget::default();
    let apps = table(archive, "applications")?;
    let labels = labels(apps)?;
    let resumes = resume_map(archive)?;
    {
        let mut guide = Tab::new(&mut book, &mut budget, "Read me", &["item", "value"], 1)?;
        for (item,value) in [
 ("OfferSteps","Complete business-data workbook (export only)"),("Scope","All applications, including archived; includes related entities and history. Not a filtered analytics report."),("Restore","Use the complete JSON export or a SQLite backup instead. This workbook is not an import file."),("Privacy","Sensitive, unencrypted data. Keep this file private."),("Applications","One row per card. Other sheets reference Applications.id with application_id."),("Resume profiles","One row per role, including archived and unused roles."),("Resume versions","One row per version with its role ID, archived flag and local attachment size in bytes at export time. No PDF contents, names or paths are included."),("Companies","All known company names, profile details when saved; profile_saved distinguishes stored profiles; counts are derived."),("Status history","All stored status and archive/restore events with original event IDs."),("Stage revisions","One row per saved stage snapshot, including empty snapshots; latest=1 marks the current revision."),("Stages","One row per stage per revision. Filter latest=1 for current stages; stage_order starts at 1."),("Offers","All saved offer terms; salary is monthly, currency and gross/net are separate."),("Reminders","All stored reminders, including completed/hidden; due uses local wall-clock time."),("Statuses","Built-in and custom status names. archived/restored are history event types."),("Times","created_at = Unix seconds; created_at_utc is an Excel date/time in UTC. Interview and reminder times use local wall-clock time."),("Values","Amounts are integers in their saved currency; ratings use a 1–5 scale; 1/0 flags mean yes/no. Blank cells mean no saved value. Large integers are written as exact text."),("Formulas","User text is saved as literal cells, never evaluated as a formula.")]{guide.row(&[Cell::Text(item),Cell::Text(value)])?;}
        guide.row(&[
            Cell::Text("Applications exported"),
            Cell::Int(counts.applications as i64),
        ])?;
        guide.row(&[
            Cell::Text("Related stored records"),
            Cell::Int(counts.related as i64),
        ])?;
        guide.finish()?;
    }
    raw_tab(
        &mut book,
        &mut budget,
        apps,
        "Applications",
        &[
            "id",
            "company",
            "position",
            "status",
            "archived",
            "applied_on",
            "submitted_on",
            "source",
            "grade",
            "location",
            "work_mode",
            "url",
            "tags",
            "rating",
            "company_rating",
            "resume",
            "resume_version_id",
            "currency",
            "salary_min",
            "salary_max",
            "expected",
            "last_contact",
            "recruiter",
            "notes",
            "description",
            "outcome",
            "reason",
            "created_at",
        ],
        Links::Resumes(&resumes),
    )?;
    company_tab(&mut book, &mut budget, archive)?;
    raw_tab(
        &mut book,
        &mut budget,
        table(archive, "events")?,
        "Status history",
        &["id", "application_id", "status", "created_at"],
        Links::Apps(&labels),
    )?;
    stage_tabs(&mut book, &mut budget, archive, &labels)?;
    raw_tab(
        &mut book,
        &mut budget,
        table(archive, "offers")?,
        "Offers",
        &[
            "application_id",
            "salary",
            "currency",
            "basis",
            "deadline",
            "rating",
            "conditions",
            "responsibilities",
            "prospects",
        ],
        Links::Apps(&labels),
    )?;
    raw_tab(
        &mut book,
        &mut budget,
        table(archive, "reminders")?,
        "Reminders",
        &[
            "id",
            "application_id",
            "title",
            "due",
            "repeat_days",
            "done",
            "notified",
            "origin",
        ],
        Links::Apps(&labels),
    )?;
    statuses(&mut book, &mut budget, archive)?;
    raw_tab(
        &mut book,
        &mut budget,
        table(archive, "resume_profiles")?,
        "Resume profiles",
        &["id", "name", "archived"],
        Links::None,
    )?;
    raw_tab(
        &mut book,
        &mut budget,
        table(archive, "resume_versions")?,
        "Resume versions",
        &["id", "profile_id", "label", "archived", "pdf_bytes"],
        Links::None,
    )?;
    let data = book.save_to_buffer().map_err(|_| IO)?;
    if data.len() > BYTES {
        return Err(LIMIT);
    }
    check_workbook_size(&data, MAX_EXPANDED)?;
    Ok(data)
}
