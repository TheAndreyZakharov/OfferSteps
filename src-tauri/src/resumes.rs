//! A résumé is a role with explicitly named document versions. Local attachments are
//! opaque, immutable SQLite BLOBs; no filename, source path or PDF bytes enter IPC.
use crate::{db_tasks::run_db, Database};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
use tauri::{State, WebviewWindow};

pub(crate) const MAX_PDF: usize = 16 * 1024 * 1024;

#[derive(Default, Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Scope {
    #[default]
    All,
    Unassigned,
    Profile {
        id: i64,
    },
    Version {
        id: i64,
    },
}

impl Scope {
    // Only typed numeric IDs are interpolated. Missing/deleted IDs produce zero
    // rows, never the full dataset. Archived cohorts remain queryable.
    pub(crate) fn predicate(self, version_column: &str) -> String {
        match self {
            Self::All => "1".to_owned(),
            Self::Unassigned => format!("{version_column} IS NULL"),
            Self::Profile { id } => format!(
                "{version_column} IN (SELECT id FROM main.resume_versions WHERE profile_id={id})"
            ),
            Self::Version { id } => format!("{version_column}={id}"),
        }
    }
}

/// Reuse unchanged SQL for counts, drilldowns, aggregates and pagination. View
/// definitions are connection-local and briefly shadow the three root relations
/// under the same mutex as every write, backup and scheduled notification. The
/// savepoint's rollback (also on error/unwind) drops them without persistent DDL.
pub(crate) fn scoped<T>(
    db: &mut Connection,
    scope: Option<Scope>,
    f: impl FnOnce(&Connection) -> rusqlite::Result<T>,
) -> rusqlite::Result<T> {
    let scope = scope.unwrap_or_default();
    if scope == Scope::All {
        return f(db);
    }
    let mut guard = db.savepoint()?;
    let predicate = scope.predicate("resume_version_id");
    guard.execute_batch(&format!(
        "CREATE TEMP VIEW applications AS SELECT * FROM main.applications WHERE {predicate};
         CREATE TEMP VIEW company_directory AS SELECT DISTINCT company FROM temp.applications;
         CREATE TEMP VIEW visible_reminders AS SELECT r.* FROM main.visible_reminders r
            JOIN temp.applications a ON a.id=r.application_id;"
    ))?;
    let result = f(&guard);
    guard.rollback()?;
    guard.commit()?;
    result
}

pub(crate) async fn read<T: Send + 'static>(
    db: State<'_, Database>,
    scope: Option<Scope>,
    f: impl FnOnce(&Connection) -> rusqlite::Result<T> + Send + 'static,
) -> Result<T, String> {
    run_db(db, move |conn| scoped(conn, scope, f)).await
}

// Missing on older clients means "not edited"; explicit null means "unassigned".
pub(crate) fn assignment<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<Option<i64>>, D::Error> {
    Ok(Some(Option::<i64>::deserialize(d)?))
}
pub(crate) fn assign(db: &Connection, app: i64, version: Option<i64>) -> rusqlite::Result<()> {
    if db.execute("UPDATE applications SET resume_version_id=?1 WHERE id=?2 AND
        (?1 IS NULL OR resume_version_id=?1 OR EXISTS (SELECT 1 FROM resume_versions v
          JOIN resume_profiles p ON p.id=v.profile_id WHERE v.id=?1 AND NOT v.archived AND NOT p.archived))",
        params![version,app])? !=1 {return Err(rusqlite::Error::InvalidQuery);}
    Ok(())
}

#[derive(Serialize)]
pub struct Profile {
    id: i64,
    name: String,
    archived: bool,
}
#[derive(Serialize)]
pub struct Version {
    id: i64,
    profile_id: i64,
    label: String,
    archived: bool,
    has_pdf: bool,
    pdf_bytes: u64,
}
#[derive(Serialize)]
pub struct Catalog {
    profiles: Vec<Profile>,
    versions: Vec<Version>,
}
fn catalog(db: &Connection) -> rusqlite::Result<Catalog> {
    let mut q =
        db.prepare("SELECT id,name,archived FROM resume_profiles ORDER BY archived,fold(name),id")?;
    let profiles = q
        .query_map([], |r| {
            Ok(Profile {
                id: r.get(0)?,
                name: r.get(1)?,
                archived: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut q=db.prepare("SELECT id,profile_id,label,archived,pdf IS NOT NULL,coalesce(length(pdf),0) FROM resume_versions ORDER BY profile_id,archived,id")?;
    let versions = q
        .query_map([], |r| {
            Ok(Version {
                id: r.get(0)?,
                profile_id: r.get(1)?,
                label: r.get(2)?,
                archived: r.get(3)?,
                has_pdf: r.get(4)?,
                pdf_bytes: r.get(5)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Catalog { profiles, versions })
}
#[tauri::command]
pub async fn resume_catalog(db: State<'_, Database>) -> Result<Catalog, String> {
    run_db(db, |c| catalog(c)).await
}
fn store_profile(
    db: &Connection,
    id: Option<i64>,
    name: &str,
    archived: bool,
) -> rusqlite::Result<i64> {
    let name = name.trim();
    if !crate::validation::label(name, 128) {
        return Err(rusqlite::Error::InvalidQuery);
    }
    if let Some(id) = id {
        if db.execute(
            "UPDATE resume_profiles SET name=?,archived=? WHERE id=?",
            params![name, archived, id],
        )? != 1
        {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        Ok(id)
    } else {
        db.execute(
            "INSERT INTO resume_profiles(name,archived) VALUES(?,?)",
            params![name, archived],
        )?;
        Ok(db.last_insert_rowid())
    }
}
fn store_version(
    db: &Connection,
    id: Option<i64>,
    profile: i64,
    label: &str,
    archived: bool,
) -> rusqlite::Result<i64> {
    let label = label.trim();
    if !crate::validation::label(label, 128) {
        return Err(rusqlite::Error::InvalidQuery);
    }
    if let Some(id) = id {
        // Moving a version to a different role would silently change historical assignments.
        if db.execute(
            "UPDATE resume_versions SET label=?,archived=? WHERE id=? AND profile_id=?",
            params![label, archived, id, profile],
        )? != 1
        {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        Ok(id)
    } else {
        if db.execute("INSERT INTO resume_versions(profile_id,label,archived) SELECT id,?,? FROM resume_profiles WHERE id=? AND NOT archived",params![label,archived,profile])?!=1{
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        Ok(db.last_insert_rowid())
    }
}
#[tauri::command]
pub async fn save_resume_profile(
    db: State<'_, Database>,
    id: Option<i64>,
    name: String,
    archived: bool,
) -> Result<i64, String> {
    run_db(db, move |c| store_profile(c, id, &name, archived)).await
}
#[tauri::command]
pub async fn save_resume_version(
    db: State<'_, Database>,
    id: Option<i64>,
    profile_id: i64,
    label: String,
    archived: bool,
) -> Result<i64, String> {
    run_db(db, move |c| {
        store_version(c, id, profile_id, &label, archived)
    })
    .await
}

type FileResult<T> = Result<T, &'static str>;
// A bounded structural preflight, not a PDF renderer or sanitizer. Both classic
// xref tables and modern xref streams are accepted. Never decompress/execute content.
pub(crate) fn validate_pdf(bytes: &[u8]) -> FileResult<()> {
    if bytes.len() > MAX_PDF {
        return Err("pdf_limit");
    }
    if bytes.len() < 40
        || !bytes.starts_with(b"%PDF-")
        || !matches!(bytes[5], b'1' | b'2')
        || bytes[6] != b'.'
        || !bytes[7].is_ascii_digit()
        || !matches!(bytes[8], b'\r' | b'\n')
    {
        return Err("invalid_pdf");
    }
    let tail = bytes
        .trim_ascii_end()
        .strip_suffix(b"%%EOF")
        .ok_or("invalid_pdf")?
        .trim_ascii_end();
    let last = &tail[tail.len().saturating_sub(128)..];
    let i = last
        .windows(9)
        .rposition(|s| s == b"startxref")
        .ok_or("invalid_pdf")?;
    let raw = &last[i + 9..];
    if !raw.first().is_some_and(u8::is_ascii_whitespace) {
        return Err("invalid_pdf");
    }
    let off = std::str::from_utf8(raw.trim_ascii())
        .ok()
        .and_then(|s| s.parse::<usize>().ok())
        .filter(|&n| n >= 9 && n < tail.len())
        .ok_or("invalid_pdf")?;
    let target = &tail[off..];
    let header = &target[..target.len().min(8192)];
    let obj = |b: &[u8]| {
        let mut t = b.split(u8::is_ascii_whitespace).filter(|s| !s.is_empty());
        matches!(t.next(),Some(n) if n.iter().all(u8::is_ascii_digit))
            && matches!(t.next(),Some(n) if n.iter().all(u8::is_ascii_digit))
            && t.next()
                .is_some_and(|v| v == b"obj" || v.starts_with(b"obj<<"))
    };
    if target
        .strip_prefix(b"xref")
        .is_some_and(|s| s.first().is_some_and(u8::is_ascii_whitespace))
    {
        if !target.windows(7).any(|w| w == b"trailer") || !target.windows(5).any(|w| w == b"/Size")
        {
            return Err("invalid_pdf");
        }
    } else if !obj(header)
        || !header.windows(5).any(|w| w == b"/XRef")
        || !header.windows(6).any(|w| w == b"stream")
    {
        return Err("invalid_pdf");
    }
    if !bytes.windows(6).any(|w| w == b"endobj") {
        return Err("invalid_pdf");
    }
    Ok(())
}
fn extension(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"))
}
fn load(path: &Path) -> FileResult<Vec<u8>> {
    if !extension(path) {
        return Err("invalid_pdf");
    }
    if !fs::symlink_metadata(path).map_err(|_| "pdf_io")?.is_file() {
        return Err("pdf_io");
    }
    let mut options = fs::OpenOptions::new();
    options.read(true);
    // Reject symlink/reparse-point swaps between the panel and open; never
    // block on a swapped FIFO before confirming the type of the opened handle.
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.custom_flags(0x0020_0000); // FILE_FLAG_OPEN_REPARSE_POINT
    }
    let f = options.open(path).map_err(|_| "pdf_io")?;
    let meta = f.metadata().map_err(|_| "pdf_io")?;
    if !meta.is_file() {
        return Err("pdf_io");
    }
    if meta.len() > MAX_PDF as u64 {
        return Err("pdf_limit");
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    f.take((MAX_PDF + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| "pdf_io")?;
    validate_pdf(&bytes)?;
    Ok(bytes)
}
fn save_file(path: &Path, bytes: &[u8]) -> FileResult<()> {
    if !extension(path) {
        return Err("invalid_pdf");
    }
    validate_pdf(bytes)?;
    if fs::symlink_metadata(path).is_ok_and(|m| !m.is_file()) {
        return Err("pdf_io");
    }
    let mut tmp =
        tempfile::NamedTempFile::new_in(path.parent().ok_or("pdf_io")?).map_err(|_| "pdf_io")?;
    tmp.write_all(bytes).map_err(|_| "pdf_io")?;
    tmp.as_file().sync_all().map_err(|_| "pdf_io")?;
    tmp.persist(path).map_err(|_| "pdf_io")?;
    Ok(())
}
fn attach(db: &Connection, id: i64, bytes: &[u8]) -> FileResult<()> {
    validate_pdf(bytes)?;
    let changed = db
        .execute(
            "UPDATE resume_versions SET pdf=?1 WHERE id=?2 AND pdf IS NULL AND NOT archived
            AND profile_id IN (SELECT id FROM resume_profiles WHERE NOT archived)",
            params![bytes, id],
        )
        .map_err(|_| "pdf_io")?;
    if changed != 1 {
        return Err("pdf_locked");
    }
    Ok(())
}

async fn choose(window: WebviewWindow, export: bool) -> FileResult<Option<PathBuf>> {
    let (tx, mut rx) = tauri::async_runtime::channel(1);
    let parent = window.clone();
    window
        .run_on_main_thread(move || {
            let panel = rfd::AsyncFileDialog::new()
                .set_parent(&parent)
                .add_filter("PDF", &["pdf"]);
            let future: std::pin::Pin<
                Box<dyn std::future::Future<Output = Option<rfd::FileHandle>> + Send>,
            > = if export {
                Box::pin(panel.set_file_name("Resume.pdf").save_file())
            } else {
                Box::pin(panel.pick_file())
            };
            tauri::async_runtime::spawn(async move {
                let _ = tx.send(future.await.map(|f| f.path().to_owned())).await;
            });
        })
        .map_err(|_| "pdf_io")?;
    rx.recv().await.ok_or("pdf_io")
}
#[tauri::command]
pub async fn import_resume_pdf(
    window: WebviewWindow,
    db: State<'_, Database>,
    id: i64,
) -> Result<bool, String> {
    let Some(path) = choose(window, false).await? else {
        return Ok(false);
    };
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = load(&path)?;
        let conn = db.lock().map_err(|_| "pdf_io")?;
        attach(&conn, id, &bytes)?;
        Ok(true)
    })
    .await
    .map_err(|_| "pdf_io".to_owned())?
}
#[tauri::command]
pub async fn export_resume_pdf(
    window: WebviewWindow,
    db: State<'_, Database>,
    id: i64,
) -> Result<bool, String> {
    let Some(path) = choose(window, true).await? else {
        return Ok(false);
    };
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move|| {
        let bytes:Vec<u8>=db.lock().map_err(|_|"pdf_io")?.query_row(
            "SELECT pdf FROM resume_versions WHERE id=? AND pdf IS NOT NULL AND length(pdf)<=16777216",[id],|r|r.get(0)).optional().map_err(|_|"pdf_io")?.ok_or("pdf_unavailable")?;
        save_file(&path,&bytes)?;
        Ok(true)
    }).await.map_err(|_|"pdf_io".to_owned())?
}

// Plain ASCII, one page, standard font, real cross-reference offsets.
// Only compiled into DEV or tests; no synthetic content ships in the normal build.
#[cfg(any(test, feature = "demo"))]
pub(super) fn sample_pdf(role: &str, version: &str) -> Vec<u8> {
    let line=format!("BT /F1 22 Tf 72 720 Td ({role} - {version}) Tj 0 -38 Td /F1 12 Tf (OfferSteps fictional application portfolio) Tj 0 -24 Td (Sample experience: designed, delivered and reviewed a small project.) Tj ET");
    let objects=[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Count 1 /Kids [3 0 R] >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>".into(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
        format!("<< /Length {} >>\nstream\n{line}\nendstream",line.len()),
    ];
    let mut pdf = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, object) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        writeln!(pdf, "{} 0 obj\n{object}\nendobj", i + 1).unwrap();
    }
    let offset = pdf.len();
    writeln!(pdf, "xref\n0 6\n0000000000 65535 f ").unwrap();
    for o in offsets {
        writeln!(pdf, "{o:010} 00000 n ").unwrap();
    }
    writeln!(
        pdf,
        "trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{offset}\n%%EOF"
    )
    .unwrap();
    pdf
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> Connection {
        let mut c = Connection::open_in_memory().unwrap();
        crate::migrate(&mut c).unwrap();
        c
    }
    #[test]
    fn legacy_migration_preserves_free_text_without_inventing_roles() {
        let mut c = Connection::open_in_memory().unwrap();
        for sql in &crate::MIGRATIONS[..11] {
            c.execute_batch(sql).unwrap();
        }
        c.execute("INSERT INTO applications(id,company,position,resume) VALUES(27,'Example','Role',' Мой CV / v2 ')",[]).unwrap();
        crate::migrate(&mut c).unwrap();
        let (name, id): (String, Option<i64>) = c
            .query_row(
                "SELECT resume,resume_version_id FROM applications WHERE id=27",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!((name, id), (" Мой CV / v2 ".into(), None));
        assert!(catalog(&c).unwrap().profiles.is_empty());
    }
    #[test]
    fn inactive_metadata_retains_assignments_but_is_not_available_for_new_ones() {
        let c = db();
        let p = store_profile(&c, None, " Engineering ", false).unwrap();
        let other = store_profile(&c, None, "Design", false).unwrap();
        let v = store_version(&c, None, p, "v1", false).unwrap();
        assert!(store_profile(&c, None, "engineering", false).is_err());
        assert!(store_version(&c, None, p, "V1", false).is_err());
        assert!(store_version(&c, Some(v), other, "v2", false).is_err());
        c.execute_batch("INSERT INTO applications(company,position) VALUES('A','X'),('B','Y');")
            .unwrap();
        assign(&c, 1, Some(v)).unwrap();
        store_profile(&c, Some(p), "Engineering", true).unwrap();
        assert!(assign(&c, 2, Some(v)).is_err());
        assign(&c, 1, Some(v)).unwrap();
        assert!(store_version(&c, None, p, "v2", false).is_err());
        assert!(c
            .execute("DELETE FROM resume_versions WHERE id=?", [v])
            .is_err());
        store_profile(&c, Some(p), "Engineering", false).unwrap();
        store_version(&c, Some(v), p, "v1", true).unwrap();
        assert!(assign(&c, 2, Some(v)).is_err());
        store_version(&c, Some(v), p, "v1", false).unwrap();
        assign(&c, 2, Some(v)).unwrap();
        assert!(assign(&c, 1, Some(999)).is_err());
        assign(&c, 1, None).unwrap();
        assert!(catalog(&c)
            .unwrap()
            .versions
            .iter()
            .all(|v| !v.has_pdf && v.pdf_bytes == 0));
    }

    #[test]
    fn scoped_relations_are_consistent_isolated_and_released_even_after_errors() {
        let mut c = db();
        c.execute_batch("INSERT INTO resume_profiles(name) VALUES('Engineering'),('Design');
            INSERT INTO resume_versions(profile_id,label) VALUES(1,'v1'),(1,'v2'),(2,'v1');
            INSERT INTO applications(company,position,resume_version_id,status) VALUES
                 ('A','One',1,'offer'),('B','Two',2,'offer'),('C','Three',3,'offer'),('D','Four',NULL,'offer');
            INSERT INTO company_profiles(company) VALUES('Orphan');
            INSERT INTO reminders(application_id,title,due) VALUES(1,'One','2030-01-01T12:00'),
                (3,'Three','2030-01-01T12:00'),(NULL,'General','2030-01-01T12:00');").unwrap();
        let counts = |c: &Connection| {
            c.query_row("SELECT (SELECT count(*) FROM applications),(SELECT count(*) FROM company_directory),(SELECT count(*) FROM visible_reminders)",[],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,i64>(1)?,r.get::<_,i64>(2)?)))
        };
        for (scope, want) in [
            (Scope::Profile { id: 1 }, (2, 2, 1)),
            (Scope::Version { id: 2 }, (1, 1, 0)),
            (Scope::Profile { id: 999 }, (0, 0, 0)),
            (Scope::Unassigned, (1, 1, 0)),
            (Scope::All, (4, 5, 3)),
        ] {
            assert_eq!(scoped(&mut c, Some(scope), counts).unwrap(), want);
            assert_eq!(counts(&c).unwrap(), (4, 5, 3));
        }
        let fail = scoped(&mut c, Some(Scope::Unassigned), |d| {
            d.execute("UPDATE applications SET resume='bad'", [])
        });
        assert!(fail.is_err());
        assert_eq!(counts(&c).unwrap(), (4, 5, 3));
        c.execute("UPDATE applications SET resume='OK' WHERE id=1", [])
            .unwrap();
    }
    #[test]
    fn attachments_are_bounded_opaque_immutable_and_privately_exported() {
        let c = db();
        let role = store_profile(&c, None, "Engineering", false).unwrap();
        let v = store_version(&c, None, role, "v1", false).unwrap();
        let bytes = sample_pdf("Engineering", "v1");
        assert_eq!(validate_pdf(&bytes), Ok(()));
        assert!(validate_pdf(b"%PDF-1.7\npretend pdf\n%%EOF").is_err());
        let mut wrong = bytes.clone();
        let x = wrong.windows(5).position(|x| x == b"xref\n").unwrap();
        wrong[x] = b'?';
        assert!(validate_pdf(&wrong).is_err());
        assert_eq!(validate_pdf(&vec![0; MAX_PDF + 1]), Err("pdf_limit"));
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("resume.PDF");
        save_file(&path, &bytes).unwrap();
        assert_eq!(load(&path).unwrap(), bytes);
        attach(&c, v, &bytes).unwrap();
        assert_eq!(attach(&c, v, &bytes), Err("pdf_locked"));
        let item = &catalog(&c).unwrap().versions[0];
        assert!(item.has_pdf);
        assert_eq!(item.pdf_bytes, bytes.len() as u64);
        let shown = serde_json::to_string(&catalog(&c).unwrap()).unwrap();
        assert!(!shown.contains("xref") && !shown.contains("resume.PDF"));
        assert!(save_file(&dir.path().join("resume.html"), &bytes).is_err());
        #[cfg(unix)]
        {
            use std::os::unix::fs::{symlink, PermissionsExt};
            assert_eq!(
                fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
            let link = dir.path().join("link.pdf");
            symlink(&path, &link).unwrap();
            assert!(load(&link).is_err());
            assert!(save_file(&link, &bytes).is_err());
        }
        let broken = dir.path().join("broken.pdf");
        fs::write(&broken, b"not a PDF").unwrap();
        assert!(load(&broken).is_err());
    }
}
