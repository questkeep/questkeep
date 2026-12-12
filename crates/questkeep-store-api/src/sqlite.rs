//! Reading the SQLite databases of other programs (Lutris, GOG Galaxy) without disturbing them.

use std::path::Path;
use std::time::{Duration, Instant};

use rusqlite::ffi::ErrorCode;
use rusqlite::limits::Limit;
use rusqlite::{Connection, OpenFlags};

use crate::ProviderError;

/// How long SQLite itself retries a locked database before the read gives up on it.
const BUSY_TIMEOUT: Duration = Duration::from_secs(2);

/// The largest database (with its `-wal` file) that is copied when it can't be read in place.
pub const MAX_COPY_BYTES: u64 = 2 * 1024 * 1024 * 1024;

/// Why a read failed: SQLite's own error, or a budget of [`query_rows`].
enum Failure {
    Sql(rusqlite::Error),
    Budget(String),
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Sql(e) => e.fmt(f),
            Self::Budget(message) => f.write_str(message),
        }
    }
}

/// Prepares a freshly opened connection (limits, a progress handler).
type Setup<'a> = &'a dyn Fn(&mut Connection) -> rusqlite::Result<()>;

/// Runs `read` on the database at `path`, opened read-only (SQLite retries a locked database for
/// two seconds). Only when that still fails because the database is busy, locked, or can't be
/// opened read-only (a WAL database whose shared-memory file can't be created, as with GOG Galaxy
/// under ProgramData) does it read a temporary copy instead, and only of databases up to
/// [`MAX_COPY_BYTES`]; the `-wal` file is copied too, so recent changes the owner has not
/// checkpointed yet are not lost. Any other error (a missing table, a syntax error) is returned at
/// once. `what` names the database in error messages.
pub fn read_foreign<T>(
    path: &Path,
    what: &str,
    read: impl Fn(&Connection) -> rusqlite::Result<T>,
) -> Result<T, ProviderError> {
    read_with(path, what, MAX_COPY_BYTES, &|_| Ok(()), &|conn| {
        read(conn).map_err(Failure::Sql)
    })
}

fn read_with<T>(
    path: &Path,
    what: &str,
    max_copy: u64,
    setup: Setup<'_>,
    read: &dyn Fn(&Connection) -> Result<T, Failure>,
) -> Result<T, ProviderError> {
    let failed = |e: &dyn std::fmt::Display| {
        ProviderError::Parse(format!("could not read the {what} {}: {e}", path.display()))
    };
    let first = match open_read_only(path, setup)
        .map_err(Failure::Sql)
        .and_then(|conn| read(&conn))
    {
        Ok(value) => return Ok(value),
        Err(e) => e,
    };
    let Failure::Sql(sql) = &first else {
        return Err(failed(&first));
    };
    if !copy_helps(sql) {
        return Err(failed(&first));
    }
    // A database that isn't there can't be copied either.
    let Ok(meta) = std::fs::metadata(path) else {
        return Err(failed(&first));
    };
    let size = meta.len() + std::fs::metadata(wal_path(path)).map_or(0, |m| m.len());
    if size > max_copy {
        return Err(failed(&format_args!(
            "{first} (too large to read from a copy: {} MB)",
            size / (1024 * 1024)
        )));
    }
    tracing::info!(
        "reading a copy of the {what} {} ({} KB), it can't be read in place: {first}",
        path.display(),
        size / 1024
    );
    read_copy(path, setup, read).map_err(|e| failed(&format_args!("{first}; copy: {e}")))
}

/// Whether reading a copy can get around this error: the owner holds a lock, or SQLite can't
/// open the file (or its shared-memory file) read-only.
fn copy_helps(e: &rusqlite::Error) -> bool {
    matches!(
        e.sqlite_error_code(),
        Some(
            ErrorCode::DatabaseBusy
                | ErrorCode::DatabaseLocked
                | ErrorCode::CannotOpen
                | ErrorCode::ReadOnly
        )
    )
}

fn open_read_only(path: &Path, setup: Setup<'_>) -> rusqlite::Result<Connection> {
    let mut conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    conn.busy_timeout(BUSY_TIMEOUT)?;
    setup(&mut conn)?;
    Ok(conn)
}

fn wal_path(path: &Path) -> std::path::PathBuf {
    let mut wal = path.as_os_str().to_owned();
    wal.push("-wal");
    wal.into()
}

fn read_copy<T>(
    path: &Path,
    setup: Setup<'_>,
    read: &dyn Fn(&Connection) -> Result<T, Failure>,
) -> Result<T, String> {
    let dir = std::env::temp_dir().join(format!("questkeep-db-{}", uuid::Uuid::new_v4()));
    let result = (|| {
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let copy = dir.join("copy.db");
        std::fs::copy(path, &copy).map_err(|e| e.to_string())?;
        let wal = wal_path(path);
        if wal.is_file() {
            std::fs::copy(&wal, dir.join("copy.db-wal")).map_err(|e| e.to_string())?;
        }
        // Our own copy: opened writable so SQLite can replay the WAL into it.
        let mut conn = Connection::open(&copy).map_err(|e| e.to_string())?;
        setup(&mut conn).map_err(|e| e.to_string())?;
        read(&conn).map_err(|e| e.to_string())
    })();
    let _ = std::fs::remove_dir_all(&dir);
    result
}

/// The most rows [`query_rows`] answers with: a plugin cannot make the app hold a whole huge
/// table.
pub const MAX_QUERY_ROWS: usize = 200_000;

/// The most bytes [`query_rows`] answers with (about, as JSON); also the longest single text or
/// blob a query may make.
pub const MAX_QUERY_BYTES: usize = 16 * 1024 * 1024;

/// How many SQLite steps run between two looks at the deadline.
const PROGRESS_STEPS: i32 = 1_000;

/// The answer of [`query_rows`].
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct QueryRows {
    pub columns: Vec<String>,
    /// Numbers, text and null; a blob is `{"blob": "<hex>"}`.
    pub rows: Vec<Vec<serde_json::Value>>,
}

/// Runs one read-only statement on another program's database, like [`read_foreign`] (a locked
/// database is read from a copy). `params` are bound as text. Statements that would change
/// something, and several statements at once, are refused. The query is stopped at `deadline`
/// (the plugin call's), and answers larger than [`MAX_QUERY_BYTES`] or [`MAX_QUERY_ROWS`] are
/// refused with an error.
pub fn query_rows(
    path: &Path,
    what: &str,
    sql: &str,
    params: &[String],
    deadline: Instant,
) -> Result<QueryRows, ProviderError> {
    let setup = move |conn: &mut Connection| -> rusqlite::Result<()> {
        conn.set_limit(
            Limit::SQLITE_LIMIT_LENGTH,
            i32::try_from(MAX_QUERY_BYTES).unwrap_or(i32::MAX),
        )?;
        conn.progress_handler(PROGRESS_STEPS, Some(move || Instant::now() >= deadline))
    };
    read_with(path, what, MAX_COPY_BYTES, &setup, &|conn| {
        run_query(conn, sql, params).map_err(|e| match e {
            Failure::Sql(e) => match e.sqlite_error_code() {
                Some(ErrorCode::OperationInterrupted) => {
                    Failure::Budget("the query did not finish in time and was stopped".into())
                }
                Some(ErrorCode::TooBig) => Failure::Budget(format!(
                    "the query made a value larger than {} MB",
                    MAX_QUERY_BYTES / (1024 * 1024)
                )),
                _ => Failure::Sql(e),
            },
            budget => budget,
        })
    })
}

fn run_query(conn: &Connection, sql: &str, params: &[String]) -> Result<QueryRows, Failure> {
    use rusqlite::types::ValueRef;
    use serde_json::Value;
    // Only reading statements: `ATTACH` and some `PRAGMA`s count as read-only to SQLite but can
    // create files or reach other databases.
    let first_word: String = sql
        .trim_start()
        .chars()
        .take_while(char::is_ascii_alphabetic)
        .collect();
    if !["select", "with", "values"].contains(&first_word.to_ascii_lowercase().as_str()) {
        return Err(Failure::Sql(rusqlite::Error::InvalidQuery));
    }
    let mut stmt = conn.prepare(sql).map_err(Failure::Sql)?;
    if !stmt.readonly() {
        return Err(Failure::Sql(rusqlite::Error::InvalidQuery));
    }
    let columns: Vec<String> = stmt.column_names().map(|c| c.to_string()).collect();
    let mut bytes: usize = columns.iter().map(|c| c.len() + 3).sum();
    let mut rows = stmt
        .query(rusqlite::params_from_iter(params.iter()))
        .map_err(Failure::Sql)?;
    let mut out = Vec::new();
    while let Some(row) = rows.next().map_err(Failure::Sql)? {
        if out.len() >= MAX_QUERY_ROWS {
            return Err(Failure::Budget(format!(
                "the query answers more than {MAX_QUERY_ROWS} rows"
            )));
        }
        let mut values = Vec::with_capacity(columns.len());
        for i in 0..columns.len() {
            let value = row.get_ref(i).map_err(Failure::Sql)?;
            // Separators, quotes and numbers count 16 bytes; a blob's hex twice its length.
            let size = match value {
                ValueRef::Text(t) => t.len(),
                ValueRef::Blob(b) => b.len().saturating_mul(2),
                _ => 0,
            };
            bytes = bytes.saturating_add(size).saturating_add(16);
            if bytes > MAX_QUERY_BYTES {
                return Err(Failure::Budget(format!(
                    "the answer is larger than {} MB",
                    MAX_QUERY_BYTES / (1024 * 1024)
                )));
            }
            values.push(match value {
                ValueRef::Null => Value::Null,
                ValueRef::Integer(n) => Value::from(n),
                ValueRef::Real(f) => {
                    serde_json::Number::from_f64(f).map_or(Value::Null, Value::Number)
                }
                ValueRef::Text(t) => Value::String(String::from_utf8_lossy(t).into_owned()),
                ValueRef::Blob(b) => {
                    let hex: String = b.iter().map(|byte| format!("{byte:02x}")).collect();
                    serde_json::json!({ "blob": hex })
                }
            });
        }
        out.push(values);
    }
    Ok(QueryRows { columns, rows: out })
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    fn count(conn: &Connection) -> rusqlite::Result<i64> {
        conn.query_row("SELECT count(*) FROM t", [], |r| r.get(0))
    }

    fn later() -> Instant {
        Instant::now() + Duration::from_secs(30)
    }

    fn database(rows: &str) -> (tempfile::TempDir, std::path::PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("a.db");
        Connection::open(&path)
            .unwrap()
            .execute_batch(&format!("CREATE TABLE t(x); INSERT INTO t VALUES {rows};"))
            .unwrap();
        (tmp, path)
    }

    #[test]
    fn reads_directly_and_reports_missing_files() {
        let (tmp, path) = database("(1), (2)");
        assert_eq!(read_foreign(&path, "test database", count).unwrap(), 2);
        let err = read_foreign(&tmp.path().join("nope.db"), "test database", count).unwrap_err();
        assert!(err.to_string().contains("test database"));
    }

    #[test]
    fn other_errors_return_at_once_without_a_copy() {
        let (_tmp, path) = database("(1)");
        for sql in ["SELECT * FROM missing", "SELEKT 1"] {
            let calls = Cell::new(0);
            let err = read_foreign(&path, "test database", |conn| {
                calls.set(calls.get() + 1);
                conn.query_row(sql, [], |r| r.get::<_, i64>(0))
            })
            .unwrap_err();
            assert_eq!(calls.get(), 1, "{sql}: {err}");
            assert!(!err.to_string().contains("copy"), "{err}");
        }
    }

    #[test]
    fn a_locked_database_is_read_from_a_copy() {
        let (_tmp, path) = database("(1), (2)");
        // A writer in the middle of a transaction holds the exclusive lock, longer than the busy
        // timeout lasts.
        let writer = Connection::open(&path).unwrap();
        writer
            .execute_batch("BEGIN EXCLUSIVE; INSERT INTO t VALUES (3);")
            .unwrap();
        let calls = Cell::new(0);
        let rows = read_foreign(&path, "test database", |conn| {
            calls.set(calls.get() + 1);
            count(conn)
        })
        .unwrap();
        // The copy has what was committed.
        assert_eq!((rows, calls.get()), (2, 2));
        drop(writer);
    }

    #[test]
    fn a_locked_database_above_the_size_cap_is_not_copied() {
        let (_tmp, path) = database("(1), (2)");
        let writer = Connection::open(&path).unwrap();
        writer
            .execute_batch("BEGIN EXCLUSIVE; INSERT INTO t VALUES (3);")
            .unwrap();
        let calls = Cell::new(0);
        let err = read_with(&path, "test database", 100, &|_| Ok(()), &|conn| {
            calls.set(calls.get() + 1);
            count(conn).map_err(Failure::Sql)
        })
        .unwrap_err();
        assert_eq!(calls.get(), 1);
        assert!(err.to_string().contains("too large"), "{err}");
        drop(writer);
    }

    #[test]
    fn a_copy_keeps_uncheckpointed_wal_changes() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("w.db");
        let writer = Connection::open(&path).unwrap();
        writer
            .execute_batch(
                "PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0; \
                 CREATE TABLE t(x); INSERT INTO t VALUES (1), (2), (3);",
            )
            .unwrap();
        // The writer stays open, so the rows live only in the -wal file.
        let rows = read_copy(&path, &|_| Ok(()), &|conn| {
            count(conn).map_err(Failure::Sql)
        });
        assert_eq!(rows.unwrap(), 3);
        drop(writer);
    }

    #[test]
    fn copy_helps_only_with_lock_and_open_errors() {
        let sqlite =
            |code: i32| rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(code), None);
        for code in [
            rusqlite::ffi::SQLITE_BUSY,
            rusqlite::ffi::SQLITE_LOCKED,
            rusqlite::ffi::SQLITE_CANTOPEN,
            rusqlite::ffi::SQLITE_READONLY,
        ] {
            assert!(copy_helps(&sqlite(code)), "{code}");
        }
        for code in [
            rusqlite::ffi::SQLITE_ERROR,
            rusqlite::ffi::SQLITE_CORRUPT,
            rusqlite::ffi::SQLITE_NOTADB,
            rusqlite::ffi::SQLITE_INTERRUPT,
        ] {
            assert!(!copy_helps(&sqlite(code)), "{code}");
        }
        assert!(!copy_helps(&rusqlite::Error::InvalidQuery));
        assert!(!copy_helps(&rusqlite::Error::QueryReturnedNoRows));
    }

    #[test]
    fn query_rows_answers_json_values_and_binds_text_parameters() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("q.db");
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(
            "CREATE TABLE t(id INTEGER, name TEXT, score REAL, data BLOB, note TEXT);
             INSERT INTO t VALUES (1, 'one', 1.5, x'0aff', NULL), (2, 'two', 2.0, NULL, 'n');",
        )
        .unwrap();
        drop(conn);
        let all = query_rows(&path, "test", "SELECT * FROM t ORDER BY id", &[], later()).unwrap();
        assert_eq!(all.columns, ["id", "name", "score", "data", "note"]);
        assert_eq!(all.rows[0][0], 1);
        assert_eq!(all.rows[0][1], "one");
        assert_eq!(all.rows[0][2], 1.5);
        assert_eq!(all.rows[0][3], serde_json::json!({ "blob": "0aff" }));
        assert!(all.rows[0][4].is_null());
        let one = query_rows(
            &path,
            "test",
            "SELECT name FROM t WHERE name = ?",
            &["two".to_string()],
            later(),
        )
        .unwrap();
        assert_eq!(one.rows, vec![vec![serde_json::json!("two")]]);
    }

    #[test]
    fn query_rows_refuses_statements_that_write() {
        let (_tmp, path) = database("(1)");
        for sql in [
            "DELETE FROM t",
            "INSERT INTO t VALUES (2)",
            "DROP TABLE t",
            "CREATE TABLE u(y)",
            "ATTACH DATABASE 'x.db' AS other",
            "PRAGMA journal_mode = DELETE",
        ] {
            assert!(
                query_rows(&path, "test", sql, &[], later()).is_err(),
                "{sql}"
            );
        }
        // Nothing changed.
        let rows = query_rows(&path, "test", "SELECT count(*) FROM t", &[], later()).unwrap();
        assert_eq!(rows.rows[0][0], 1);
    }

    #[test]
    fn query_rows_stops_at_the_deadline() {
        let (_tmp, path) = database("(1)");
        let started = Instant::now();
        let endless = "WITH RECURSIVE c(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM c) \
                       SELECT count(*) FROM c";
        let err = query_rows(
            &path,
            "test",
            endless,
            &[],
            Instant::now() + Duration::from_millis(200),
        )
        .unwrap_err();
        assert!(err.to_string().contains("in time"), "{err}");
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn query_rows_caps_values_and_answers() {
        let (_tmp, path) = database("(1)");
        // One value larger than the cap.
        let err =
            query_rows(&path, "test", "SELECT randomblob(1000000000)", &[], later()).unwrap_err();
        assert!(err.to_string().contains("larger than 16 MB"), "{err}");
        // Many values that add up to more than the cap (20,000 × 2,000 hex characters).
        let many = "WITH RECURSIVE c(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM c LIMIT 20000) \
                    SELECT randomblob(1000) FROM c";
        let err = query_rows(&path, "test", many, &[], later()).unwrap_err();
        assert!(err.to_string().contains("larger than 16 MB"), "{err}");
        // Just below it is fine.
        let fits = "WITH RECURSIVE c(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM c LIMIT 1000) \
                    SELECT randomblob(1000) FROM c";
        assert_eq!(
            query_rows(&path, "test", fits, &[], later())
                .unwrap()
                .rows
                .len(),
            1000
        );
    }
}
