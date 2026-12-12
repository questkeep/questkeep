//! Playtime from GOG Galaxy's local database (Windows).
//!
//! Galaxy 2 keeps `%ProgramData%\GOG.com\Galaxy\storage\galaxy-2.0.db` (SQLite, WAL), with
//! `GameTimes(userId, releaseKey, minutesInGame)` and `LastPlayedDates(userId, gameReleaseKey,
//! lastPlayedDate 'YYYY-MM-DD HH:MM:SS')`. Release keys are `<platform>_<id>`; GOG games are
//! `gog_<product id>` (the others are games Galaxy tracks for other stores and are ignored).
//! Checked on the maintainer's PC on 2026-10-25 (one user, 160 `gog_` rows). This replaces GOG's
//! profile stats endpoint, which refuses the Galaxy sign-in token.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use chrono::{DateTime, NaiveDateTime, Utc};
use rusqlite::{Connection, MAIN_DB};

use questkeep_store_api::ProviderError;
use questkeep_store_api::sqlite::read_foreign;

/// Playtime of one game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Playtime {
    pub seconds: u64,
    pub last_played: Option<DateTime<Utc>>,
}

/// Where Galaxy keeps its database on this machine, when it exists.
#[cfg(windows)]
pub fn default_path() -> Option<PathBuf> {
    let program_data = std::env::var_os("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
    let path = program_data.join(r"GOG.com\Galaxy\storage\galaxy-2.0.db");
    path.is_file().then_some(path)
}

#[cfg(not(windows))]
pub fn default_path() -> Option<PathBuf> {
    None
}

/// The product id of a GOG release key (`gog_1423049311`).
fn gog_id(release_key: &str) -> Option<&str> {
    let id = release_key.strip_prefix("gog_")?;
    (!id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())).then_some(id)
}

/// Galaxy's dates carry no zone; they are read as UTC (not verified: at worst the last played
/// time is off by the UTC offset).
fn parse_date(text: &str) -> Option<DateTime<Utc>> {
    NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S")
        .ok()
        .map(|d| d.and_utc())
}

type Rows = (Vec<(String, i64)>, Vec<(String, String)>);

fn read_rows(conn: &Connection) -> rusqlite::Result<Rows> {
    let mut times = conn.prepare(
        "SELECT releaseKey, minutesInGame FROM GameTimes WHERE releaseKey LIKE 'gog\\_%' ESCAPE '\\'",
    )?;
    let times = times
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut dates = conn.prepare(
        "SELECT gameReleaseKey, lastPlayedDate FROM LastPlayedDates \
         WHERE gameReleaseKey LIKE 'gog\\_%' ESCAPE '\\'",
    )?;
    let dates = dates
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok((times, dates))
}

/// Playtime and last played date per GOG product id. Several Galaxy users on one PC: the largest
/// time and the latest date win.
pub fn read_playtime(path: &Path) -> Result<HashMap<String, Playtime>, ProviderError> {
    let (times, dates) = read_foreign(path, "GOG Galaxy database", read_rows)?;
    let mut out: HashMap<String, Playtime> = HashMap::new();
    for (key, minutes) in times {
        let Some(id) = gog_id(&key) else { continue };
        let seconds = u64::try_from(minutes).unwrap_or(0).saturating_mul(60);
        let entry = out.entry(id.to_string()).or_insert(Playtime {
            seconds: 0,
            last_played: None,
        });
        entry.seconds = entry.seconds.max(seconds);
    }
    for (key, date) in dates {
        let (Some(id), Some(date)) = (gog_id(&key), parse_date(&date)) else {
            continue;
        };
        let entry = out.entry(id.to_string()).or_insert(Playtime {
            seconds: 0,
            last_played: None,
        });
        entry.last_played = entry.last_played.max(Some(date));
    }
    Ok(out)
}

fn read_tag_rows(conn: &Connection) -> rusqlite::Result<Vec<(String, String)>> {
    let mut stmt = conn.prepare(
        "SELECT releaseKey, tag FROM UserReleaseTags \
         WHERE releaseKey LIKE 'gog\\_%' ESCAPE '\\' ORDER BY rowid",
    )?;
    stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect()
}

/// The user's Galaxy tags (`UserReleaseTags(userId, releaseKey, tag)`) per GOG product id: trimmed,
/// non-empty, one entry per name. Tags of several Galaxy users on one PC are merged. Checked on
/// the maintainer's PC on 2026-10-25 (13 tags such as "20 Casual" and "VR Games").
pub fn read_tags(path: &Path) -> Result<HashMap<String, Vec<String>>, ProviderError> {
    let rows = read_foreign(path, "GOG Galaxy database", read_tag_rows)?;
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    for (key, tag) in rows {
        let tag = tag.trim();
        let Some(id) = gog_id(&key) else { continue };
        if tag.is_empty() {
            continue;
        }
        let tags = out.entry(id.to_string()).or_default();
        if !tags.iter().any(|t| t == tag) {
            tags.push(tag.to_string());
        }
    }
    Ok(out)
}

/// Writes the user's tags into Galaxy's database: for every game in `desired` (GOG product id ->
/// tag names) the tags Galaxy has are made equal to the names, for the Galaxy user that has tags
/// (the one with the most, when several). The database must not be in use by Galaxy (the caller
/// checks). Every change runs in one transaction; when there was one, `<name>.questkeep-backup`
/// then holds the database as it was before (replacing the backup of an earlier write, see
/// [`restore_backup`]). Returns whether anything changed.
pub fn write_tags(
    path: &Path,
    desired: &HashMap<String, Vec<String>>,
) -> Result<bool, ProviderError> {
    let io = |e: rusqlite::Error| {
        ProviderError::Parse(format!(
            "could not write the GOG Galaxy database {}: {e}",
            path.display()
        ))
    };
    let mut conn = Connection::open(path).map_err(io)?;
    let user: Option<i64> = conn
        .query_row(
            "SELECT userId FROM UserReleaseTags GROUP BY userId ORDER BY COUNT(*) DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .ok();
    let user = match user {
        Some(user) => user,
        // No tags yet: the user is the one who has played games.
        None => conn
            .query_row("SELECT userId FROM GameTimes LIMIT 1", [], |r| r.get(0))
            .map_err(|_| ProviderError::Parse("GOG Galaxy has no user to write tags for".into()))?,
    };
    // Taken before any change, through SQLite (so pages still in Galaxy's WAL file are in it),
    // and only put in place of the old backup once the change is committed.
    let backup = backup_path(path);
    let staging = with_suffix(&backup, "-new");
    conn.backup(MAIN_DB, &staging, None::<fn(rusqlite::backup::Progress)>)
        .map_err(io)?;
    let written = change_tags(&mut conn, user, desired).map_err(io);
    let renamed = match written {
        Ok(true) => std::fs::rename(&staging, &backup).map_err(|source| ProviderError::Io {
            path: backup.display().to_string(),
            source,
        }),
        _ => std::fs::remove_file(&staging).map_err(|source| ProviderError::Io {
            path: staging.display().to_string(),
            source,
        }),
    };
    let changed = written?;
    renamed?;
    Ok(changed)
}

/// Puts the backup of the last [`write_tags`] that changed something back into Galaxy's
/// database (through SQLite, so a WAL file left next to it can't mix with it); the backup is
/// kept. Galaxy must not be running; the caller checks.
pub fn restore_backup(path: &Path) -> Result<(), ProviderError> {
    let backup = backup_path(path);
    if !backup.is_file() {
        return Err(ProviderError::Parse(
            "there is no backup of GOG Galaxy's tags to restore".into(),
        ));
    }
    let io = |e: rusqlite::Error| {
        ProviderError::Parse(format!(
            "could not restore the GOG Galaxy database {}: {e}",
            path.display()
        ))
    };
    let mut conn = Connection::open(path).map_err(io)?;
    conn.restore(MAIN_DB, &backup, None::<fn(rusqlite::backup::Progress)>)
        .map_err(io)
}

/// Where [`write_tags`] keeps the database as it was before its last change.
pub fn backup_path(path: &Path) -> PathBuf {
    with_suffix(path, ".questkeep-backup")
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// Makes the tags of `user` equal to `desired`, in one transaction; whether anything changed.
fn change_tags(
    conn: &mut Connection,
    user: i64,
    desired: &HashMap<String, Vec<String>>,
) -> rusqlite::Result<bool> {
    let tx = conn.transaction()?;
    let mut changed = false;
    let mut ids: Vec<&String> = desired.keys().collect();
    ids.sort();
    for id in ids {
        let key = format!("gog_{id}");
        let wanted: Vec<&str> = desired[id]
            .iter()
            .map(|n| n.trim())
            .filter(|n| !n.is_empty())
            .collect();
        let have: Vec<String> = {
            let mut stmt = tx
                .prepare("SELECT tag FROM UserReleaseTags WHERE userId = ?1 AND releaseKey = ?2")?;
            stmt.query_map(rusqlite::params![user, key], |r| r.get::<_, String>(0))?
                .collect::<rusqlite::Result<_>>()?
        };
        for tag in &have {
            if !wanted.contains(&tag.trim()) {
                tx.execute(
                    "DELETE FROM UserReleaseTags WHERE userId = ?1 AND releaseKey = ?2 AND tag = ?3",
                    rusqlite::params![user, key, tag],
                )?;
                changed = true;
            }
        }
        for tag in wanted {
            if !have.iter().any(|h| h.trim() == tag) {
                tx.execute(
                    "INSERT INTO UserReleaseTags (userId, releaseKey, tag) VALUES (?1, ?2, ?3)",
                    rusqlite::params![user, key, tag],
                )?;
                changed = true;
            }
        }
    }
    if changed {
        tx.commit()?;
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A database with the real table shapes (constraints left out).
    fn galaxy_db(dir: &Path) -> PathBuf {
        let path = dir.join("galaxy-2.0.db");
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(
            "CREATE TABLE GameTimes(userId INT64, releaseKey TEXT, minutesInGame INTEGER);
             CREATE TABLE LastPlayedDates(userId INT64, gameReleaseKey TEXT, lastPlayedDate TEXT);
             INSERT INTO GameTimes VALUES
               (49605623428909463, 'gog_1423049311', 13036),
               (2, 'gog_1423049311', 10),
               (49605623428909463, 'steam_252950', 81064),
               (49605623428909463, 'gog_1207658924', 0),
               (49605623428909463, 'gog_x', 5);
             INSERT INTO LastPlayedDates VALUES
               (49605623428909463, 'gog_1423049311', '2026-03-06 17:22:46'),
               (49605623428909463, 'gog_1456460669', '2025-12-30 09:51:38'),
               (49605623428909463, 'gog_1207658930', 'garbage'),
               (49605623428909463, 'xboxone_2030093255', '2026-01-03 11:29:23');",
        )
        .unwrap();
        path
    }

    #[test]
    fn reads_gog_rows_only() {
        let tmp = tempfile::tempdir().unwrap();
        let times = read_playtime(&galaxy_db(tmp.path())).unwrap();
        let cyberpunk = times["1423049311"];
        assert_eq!(cyberpunk.seconds, 13036 * 60, "largest user wins");
        assert_eq!(
            cyberpunk.last_played.map(|d| d.to_rfc3339()).as_deref(),
            Some("2026-03-06T17:22:46+00:00")
        );
        assert_eq!(times["1207658924"].seconds, 0);
        assert_eq!(times["1456460669"].seconds, 0, "date without time");
        assert!(times["1456460669"].last_played.is_some());
        assert!(!times.contains_key("252950") && !times.contains_key("x"));
        assert!(!times.contains_key("1207658930"), "unreadable date only");
        assert!(read_playtime(&tmp.path().join("missing.db")).is_err());
    }

    #[test]
    fn reads_gog_tags_only() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("galaxy-2.0.db");
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(
            "CREATE TABLE UserReleaseTags(userId INT64, releaseKey TEXT, tag TEXT);
             INSERT INTO UserReleaseTags VALUES
               (1, 'gog_1207658924', '20 Casual'),
               (2, 'gog_1207658924', '20 Casual'),
               (1, 'gog_1207658924', ' VR Games '),
               (1, 'steam_252950', 'Steam tag'),
               (1, 'gog_x', 'Bad id'),
               (1, 'gog_1423049311', '  ');",
        )
        .unwrap();
        drop(conn);
        let tags = read_tags(&path).unwrap();
        assert_eq!(tags["1207658924"], vec!["20 Casual", "VR Games"]);
        assert_eq!(tags.len(), 1);
        assert!(read_tags(&tmp.path().join("missing.db")).is_err());
        // A database without the table (older Galaxy) is an error, not an empty set.
        let old = tmp.path().join("old.db");
        Connection::open(&old)
            .unwrap()
            .execute_batch("CREATE TABLE GameTimes(x);")
            .unwrap();
        assert!(read_tags(&old).is_err());
    }

    #[test]
    fn writes_tags_with_a_backup() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("galaxy-2.0.db");
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(
            "CREATE TABLE UserReleaseTags(userId INT64, releaseKey TEXT, tag TEXT);
             INSERT INTO UserReleaseTags VALUES
               (1, 'gog_10', 'Old'), (1, 'gog_10', 'Keep'), (1, 'gog_20', 'Other'),
               (1, 'steam_5', 'Steam tag');",
        )
        .unwrap();
        drop(conn);
        let desired: HashMap<String, Vec<String>> = [
            (
                "10".to_string(),
                vec!["Keep".to_string(), "New".to_string()],
            ),
            ("30".to_string(), vec!["Fresh".to_string()]),
        ]
        .into();
        assert!(write_tags(&path, &desired).unwrap());
        let tags = read_tags(&path).unwrap();
        assert_eq!(tags["10"], vec!["Keep", "New"]);
        assert_eq!(
            tags["20"],
            vec!["Other"],
            "games not in the map are left alone"
        );
        assert_eq!(tags["30"], vec!["Fresh"]);
        let conn = Connection::open(&path).unwrap();
        let steam: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM UserReleaseTags WHERE releaseKey = 'steam_5'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(steam, 1);
        drop(conn);
        let backup = backup_path(&path);
        let before = read_tags(&backup).unwrap();
        assert_eq!(
            before["10"],
            vec!["Old", "Keep"],
            "the database before the change"
        );
        assert!(
            !write_tags(&path, &desired).unwrap(),
            "nothing left to change"
        );
        assert_eq!(
            read_tags(&backup).unwrap(),
            before,
            "kept when nothing changed"
        );
        assert!(!with_suffix(&backup, "-new").exists());

        // The next change replaces the backup with the database as the first change left it.
        let more: HashMap<String, Vec<String>> = [("20".to_string(), vec![])].into();
        assert!(write_tags(&path, &more).unwrap());
        assert_eq!(read_tags(&backup).unwrap(), tags);
        assert!(!read_tags(&path).unwrap().contains_key("20"));

        // Restoring brings back the database before the last change; the backup stays.
        restore_backup(&path).unwrap();
        assert_eq!(read_tags(&path).unwrap(), tags);
        assert!(backup.is_file());
    }

    #[test]
    fn restoring_without_a_backup_fails() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("galaxy-2.0.db");
        Connection::open(&path).unwrap();
        assert!(restore_backup(&path).is_err());
    }

    /// Read-only look at this machine: `cargo test -p questkeep-core galaxy_db -- --ignored --nocapture`.
    #[test]
    #[ignore]
    #[allow(clippy::print_stdout)]
    fn live_galaxy_db() {
        let Some(path) = default_path() else {
            println!("no Galaxy database");
            return;
        };
        let times = read_playtime(&path).unwrap();
        println!("{} GOG games", times.len());
        let mut top: Vec<_> = times.iter().collect();
        top.sort_by_key(|(_, t)| std::cmp::Reverse(t.seconds));
        for (id, t) in top.into_iter().take(5) {
            println!("{id}: {} min, last {:?}", t.seconds / 60, t.last_played);
        }
    }
}
