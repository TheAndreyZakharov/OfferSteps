//! Only a native panel may introduce a path. The renderer receives counts, never files or records.
mod archive;
mod sheets;
#[cfg(test)]
mod tests;
mod workbook;
use crate::Database;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager, WebviewWindow};

// Importable formats use symmetric limits. Complete workbooks are export-only and have
// their own expanded-size ceiling.
const BYTES: usize = 32 * 1024 * 1024;
const ROWS: usize = 10_000;
const RECORDS: usize = 180_000;
const TEXT: usize = 1024 * 1024;
type R<T> = Result<T, &'static str>;
const INVALID: &str = "invalid";
const LIMIT: &str = "limit";
const DB: &str = "database";
const IO: &str = "io";
#[derive(Deserialize, Serialize, Copy, Clone, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Json,
    Csv,
    Xlsx,
    Workbook,
}
impl Format {
    fn ext(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Csv => "csv",
            Self::Xlsx | Self::Workbook => "xlsx",
        }
    }
}
#[derive(Deserialize, Copy, Clone, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    All,
    Active,
    Archived,
}
#[derive(Default, Serialize, Debug, PartialEq)]
pub struct Counts {
    applications: usize,
    related: usize,
    skipped: usize,
    pdfs_included: usize,
    pdfs_omitted: usize,
}
#[derive(Serialize)]
pub struct Preview {
    token: u64,
    format: Format,
    counts: Counts,
}
enum Import {
    Full(archive::Archive),
    Cards(Vec<sheets::Card>),
}
impl Import {
    fn perform(&self, db: &mut Connection, commit: bool) -> R<Counts> {
        let tx = db.transaction().map_err(|_| DB)?;
        let counts = match self {
            Self::Full(a) => a.insert(&tx)?,
            Self::Cards(c) => sheets::insert(&tx, c)?,
        };
        if commit {
            tx.commit().map_err(|_| DB)?
        } else {
            tx.rollback().map_err(|_| DB)?
        }
        Ok(counts)
    }
}
struct Pending {
    token: u64,
    since: Instant,
    data: Import,
}
#[derive(Default)]
pub struct ImportSlot(Mutex<Option<Pending>>, AtomicU64);
impl ImportSlot {
    fn clear(&self) -> R<()> {
        self.0.lock().map_err(|_| DB)?.take();
        Ok(())
    }
    fn store(&self, data: Import, format: Format, counts: Counts) -> R<Preview> {
        let token = self.1.fetch_add(1, Ordering::Relaxed) + 1;
        *self.0.lock().map_err(|_| DB)? = Some(Pending {
            token,
            since: Instant::now(),
            data,
        });
        Ok(Preview {
            token,
            format,
            counts,
        })
    }
    fn take(&self, token: u64) -> R<Import> {
        let mut slot = self.0.lock().map_err(|_| DB)?;
        if slot.as_ref().is_none_or(|p| p.token != token) {
            return Err("expired");
        }
        let p = slot.take().ok_or("expired")?;
        if p.since.elapsed() > Duration::from_secs(600) {
            return Err("expired");
        }
        Ok(p.data)
    }
}
fn extension(path: &Path) -> R<Format> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .ok_or("extension")?;
    [Format::Csv, Format::Json, Format::Xlsx]
        .into_iter()
        .find(|f| ext.eq_ignore_ascii_case(f.ext()))
        .ok_or("extension")
}
fn read_file(path: &Path) -> R<(Format, Import)> {
    let fmt = extension(path)?;
    let m = fs::symlink_metadata(path).map_err(|_| IO)?;
    if !m.is_file() {
        return Err(IO);
    }
    if m.len() > BYTES as u64 {
        return Err(LIMIT);
    }
    let mut buf = Vec::new();
    fs::File::open(path)
        .map_err(|_| IO)?
        .take(BYTES as u64 + 1)
        .read_to_end(&mut buf)
        .map_err(|_| IO)?;
    if buf.len() > BYTES {
        return Err(LIMIT);
    }
    let data = match fmt {
        Format::Json => Import::Full(serde_json::from_slice(&buf).map_err(|_| INVALID)?),
        other => Import::Cards(sheets::read(&buf, other)?),
    };
    Ok((fmt, data))
}
fn capture(db: &Connection) -> R<(archive::Archive, Counts)> {
    let read = db.unchecked_transaction().map_err(|_| DB)?;
    let result = archive::Archive::from_db(&read, false)?;
    read.commit().map_err(|_| DB)?;
    Ok(result)
}
#[cfg(test)]
fn encode(db: &Connection, format: Format, scope: Scope) -> R<(Vec<u8>, Counts)> {
    encode_with_options(db, format, scope, false)
}
fn encode_with_options(
    db: &Connection,
    format: Format,
    scope: Scope,
    include_pdfs: bool,
) -> R<(Vec<u8>, Counts)> {
    if include_pdfs && format != Format::Json {
        return Err("scope");
    }
    if format == Format::Workbook {
        if scope != Scope::All {
            return Err("scope");
        }
        let (archive, counts) = capture(db)?;
        return Ok((workbook::export(&archive, &counts)?, counts));
    }
    let read = db.unchecked_transaction().map_err(|_| DB)?;
    let result = match format {
        Format::Json if scope != Scope::All => Err("scope"),
        Format::Json => {
            let (archive, counts) = archive::Archive::from_db(&read, include_pdfs)?;
            let mut bytes = Vec::new();
            serde_json::to_writer(Bounded(&mut bytes), &archive).map_err(|_| LIMIT)?;
            Ok((bytes, counts))
        }
        _ => sheets::export(&read, format, scope),
    };
    read.commit().map_err(|_| DB)?;
    result
}
struct Bounded<'a>(&'a mut Vec<u8>);
impl Write for Bounded<'_> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        if b.len() > BYTES - self.0.len() {
            return Err(std::io::Error::other("too large"));
        }
        self.0.extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
fn save_file(path: &Path, fmt: Format, bytes: &[u8]) -> R<()> {
    if extension(path)?.ext() != fmt.ext() {
        return Err("extension");
    }
    if bytes.len() > BYTES {
        return Err(LIMIT);
    }
    if let Ok(m) = fs::symlink_metadata(path) {
        if !m.is_file() {
            return Err(IO);
        }
    }
    let mut f = tempfile::NamedTempFile::new_in(path.parent().ok_or(IO)?).map_err(|_| IO)?;
    f.write_all(bytes).map_err(|_| IO)?;
    f.as_file().sync_all().map_err(|_| IO)?;
    f.persist(path).map_err(|_| IO)?;
    Ok(())
}
// Construct the sheet on the window thread: AppKit's window and view handles
// must be accessed there. Only waiting for the result runs on the async runtime.
async fn choose(window: WebviewWindow, save: Option<Format>) -> R<Option<std::path::PathBuf>> {
    let (tx, mut rx) = tauri::async_runtime::channel(1);
    let parent = window.clone();
    window
        .run_on_main_thread(move || {
            let panel = rfd::AsyncFileDialog::new().set_parent(&parent);
            let future: std::pin::Pin<
                Box<dyn std::future::Future<Output = Option<rfd::FileHandle>> + Send>,
            > = if let Some(f) = save {
                let ext = f.ext();
                Box::pin(
                    panel
                        .add_filter(ext.to_uppercase(), &[ext])
                        .set_file_name(if f == Format::Workbook {
                            "OfferSteps-complete.xlsx".to_owned()
                        } else {
                            format!("OfferSteps.{ext}")
                        })
                        .save_file(),
                )
            } else {
                Box::pin(
                    panel
                        .add_filter("OfferSteps", &["json", "csv", "xlsx"])
                        .pick_file(),
                )
            };
            tauri::async_runtime::spawn(async move {
                let _ = tx
                    .send(future.await.map(|file| file.path().to_owned()))
                    .await;
            });
        })
        .map_err(|_| IO)?;
    rx.recv().await.ok_or(IO)
}
#[tauri::command]
pub async fn export_data(
    app: AppHandle,
    window: WebviewWindow,
    format: Format,
    scope: Scope,
    resume_scope: Option<crate::resumes::Scope>,
    include_pdfs: Option<bool>,
) -> Result<Option<Counts>, String> {
    let include_pdfs = include_pdfs.unwrap_or(false);
    let filtered = !matches!(resume_scope, None | Some(crate::resumes::Scope::All));
    let full = matches!(format, Format::Json | Format::Workbook);
    if (include_pdfs && format != Format::Json) || (full && (filtered || scope != Scope::All)) {
        return Err("scope".into());
    }
    let Some(path) = choose(window, Some(format)).await? else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || -> R<_> {
        let state = app.state::<Database>();
        let (bytes, counts) = if format == Format::Workbook {
            if scope != Scope::All {
                return Err("scope");
            }
            // Copy a consistent read transaction, then release the application's connection
            // before building the potentially large spreadsheet and writing its ZIP container.
            let (archive, counts) = {
                let db = state.lock().map_err(|_| DB)?;
                capture(&db)?
            };
            (workbook::export(&archive, &counts)?, counts)
        } else {
            let mut db = state.lock().map_err(|_| DB)?;
            if filtered {
                crate::resumes::scoped(&mut db, resume_scope, |read| {
                    Ok(sheets::export(read, format, scope))
                })
                .map_err(|_| DB)??
            } else {
                encode_with_options(&db, format, scope, include_pdfs)?
            }
        };
        save_file(&path, format, &bytes)?;
        Ok(Some(counts))
    })
    .await
    .map_err(|_| DB.to_string())?
    .map_err(String::from)
}
#[tauri::command]
pub async fn inspect_import(
    app: AppHandle,
    window: WebviewWindow,
) -> Result<Option<Preview>, String> {
    app.state::<ImportSlot>().clear()?;
    let Some(path) = choose(window, None).await? else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || -> R<_> {
        let (format, data) = read_file(&path)?;
        let state = app.state::<Database>();
        let counts = {
            let mut db = state.lock().map_err(|_| DB)?;
            data.perform(&mut db, false)?
        };
        Ok(Some(app.state::<ImportSlot>().store(data, format, counts)?))
    })
    .await
    .map_err(|_| DB.to_string())?
    .map_err(String::from)
}
#[tauri::command]
pub async fn apply_import(
    app: AppHandle,
    token: u64,
    confirm: bool,
) -> Result<Option<Counts>, String> {
    tauri::async_runtime::spawn_blocking(move || -> R<_> {
        let data = app.state::<ImportSlot>().take(token)?;
        if !confirm {
            return Ok(None);
        }
        let state = app.state::<Database>();
        let counts = {
            let mut db = state.lock().map_err(|_| DB)?;
            data.perform(&mut db, true)?
        };
        if let Some(wake) = app.try_state::<crate::reminders::Wake>() {
            wake.notify()
        }
        Ok(Some(counts))
    })
    .await
    .map_err(|_| DB.to_string())?
    .map_err(String::from)
}
