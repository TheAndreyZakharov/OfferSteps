use crate::Database;
use rusqlite::Connection;
use tauri::State;
/// Queue reads and writes without parking the WebView or asynchronous IPC workers
/// behind SQLite's single connection. Backups and the scheduler use the same lock.
pub(crate) async fn run_db<T: Send + 'static>(
    state: State<'_, Database>,
    f: impl FnOnce(&mut Connection) -> rusqlite::Result<T> + Send + 'static,
) -> Result<T, String> {
    queued(std::sync::Arc::clone(state.inner()), f).await
}

async fn queued<T: Send + 'static>(
    db: Database,
    f: impl FnOnce(&mut Connection) -> rusqlite::Result<T> + Send + 'static,
) -> Result<T, String> {
    static QUEUE: tauri::async_runtime::Mutex<()> = tauri::async_runtime::Mutex::const_new(());
    let turn = QUEUE.lock().await;
    tauri::async_runtime::spawn_blocking(move || {
        let _turn = turn;
        let mut conn = db.lock().map_err(|_| "Database unavailable".to_owned())?;
        f(&mut conn).map_err(|e| e.to_string())
    })
    .await
    .map_err(|_| "Database task unavailable".to_owned())?
}

#[test]
fn queued_work_releases_connection_after_success_and_error() {
    let db = std::sync::Arc::new(std::sync::Mutex::new(Connection::open_in_memory().unwrap()));
    let initial = std::sync::Arc::strong_count(&db);
    tauri::async_runtime::block_on(async {
        queued(db.clone(), |conn| {
            conn.execute_batch("CREATE TABLE example(value INTEGER)")
        })
        .await
        .unwrap();
        let mut work = Vec::new();
        for i in 0..12 {
            work.push(tauri::async_runtime::spawn(queued(
                db.clone(),
                move |conn| conn.execute("INSERT INTO example VALUES(?)", [i]),
            )));
        }
        for job in work {
            assert_eq!(job.await.unwrap().unwrap(), 1);
        }
        assert!(
            queued::<()>(db.clone(), |_| Err(rusqlite::Error::InvalidQuery))
                .await
                .is_err()
        );
        assert_eq!(
            queued(db.clone(), |conn| conn.query_row(
                "SELECT count(*) FROM example",
                [],
                |r| r.get::<_, i64>(0)
            ))
            .await
            .unwrap(),
            12
        );
    });
    assert_eq!(std::sync::Arc::strong_count(&db), initial);
}
