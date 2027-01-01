use super::*;
use crate::resumes::{validate_pdf, MAX_PDF};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use rusqlite::{
    config::DbConfig,
    params_from_iter,
    types::{Value, ValueRef},
    Transaction,
};
use std::collections::BTreeMap;

// Closed identifiers: input never supplies SQL identifiers, SQL text, triggers or file paths.
const TABLES: &[&str] = &[
    "resume_profiles",
    "resume_versions",
    "applications",
    "events",
    "stage_versions",
    "company_profiles",
    "offers",
    "reminders",
    "custom_statuses",
];
#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub(super) struct Archive {
    format: String,
    version: u32,
    schema: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pdfs: Option<Pdfs>,
    #[serde(deserialize_with = "read_tables")]
    pub(super) tables: BTreeMap<String, Table>,
}
// Attachment values are confined to this section; ordinary text cells retain their 1 MiB limit.
#[derive(Serialize, Deserialize, Debug)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
enum Pdfs {
    Omitted {},
    Included {
        #[serde(deserialize_with = "read_attachments")]
        attachments: Vec<Attachment>,
    },
}
#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Attachment {
    version_id: i64,
    base64: String,
}
fn read_attachments<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Attachment>, D::Error> {
    Ok(Limited::<Attachment, RECORDS>::deserialize(d)?.0)
}
fn encoded_size(n: usize) -> usize {
    n.div_ceil(3) * 4
}
fn collect_pdfs(db: &Connection, mut size: usize) -> R<Pdfs> {
    let mut stmt = db
        .prepare("SELECT id,pdf FROM resume_versions WHERE pdf IS NOT NULL ORDER BY id")
        .map_err(|_| DB)?;
    let mut query = stmt.query([]).map_err(|_| DB)?;
    let mut attachments = Vec::new();
    while let Some(r) = query.next().map_err(|_| DB)? {
        let ValueRef::Blob(bytes) = r.get_ref(1).map_err(|_| DB)? else {
            return Err(INVALID);
        };
        if bytes.len() > MAX_PDF {
            return Err(LIMIT);
        }
        size += encoded_size(bytes.len());
        if size > BYTES {
            return Err(LIMIT);
        }
        validate_pdf(bytes).map_err(|_| INVALID)?;
        attachments.push(Attachment {
            version_id: r.get(0).map_err(|_| DB)?,
            base64: STANDARD.encode(bytes),
        });
    }
    Ok(Pdfs::Included { attachments })
}
#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub(super) struct Table {
    #[serde(deserialize_with = "read_columns")]
    pub(super) columns: Vec<String>,
    #[serde(deserialize_with = "read_rows")]
    pub(super) rows: Vec<Vec<Scalar>>,
}
#[derive(Serialize, Debug)]
#[serde(untagged)]
pub(super) enum Scalar {
    Int(i64),
    Text(String),
    Null,
}
// Enforce cardinality while decoding, not after allocating a rectangle supplied by a file.
struct Limited<T, const N: usize>(Vec<T>);
impl<'de, T: Deserialize<'de>, const N: usize> Deserialize<'de> for Limited<T, N> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Seq<T, const N: usize>(std::marker::PhantomData<T>);
        impl<'de, T: Deserialize<'de>, const N: usize> serde::de::Visitor<'de> for Seq<T, N> {
            type Value = Limited<T, N>;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                write!(f, "up to {N} elements")
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Self::Value, A::Error> {
                let mut out = Vec::new();
                while let Some(v) = seq.next_element()? {
                    if out.len() >= N {
                        return Err(serde::de::Error::custom("transfer limit"));
                    }
                    out.push(v)
                }
                Ok(Limited(out))
            }
        }
        d.deserialize_seq(Seq::<T, N>(std::marker::PhantomData))
    }
}
fn read_columns<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    Ok(Limited::<String, 64>::deserialize(d)?.0)
}
fn read_rows<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Vec<Scalar>>, D::Error> {
    Ok(Limited::<Limited<Scalar, 64>, RECORDS>::deserialize(d)?
        .0
        .into_iter()
        .map(|v| v.0)
        .collect())
}
fn read_tables<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<BTreeMap<String, Table>, D::Error> {
    struct Tables;
    impl<'de> serde::de::Visitor<'de> for Tables {
        type Value = BTreeMap<String, Table>;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("unique OfferSteps tables")
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(
            self,
            mut map: A,
        ) -> Result<Self::Value, A::Error> {
            let mut result = BTreeMap::new();
            let mut total = 0;
            while let Some(k) = map.next_key::<String>()? {
                if !TABLES.contains(&k.as_str()) || result.contains_key(&k) {
                    return Err(serde::de::Error::custom("unknown or repeated table"));
                }
                let v: Table = map.next_value()?;
                total += v.rows.len();
                if total > RECORDS || (k == "applications" && v.rows.len() > ROWS) {
                    return Err(serde::de::Error::custom("transfer limit"));
                }
                result.insert(k, v);
            }
            Ok(result)
        }
    }
    d.deserialize_map(Tables)
}
impl<'de> Deserialize<'de> for Scalar {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Cell;
        impl serde::de::Visitor<'_> for Cell {
            type Value = Scalar;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("text, integer or null")
            }
            fn visit_i64<E: serde::de::Error>(self, n: i64) -> Result<Scalar, E> {
                Ok(Scalar::Int(n))
            }
            fn visit_u64<E: serde::de::Error>(self, n: u64) -> Result<Scalar, E> {
                Ok(Scalar::Int(n.try_into().map_err(E::custom)?))
            }
            fn visit_str<E: serde::de::Error>(self, s: &str) -> Result<Scalar, E> {
                if s.len() > TEXT {
                    return Err(E::custom("transfer limit"));
                }
                Ok(Scalar::Text(s.into()))
            }
            fn visit_unit<E: serde::de::Error>(self) -> Result<Scalar, E> {
                Ok(Scalar::Null)
            }
        }
        d.deserialize_any(Cell)
    }
}
impl Scalar {
    fn sql(&self) -> Value {
        match self {
            Self::Int(n) => Value::Integer(*n),
            Self::Text(t) => Value::Text(t.clone()),
            Self::Null => Value::Null,
        }
    }
}
struct Column {
    name: String,
    integer: bool,
    required: bool,
}
fn columns(db: &Connection, table: &str) -> R<Vec<Column>> {
    let mut s = db
        .prepare(&format!("PRAGMA table_info({table})"))
        .map_err(|_| DB)?;
    let rows = s
        .query_map([], |r| {
            Ok(Column {
                name: r.get(1)?,
                integer: r.get::<_, String>(2)? == "INTEGER",
                required: r.get::<_, bool>(3)? || r.get::<_, bool>(5)?,
            })
        })
        .map_err(|_| DB)?;
    rows.collect::<rusqlite::Result<_>>().map_err(|_| DB)
}
fn schema(db: &Connection) -> R<u32> {
    let mut tables = db
        .prepare("SELECT name FROM sqlite_schema WHERE type='table' AND name NOT GLOB 'sqlite_*'")
        .map_err(|_| DB)?;
    let mut rows = tables.query([]).map_err(|_| DB)?;
    while let Some(row) = rows.next().map_err(|_| DB)? {
        if !TABLES.contains(&row.get::<_, String>(0).map_err(|_| DB)?.as_str()) {
            return Err("version");
        }
    }
    match db
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .map_err(|_| DB)?
    {
        v @ (11 | 12) => Ok(v),
        _ => Err("version"),
    }
}
impl Archive {
    pub(super) fn from_db(db: &Connection, include_pdfs: bool) -> R<(Self, Counts)> {
        let schema = schema(db)?;
        let mut tables = BTreeMap::new();
        let mut counts = Counts::default();
        let mut size = 0;
        for &name in TABLES {
            let mut cols = columns(db, name)?;
            if cols.is_empty() {
                if schema == 11 && matches!(name, "resume_profiles" | "resume_versions") {
                    continue;
                }
                return Err("version");
            }
            let projection = if name == "resume_versions" {
                metadata_columns(&mut cols)?;
                "id,profile_id,label,archived,COALESCE(length(pdf),0)"
            } else {
                "*"
            };
            let mut s = db
                .prepare(&format!("SELECT {projection} FROM {name} ORDER BY 1"))
                .map_err(|_| DB)?;
            let mut q = s.query([]).map_err(|_| DB)?;
            let mut rows = Vec::new();
            while let Some(r) = q.next().map_err(|_| DB)? {
                if name == "applications" {
                    counts.applications += 1
                } else {
                    counts.related += 1
                }
                if counts.applications > ROWS || counts.applications + counts.related > RECORDS {
                    return Err(LIMIT);
                }
                let mut cells = Vec::with_capacity(cols.len());
                for i in 0..cols.len() {
                    let v = match r.get_ref(i).map_err(|_| DB)? {
                        ValueRef::Integer(n) => Scalar::Int(n),
                        ValueRef::Text(s) => {
                            if s.len() > TEXT {
                                return Err(LIMIT);
                            }
                            size += s.len();
                            Scalar::Text(std::str::from_utf8(s).map_err(|_| INVALID)?.into())
                        }
                        ValueRef::Null => Scalar::Null,
                        _ => return Err(INVALID),
                    };
                    size += 3;
                    if size > BYTES {
                        return Err(LIMIT);
                    }
                    cells.push(v)
                }
                validate_row(name, &cols, &cells)?;
                if name == "resume_versions" && matches!(cells.last(),Some(Scalar::Int(n)) if *n>0)
                {
                    if include_pdfs {
                        counts.pdfs_included += 1;
                    } else {
                        counts.pdfs_omitted += 1;
                    }
                }
                rows.push(cells)
            }
            tables.insert(
                name.into(),
                Table {
                    columns: cols.into_iter().map(|c| c.name).collect(),
                    rows,
                },
            );
        }
        Ok((
            Self {
                format: "OfferSteps".into(),
                version: if schema == 11 { 1 } else { 2 },
                schema,
                pdfs: if schema == 11 {
                    None
                } else if include_pdfs {
                    Some(collect_pdfs(db, size)?)
                } else {
                    Some(Pdfs::Omitted {})
                },
                tables,
            },
            counts,
        ))
    }
    pub(super) fn insert(&self, tx: &Transaction) -> R<Counts> {
        let dest = schema(tx)?;
        let legacy = matches!(
            (self.version, self.schema, dest, &self.pdfs),
            (1, 11, 11 | 12, None)
        );
        if self.format != "OfferSteps"
            || !(legacy
                || matches!(
                    (self.version, self.schema, dest, &self.pdfs),
                    (2, 12, 12, Some(_))
                ))
        {
            return Err("version");
        }
        let mut attachments = BTreeMap::new();
        if let Some(Pdfs::Included {
            attachments: supplied,
        }) = &self.pdfs
        {
            for a in supplied {
                if a.version_id <= 0
                    || attachments
                        .insert(a.version_id, a.base64.as_str())
                        .is_some()
                {
                    return Err(INVALID);
                }
            }
        }
        let mut layout = Vec::new();
        let mut counts = Counts::default();
        for &name in TABLES {
            let mut cols = columns(tx, name)?;
            if cols.is_empty() {
                if dest == 11 && matches!(name, "resume_profiles" | "resume_versions") {
                    continue;
                }
                return Err("version");
            }
            if tx
                .prepare(&format!("SELECT 1 FROM {name} LIMIT 1"))
                .map_err(|_| DB)?
                .exists([])
                .map_err(|_| DB)?
            {
                return Err("occupied");
            }
            if legacy && matches!(name, "resume_versions" | "resume_profiles") {
                continue;
            }
            let append_null = legacy && dest == 12 && name == "applications";
            if append_null && cols.pop().is_none_or(|c| c.name != "resume_version_id") {
                return Err("version");
            }
            if name == "resume_versions" {
                metadata_columns(&mut cols)?;
            }
            let data = self.tables.get(name).ok_or(INVALID)?;
            if data
                .columns
                .iter()
                .map(String::as_str)
                .ne(cols.iter().map(|c| c.name.as_str()))
            {
                return Err(INVALID);
            }
            if name == "applications" {
                counts.applications = data.rows.len()
            } else {
                counts.related += data.rows.len()
            }
            if counts.applications > ROWS || counts.applications + counts.related > RECORDS {
                return Err(LIMIT);
            }
            layout.push((name, cols, data, append_null));
        }
        if layout.len() != self.tables.len() {
            return Err(INVALID);
        }
        // Historical events already carry their computed effects. Replaying triggers would duplicate
        // notifications, rebase submission dates and overwrite imported offer terms.
        let setting = DbConfig::SQLITE_DBCONFIG_ENABLE_TRIGGER;
        let before = tx.db_config(setting).map_err(|_| DB)?;
        tx.set_db_config(setting, false).map_err(|_| DB)?;
        let result = (|| -> R<()> {
            for (name, cols, table, append_null) in &layout {
                let mut placeholders = vec!["?"; cols.len()].join(",");
                if *append_null {
                    placeholders.push_str(",NULL");
                }
                let mut insert = tx
                    .prepare(&format!("INSERT INTO {name} VALUES({placeholders})"))
                    .map_err(|_| DB)?;
                for row in &table.rows {
                    validate_row(name, cols, row)?;
                    let mut values: Vec<_> = row.iter().map(Scalar::sql).collect();
                    if *name == "resume_versions" {
                        let (Some(Scalar::Int(id)), Some(Scalar::Int(n))) =
                            (row.first(), row.last())
                        else {
                            return Err(INVALID);
                        };
                        let n = usize::try_from(*n).map_err(|_| INVALID)?;
                        values.pop();
                        values.push(if n == 0 {
                            Value::Null
                        } else if matches!(&self.pdfs, Some(Pdfs::Included { .. })) {
                            let encoded = attachments.remove(id).ok_or(INVALID)?;
                            if encoded.len() != encoded_size(n) {
                                return Err(INVALID);
                            }
                            let bytes = STANDARD.decode(encoded).map_err(|_| INVALID)?;
                            if bytes.len() != n {
                                return Err(INVALID);
                            }
                            validate_pdf(&bytes).map_err(|_| INVALID)?;
                            counts.pdfs_included += 1;
                            Value::Blob(bytes)
                        } else {
                            counts.pdfs_omitted += 1;
                            Value::Null
                        });
                    }
                    insert
                        .execute(params_from_iter(values.iter()))
                        .map_err(|_| INVALID)?;
                }
            }
            if !attachments.is_empty() {
                return Err(INVALID);
            }
            if tx
                .prepare("PRAGMA foreign_key_check")
                .map_err(|_| DB)?
                .exists([])
                .map_err(|_| DB)?
            {
                return Err(INVALID);
            }
            Ok(())
        })();
        tx.set_db_config(setting, before).map_err(|_| DB)?;
        result?;
        Ok(counts)
    }
}
fn metadata_columns(cols: &mut [Column]) -> R<()> {
    if cols
        .iter()
        .map(|c| c.name.as_str())
        .ne(["id", "profile_id", "label", "archived", "pdf"])
    {
        return Err("version");
    }
    let pdf = cols.last_mut().ok_or("version")?;
    pdf.name = "pdf_bytes".into();
    pdf.integer = true;
    pdf.required = true;
    Ok(())
}
fn validate_row(table: &str, cols: &[Column], row: &[Scalar]) -> R<()> {
    if row.len() != cols.len() {
        return Err(INVALID);
    }
    for (c, v) in cols.iter().zip(row) {
        match v {
            Scalar::Null if !c.required => {}
            Scalar::Int(n) if c.integer => match c.name.as_str() {
                "pdf_bytes" if *n < 0 || *n > MAX_PDF as i64 => return Err(LIMIT),
                "id" | "application_id" | "resume_version_id" | "profile_id" if *n <= 0 => {
                    return Err(INVALID)
                }
                "notified" | "done" | "archived" if !matches!(n, 0 | 1) => return Err(INVALID),
                _ => {}
            },
            Scalar::Text(t) if !c.integer => {
                if t.len() > TEXT {
                    return Err(LIMIT);
                }
                if t.contains('\0') {
                    return Err(INVALID);
                }
                match (table, c.name.as_str()) {
                    (_, "company" | "position" | "status" | "title" | "name")
                        if t.trim().is_empty() =>
                    {
                        return Err(INVALID)
                    }
                    ("applications", "status") if matches!(t.as_str(), "archived" | "restored") => {
                        return Err(INVALID)
                    }
                    ("stage_versions", "snapshot") => validate_stages(t)?,
                    (_, "applied_on" | "last_contact" | "submitted_on" | "deadline")
                        if !t.is_empty() && !crate::validation::day(t) =>
                    {
                        return Err(INVALID)
                    }
                    ("reminders", "due") if !crate::validation::minute(t) => return Err(INVALID),
                    ("resume_profiles", "name") | ("resume_versions", "label")
                        if !crate::validation::label(t, 128) || t.trim() != t =>
                    {
                        return Err(INVALID)
                    }
                    ("custom_statuses", "name")
                        if !crate::validation::label(t, 128)
                            || t.trim() != t
                            || crate::statuses::BUILTIN.contains(&t.to_lowercase().as_str())
                            || matches!(t.to_lowercase().as_str(), "archived" | "restored") =>
                    {
                        return Err(INVALID)
                    }
                    _ => {}
                }
            }
            _ => return Err(INVALID),
        }
    }
    Ok(())
}
fn validate_stages(text: &str) -> R<()> {
    let items: Vec<crate::stages::Stage> = serde_json::from_str(text).map_err(|_| INVALID)?;
    crate::stages::validate(&items).map_err(|_| INVALID)
}
