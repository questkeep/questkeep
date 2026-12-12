//! The user's Steam collections, as categories.
//!
//! Current Steam keeps them in `userdata/<accountid>/config/cloudstorage/cloud-storage-namespace-1.json`:
//! an array of `[key, {key, timestamp, value, is_deleted?, ...}]`. Entries keyed
//! `user-collections.<id>` carry a JSON string `{"id","name","added":[appids],"removed":[...]}`;
//! dynamic collections have a `filterSpec` instead of fixed members and are skipped, as are the
//! built-in `favorite` and `hidden` collections. Confirmed on a real install (2026-10-25).
//! Older Steam kept tags in `userdata/<accountid>/7/remote/sharedconfig.vdf` under
//! `UserRoamingConfigStore/Software/Valve/Steam/apps/<appid>/tags/{"0": "name", ...}`; that is the
//! fallback when the JSON file doesn't exist (format from documentation, not seen on real data).

// Logic derived from Playnite (MIT), see THIRD_PARTY_NOTICES.md

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::local;
use super::vdf;

type Categories = HashMap<String, Vec<String>>;

fn add(map: &mut Categories, app_id: &str, name: &str) {
    let name = name.trim();
    let app_id = app_id.trim();
    if name.is_empty() || app_id.is_empty() {
        return;
    }
    let list = map.entry(app_id.to_string()).or_default();
    if !list.iter().any(|n| n == name) {
        list.push(name.to_string());
    }
}

/// Members and name of one static `user-collections.*` entry, if it is one.
fn static_collection(entry: &Value) -> Option<(String, Vec<String>)> {
    let pair = entry.as_array()?;
    let key = pair.first()?.as_str()?;
    let meta = pair.get(1)?;
    let id = key.strip_prefix("user-collections.")?;
    if id == "favorite" || id == "hidden" {
        return None;
    }
    if meta.get("is_deleted").and_then(Value::as_bool) == Some(true) {
        return None;
    }
    let collection: Value = serde_json::from_str(meta.get("value")?.as_str()?).ok()?;
    if collection.get("filterSpec").is_some_and(|f| !f.is_null()) {
        return None;
    }
    let name = collection.get("name")?.as_str()?.to_string();
    let ids = |field: &str| -> Vec<String> {
        collection
            .get(field)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|app| match app {
                Value::Number(n) => Some(n.to_string()),
                Value::String(s) => Some(s.clone()),
                _ => None,
            })
            .collect()
    };
    // Members are the apps added and not removed again.
    let removed = ids("removed");
    let apps = ids("added")
        .into_iter()
        .filter(|app| !removed.contains(app))
        .collect();
    Some((name, apps))
}

/// App id -> collection names from a `cloud-storage-namespace-1.json` document; `None` when the
/// text is not the expected array.
pub fn parse_cloud_storage(text: &str) -> Option<Categories> {
    let doc: Value = serde_json::from_str(text).ok()?;
    let mut map = Categories::new();
    for entry in doc.as_array()? {
        if let Some((name, apps)) = static_collection(entry) {
            for app in apps {
                add(&mut map, &app, &name);
            }
        }
    }
    Some(map)
}

/// App id -> tag names from a `sharedconfig.vdf` document.
pub fn parse_shared_config(text: &str) -> Option<Categories> {
    let (_, doc) = vdf::parse(text).ok()?;
    // The parser returns the contents of the root object (`UserRoamingConfigStore`).
    let apps = ["Software", "Valve", "Steam", "apps"]
        .iter()
        .try_fold(&doc, |node, key| node.get(key));
    let mut map = Categories::new();
    let Some(apps) = apps else { return Some(map) };
    for (app_id, app) in apps.entries() {
        let Some(tags) = app.get("tags") else {
            continue;
        };
        for (_, tag) in tags.entries() {
            if let Some(name) = tag.as_str() {
                add(&mut map, app_id, name);
            }
        }
    }
    Some(map)
}

/// The `userdata/<accountid>` folders to read: the most recent login's when it exists, else all.
fn user_dirs(root: &Path) -> Vec<PathBuf> {
    let userdata = root.join("userdata");
    if let Some(account) = local::most_recent_steam_id(root).and_then(|id| local::account_id(&id)) {
        let dir = userdata.join(account.to_string());
        if dir.is_dir() {
            return vec![dir];
        }
    }
    let Ok(read) = std::fs::read_dir(&userdata) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = read
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_dir()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        })
        .collect();
    dirs.sort();
    dirs
}

fn read_parsed(path: &Path, parse: fn(&str) -> Option<Categories>) -> Option<Categories> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) => {
            tracing::warn!("could not read {}: {e}", path.display());
            return None;
        }
    };
    let parsed = parse(&String::from_utf8_lossy(&bytes));
    if parsed.is_none() {
        tracing::warn!("could not parse {}", path.display());
    }
    parsed
}

/// Categories of one Steam root, merged over the selected users. `None` when no readable
/// collection or tag file exists.
pub fn read_root(root: &Path) -> Option<Categories> {
    let mut merged: Option<Categories> = None;
    for dir in user_dirs(root) {
        let json = dir
            .join("config")
            .join("cloudstorage")
            .join("cloud-storage-namespace-1.json");
        let shared = dir.join("7").join("remote").join("sharedconfig.vdf");
        let parsed = if json.is_file() {
            read_parsed(&json, parse_cloud_storage)
        } else if shared.is_file() {
            read_parsed(&shared, parse_shared_config)
        } else {
            None
        };
        let Some(parsed) = parsed else { continue };
        let target = merged.get_or_insert_with(Categories::new);
        for (app, names) in parsed {
            for name in names {
                add(target, &app, &name);
            }
        }
    }
    merged
}

/// The app id as Steam's own lists write it: a number when it is one.
fn app_value(app: &str) -> Value {
    app.parse::<u64>()
        .map_or_else(|_| Value::String(app.to_string()), Value::from)
}

/// The ids of the list `field` of a collection, as text.
fn id_list(collection: &Value, field: &str) -> Vec<String> {
    collection
        .get(field)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|app| match app {
            Value::Number(n) => Some(n.to_string()),
            Value::String(s) => Some(s.clone()),
            _ => None,
        })
        .collect()
}

/// A stable id for a collection Questkeep creates (`uc-` and twelve hex digits of the name).
fn new_collection_id(name: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in name.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("uc-{:012x}", hash & 0xffff_ffff_ffff)
}

/// `desired` (app id -> collection names, an entry for every game to set) applied to the text of a
/// `cloud-storage-namespace-1.json`: static collections gain or lose the apps, collections that
/// are missing are created, each changed entry gets the timestamp `now` (Steam syncs the newer
/// one). Dynamic collections, `favorite`, `hidden` and deleted entries are never changed. `None`
/// when nothing changes or the text is not the expected array.
pub fn apply_to_cloud_storage(text: &str, desired: &Categories, now: u64) -> Option<String> {
    let mut doc: Value = serde_json::from_str(text).ok()?;
    let entries = doc.as_array_mut()?;
    let mut changed = false;
    // Names of every live collection, so a new one never duplicates a name Steam already has.
    let mut taken: Vec<String> = Vec::new();
    let mut version: u64 = 0;
    for entry in entries.iter() {
        let meta = entry.get(1);
        if let Some(v) = meta
            .and_then(|m| m.get("version"))
            .and_then(Value::as_str)
            .and_then(|v| v.parse::<u64>().ok())
        {
            version = version.max(v);
        }
        let key = entry.get(0).and_then(Value::as_str).unwrap_or_default();
        if key.starts_with("user-collections.")
            && meta
                .and_then(|m| m.get("is_deleted"))
                .and_then(Value::as_bool)
                != Some(true)
            && let Some(name) = meta
                .and_then(|m| m.get("value"))
                .and_then(Value::as_str)
                .and_then(|v| serde_json::from_str::<Value>(v).ok())
                .and_then(|c| {
                    c.get("name")
                        .and_then(Value::as_str)
                        .map(|n| n.trim().to_string())
                })
        {
            taken.push(name);
        }
    }
    for entry in entries.iter_mut() {
        let Some((name, members)) = static_collection(entry) else {
            continue;
        };
        let Some(meta) = entry.get_mut(1) else {
            continue;
        };
        let Some(mut collection) = meta
            .get("value")
            .and_then(Value::as_str)
            .and_then(|v| serde_json::from_str::<Value>(v).ok())
        else {
            continue;
        };
        let name = name.trim().to_string();
        let mut added = id_list(&collection, "added");
        let mut removed = id_list(&collection, "removed");
        let mut touched = false;
        for (app, names) in desired {
            let wanted = names.iter().any(|n| n.trim() == name);
            let member = members.contains(app);
            if wanted && !member {
                if !added.contains(app) {
                    added.push(app.clone());
                }
                removed.retain(|r| r != app);
                touched = true;
            } else if !wanted && member {
                added.retain(|a| a != app);
                touched = true;
            }
        }
        if touched {
            collection["added"] = added.iter().map(|a| app_value(a)).collect();
            collection["removed"] = removed.iter().map(|a| app_value(a)).collect();
            meta["value"] = Value::String(collection.to_string());
            meta["timestamp"] = Value::from(now);
            changed = true;
        }
    }
    // Categories Steam does not have yet.
    let mut fresh: Vec<(String, Vec<String>)> = Vec::new();
    let mut apps: Vec<&String> = desired.keys().collect();
    apps.sort();
    for app in apps {
        for name in &desired[app] {
            let name = name.trim();
            if name.is_empty() || taken.iter().any(|t| t == name) {
                continue;
            }
            match fresh.iter_mut().find(|(n, _)| n == name) {
                Some((_, list)) => list.push(app.clone()),
                None => fresh.push((name.to_string(), vec![app.clone()])),
            }
        }
    }
    for (name, list) in fresh {
        version += 1;
        let id = new_collection_id(&name);
        let key = format!("user-collections.{id}");
        let value = serde_json::json!({
            "id": id,
            "name": name,
            "added": list.iter().map(|a| app_value(a)).collect::<Vec<_>>(),
            "removed": Vec::<Value>::new(),
        });
        entries.push(serde_json::json!([
            key,
            {"key": key, "timestamp": now, "value": value.to_string(), "version": version.to_string()}
        ]));
        changed = true;
    }
    changed.then(|| doc.to_string())
}

/// Writes `desired` into the `cloud-storage-namespace-1.json` of the same user [`read_root`]
/// reads. Steam must not be running (it keeps the file and writes it back); the caller checks.
/// The old file is copied to `<name>.questkeep-backup` first (replacing the backup of an earlier
/// write, so it holds the file as it was before the last change), the new one is written to a
/// temporary file and renamed over it. `Ok(false)` when nothing had to change or there is no such
/// file (old Steam's tags are not written); the backup is left alone then.
pub fn write_root(root: &Path, desired: &Categories, now: u64) -> std::io::Result<bool> {
    let Some(path) = cloud_file(root) else {
        return Ok(false);
    };
    let text = std::fs::read_to_string(&path)?;
    let Some(updated) = apply_to_cloud_storage(&text, desired, now) else {
        return Ok(false);
    };
    replace_file(&backup_of(&path), text.as_bytes())?;
    replace_file(&path, updated.as_bytes())?;
    Ok(true)
}

/// Whether there is a file [`write_root`] could change.
pub fn can_write_root(root: &Path) -> bool {
    cloud_file(root).is_some()
}

/// The backup [`write_root`] left of the file it would change, when there is one.
pub fn backup_root(root: &Path) -> Option<PathBuf> {
    cloud_file(root)
        .map(|path| backup_of(&path))
        .filter(|backup| backup.is_file())
}

/// Puts the backup of the last [`write_root`] back in place of the file; the backup is kept.
/// `Ok(false)` when there is none. Steam must not be running; the caller checks.
pub fn restore_root(root: &Path) -> std::io::Result<bool> {
    let Some(path) = cloud_file(root) else {
        return Ok(false);
    };
    let backup = backup_of(&path);
    if !backup.is_file() {
        return Ok(false);
    }
    let saved = std::fs::read(&backup)?;
    replace_file(&path, &saved)?;
    Ok(true)
}

/// The collections file of the first user that has one.
fn cloud_file(root: &Path) -> Option<PathBuf> {
    user_dirs(root)
        .into_iter()
        .map(|d| {
            d.join("config")
                .join("cloudstorage")
                .join("cloud-storage-namespace-1.json")
        })
        .find(|path| path.is_file())
}

fn backup_of(path: &Path) -> PathBuf {
    path.with_extension("json.questkeep-backup")
}

/// Writes `bytes` to `<target>.questkeep-new`, then renames it over `target`, so `target` is
/// never half written.
fn replace_file(target: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut staging = target.as_os_str().to_owned();
    staging.push(".questkeep-new");
    let staging = PathBuf::from(staging);
    std::fs::write(&staging, bytes)?;
    std::fs::rename(&staging, target)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collection(id: &str, body: &str) -> String {
        let value = body.replace('"', "\\\"");
        format!(
            r#"["user-collections.{id}", {{"key":"user-collections.{id}","timestamp":1,"value":"{value}","version":"1"}}]"#
        )
    }

    fn json_doc() -> String {
        let deleted = r#"["user-collections.gone", {"key":"user-collections.gone","timestamp":2,"is_deleted":true}]"#;
        let items = [
            collection(
                "uc-1",
                r#"{"id":"uc-1","name":" RPG ","added":[10,20,60],"removed":[60]}"#,
            ),
            collection(
                "from-tag-2",
                r#"{"id":"from-tag-2","name":"Done","added":[10],"removed":[]}"#,
            ),
            collection(
                "uc-dup",
                r#"{"id":"uc-dup","name":"RPG","added":[10],"removed":[]}"#,
            ),
            collection(
                "uc-dyn",
                r#"{"id":"uc-dyn","name":"Dynamic","added":[50],"removed":[],"filterSpec":{"nFormatVersion":2}}"#,
            ),
            collection(
                "favorite",
                r#"{"id":"favorite","name":"Favorites","added":[10],"removed":[]}"#,
            ),
            collection(
                "hidden",
                r#"{"id":"hidden","name":"Hidden","added":[30],"removed":[]}"#,
            ),
            collection(
                "uc-empty",
                r#"{"id":"uc-empty","name":"  ","added":[40],"removed":[]}"#,
            ),
            r#"["other.key", {"key":"other.key","value":"x"}]"#.to_string(),
            deleted.to_string(),
        ];
        format!("[{}]", items.join(","))
    }

    #[test]
    fn collections_from_cloud_storage() {
        let map = parse_cloud_storage(&json_doc()).unwrap();
        assert_eq!(map["10"], vec!["RPG", "Done"]);
        assert_eq!(map["20"], vec!["RPG"]);
        assert_eq!(map.len(), 2, "favorite, hidden, dynamic, deleted skipped");
        assert!(parse_cloud_storage("not json").is_none());
    }

    const SHARED: &str = r#""UserRoamingConfigStore" { "Software" { "Valve" { "Steam" { "apps" {
        "10" { "tags" { "0" "Co-op" "1" "Old Favs" } }
        "20" { "LastPlayed" "5" }
        "30" { "tags" { "0" "Co-op" "1" "Co-op" } }
    } } } } }"#;

    #[test]
    fn tags_from_shared_config() {
        let map = parse_shared_config(SHARED).unwrap();
        assert_eq!(map["10"], vec!["Co-op", "Old Favs"]);
        assert_eq!(map["30"], vec!["Co-op"]);
        assert!(!map.contains_key("20"));
    }

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn json_wins_over_shared_config_and_users_are_merged() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        assert!(read_root(root).is_none(), "no userdata");
        write(
            &root.join("userdata/111/config/cloudstorage/cloud-storage-namespace-1.json"),
            &json_doc(),
        );
        write(&root.join("userdata/111/7/remote/sharedconfig.vdf"), SHARED);
        write(&root.join("userdata/222/7/remote/sharedconfig.vdf"), SHARED);
        write(&root.join("userdata/notauser/x"), "");
        let map = read_root(root).unwrap();
        assert_eq!(map["10"], vec!["RPG", "Done", "Co-op", "Old Favs"]);
        assert_eq!(map["30"], vec!["Co-op"], "only from user 222's tags");
    }

    #[test]
    fn most_recent_user_is_preferred() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        // 76561197960265728 + 111
        write(
            &root.join("config/loginusers.vdf"),
            r#""users" { "76561197960265839" { "MostRecent" "1" "Timestamp" "5" } }"#,
        );
        write(&root.join("userdata/111/7/remote/sharedconfig.vdf"), SHARED);
        write(
            &root.join("userdata/222/config/cloudstorage/cloud-storage-namespace-1.json"),
            &json_doc(),
        );
        let map = read_root(root).unwrap();
        assert_eq!(map["10"], vec!["Co-op", "Old Favs"]);
    }

    #[test]
    fn broken_files_give_none() {
        let tmp = tempfile::tempdir().unwrap();
        write(
            &tmp.path()
                .join("userdata/1/config/cloudstorage/cloud-storage-namespace-1.json"),
            "{{{",
        );
        assert!(read_root(tmp.path()).is_none());
    }

    fn sorted(mut names: Vec<String>) -> Vec<String> {
        names.sort();
        names
    }

    #[test]
    fn written_categories_read_back_and_a_second_write_changes_nothing() {
        let desired: Categories = [
            (
                "10".to_string(),
                vec!["Done".to_string(), "Backlog".to_string()],
            ),
            ("20".to_string(), vec!["RPG".to_string()]),
            ("30".to_string(), vec![]),
            ("99".to_string(), vec!["RPG".to_string()]),
        ]
        .into();
        let updated = apply_to_cloud_storage(&json_doc(), &desired, 1234).unwrap();
        let map = parse_cloud_storage(&updated).unwrap();
        assert_eq!(
            sorted(map["10"].clone()),
            ["Backlog", "Done"],
            "RPG left, Backlog is new"
        );
        assert_eq!(map["20"], ["RPG"]);
        assert_eq!(map["99"], ["RPG"], "added to the existing collection");
        // What Steam keeps for itself stays: the dynamic collection, favorite and hidden.
        let doc: Value = serde_json::from_str(&updated).unwrap();
        let text = doc.to_string();
        assert!(text.contains("uc-dyn") && text.contains("filterSpec"));
        assert!(
            text.contains("user-collections.favorite") && text.contains("user-collections.hidden")
        );
        assert!(text.contains("\"timestamp\":1234"));
        assert!(
            apply_to_cloud_storage(&updated, &desired, 5000).is_none(),
            "nothing left to do"
        );
        assert!(apply_to_cloud_storage("not json", &desired, 1).is_none());
    }

    #[test]
    fn writing_a_root_backs_up_the_file_of_the_last_change_and_restores_it() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let file = root.join("userdata/111/config/cloudstorage/cloud-storage-namespace-1.json");
        assert!(!can_write_root(root));
        assert!(!restore_root(root).unwrap());
        write(&file, &json_doc());
        assert!(can_write_root(root));
        assert_eq!(backup_root(root), None);
        let desired: Categories = [("20".to_string(), vec![])].into();
        assert!(write_root(root, &desired, 7).unwrap());
        let backup = file.with_extension("json.questkeep-backup");
        assert_eq!(backup_root(root).as_deref(), Some(backup.as_path()));
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), json_doc());
        assert!(!read_root(root).unwrap().contains_key("20"));
        // A second change replaces the backup with the file as the first change left it.
        let after_first = std::fs::read_to_string(&file).unwrap();
        let more: Categories = [("10".to_string(), vec![])].into();
        assert!(write_root(root, &more, 8).unwrap());
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), after_first);
        // Nothing to change: the backup stays that of the last change.
        assert!(!write_root(root, &more, 9).unwrap());
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), after_first);
        // Restoring puts it back and keeps the backup.
        assert!(restore_root(root).unwrap());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), after_first);
        assert!(backup.is_file());
        assert!(!file.with_extension("json.questkeep-new").exists());
    }
}
