//! The machine code of compiled plugin stores, kept between runs.
//!
//! Compiling a component takes seconds, so its machine code is kept in
//! `<data>/plugin-compiled/<plugin id>/<file>.<sha256 of the wasm>.cwasm` and loaded from there
//! next time. Loading machine code means running it in the Questkeep process, so a copy is only
//! used when the sha256 of its bytes is the one Questkeep recorded when it wrote the copy
//! (`<data>/plugins/compiled.json`, written only by Questkeep, like `plugins.json`). Anything else
//! (a missing, changed, planted or stale copy) is compiled again and replaced.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use wasmtime::Engine;
use wasmtime::component::Component;

use crate::registry::sha256_hex;

/// The record's file name, in the plugins folder.
pub(crate) const RECORD_FILE: &str = "compiled.json";

/// One read-modify-write of the record at a time.
static RECORD_LOCK: Mutex<()> = Mutex::new(());

/// Where one plugin's compiled stores are kept.
#[derive(Debug, Clone)]
pub(crate) struct CompiledCache {
    /// `<data>/plugin-compiled/<plugin id>`.
    pub dir: PathBuf,
    /// `<data>/plugins/compiled.json`: the sha256 of every copy Questkeep wrote, by
    /// `<plugin id>/<file name>`.
    pub record: PathBuf,
    pub plugin_id: String,
}

impl CompiledCache {
    fn key(&self, name: &str) -> String {
        format!("{}/{name}", self.plugin_id)
    }
}

/// The component for `bytes` (the store file `file`): the kept machine code when its hash is the
/// recorded one, otherwise compiled now (and kept for next time).
pub(crate) fn compile(
    engine: &Engine,
    bytes: &[u8],
    file: &str,
    cache: &CompiledCache,
) -> wasmtime::Result<Component> {
    let name = format!("{file}.{}.cwasm", sha256_hex(bytes));
    let cached = cache.dir.join(&name);
    if let Ok(machine_code) = std::fs::read(&cached) {
        let recorded = read_record(&cache.record).remove(&cache.key(&name));
        if recorded.as_deref() == Some(sha256_hex(&machine_code).as_str()) {
            // SAFETY: the bytes are exactly what `Component::serialize` of this app wrote (their
            // sha256 is the one recorded when it wrote them, in a file only Questkeep writes),
            // for this very wasm (the file name holds its hash). `deserialize` itself refuses
            // output of another wasmtime version or engine configuration. Plugins cannot reach
            // this folder: no mount may lead into the data folder (see `mounts`).
            #[allow(unsafe_code)]
            match unsafe { Component::deserialize(engine, &machine_code) } {
                Ok(component) => return Ok(component),
                Err(err) => {
                    tracing::debug!(file, %err, "compiled plugin is out of date, compiling again");
                }
            }
        } else {
            tracing::warn!(
                plugin = %cache.plugin_id,
                file,
                "a compiled plugin file is not the one Questkeep wrote; compiling again"
            );
        }
    }
    let started = std::time::Instant::now();
    let component = Component::new(engine, bytes)?;
    let compiled_in = started.elapsed();
    if let Err(err) = store_compiled(&component, cache, file, &name) {
        tracing::warn!(file, %err, "could not keep the compiled plugin");
    }
    tracing::debug!(
        file,
        cranelift_ms = compiled_in.as_millis() as u64,
        store_ms = (started.elapsed() - compiled_in).as_millis() as u64,
        "compiled the plugin"
    );
    Ok(component)
}

/// Writes `name` into the cache folder (atomically), records its hash and removes the older
/// compiled copies of exactly `file` (`<file>.<64 hex digits>.cwasm`), and nothing else.
fn store_compiled(
    component: &Component,
    cache: &CompiledCache,
    file: &str,
    name: &str,
) -> std::io::Result<()> {
    std::fs::create_dir_all(&cache.dir)?;
    let machine_code = component.serialize().map_err(std::io::Error::other)?;
    let hash = sha256_hex(&machine_code);
    let temp = cache.dir.join(format!("{name}.tmp"));
    std::fs::write(&temp, &machine_code)?;
    std::fs::rename(&temp, cache.dir.join(name))?;
    let mut stale = Vec::new();
    for entry in std::fs::read_dir(&cache.dir)?.flatten() {
        let other = entry.file_name().to_string_lossy().into_owned();
        if other != name && compiled_source(&other) == Some(file) {
            let _ = std::fs::remove_file(entry.path());
            stale.push(cache.key(&other));
        }
    }
    update_record(&cache.record, |record| {
        for key in &stale {
            record.remove(key);
        }
        record.insert(cache.key(name), hash);
    })
}

/// The store file a compiled copy was made from: `Some("provider.wasm")` for
/// `provider.wasm.<64 lowercase hex digits>.cwasm`, `None` for any other name.
pub(crate) fn compiled_source(name: &str) -> Option<&str> {
    let (file, hash) = name.strip_suffix(".cwasm")?.rsplit_once('.')?;
    let is_hash = hash.len() == 64
        && hash
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    (is_hash && !file.is_empty()).then_some(file)
}

/// Forgets every recorded copy of `plugin_id` (its compiled folder was deleted).
pub(crate) fn forget(record: &Path, plugin_id: &str) -> std::io::Result<()> {
    let prefix = format!("{plugin_id}/");
    update_record(record, |entries| {
        entries.retain(|key, _| !key.starts_with(&prefix));
    })
}

fn read_record(record: &Path) -> BTreeMap<String, String> {
    std::fs::read_to_string(record)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn update_record(
    record: &Path,
    change: impl FnOnce(&mut BTreeMap<String, String>),
) -> std::io::Result<()> {
    let _lock = RECORD_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let mut entries = read_record(record);
    let before = entries.clone();
    change(&mut entries);
    if entries == before {
        return Ok(());
    }
    if let Some(dir) = record.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let text = serde_json::to_string_pretty(&entries).map_err(std::io::Error::other)?;
    let temp = record.with_extension("json.tmp");
    std::fs::write(&temp, text)?;
    std::fs::rename(&temp, record)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn only_exact_compiled_names_belong_to_a_file() {
        assert_eq!(
            compiled_source(&format!("provider.wasm.{HASH}.cwasm")),
            Some("provider.wasm")
        );
        assert_eq!(
            compiled_source(&format!("provider.wasm.x.wasm.{HASH}.cwasm")),
            Some("provider.wasm.x.wasm")
        );
        for other in [
            format!("provider.wasm.{HASH}.cwasm.tmp"),
            format!("provider.wasm.{}.cwasm", &HASH[1..]),
            format!("provider.wasm.{}.cwasm", HASH.to_uppercase()),
            format!(".{HASH}.cwasm"),
            "provider.wasm.cwasm".to_string(),
            "compiled.json".to_string(),
        ] {
            assert_eq!(compiled_source(&other), None, "{other}");
        }
    }

    fn engine() -> Engine {
        Engine::default()
    }

    /// The smallest component there is: no imports, no exports.
    const EMPTY_COMPONENT: &[u8] = &[0x00, 0x61, 0x73, 0x6d, 0x0d, 0x00, 0x01, 0x00];

    fn cache(root: &Path) -> CompiledCache {
        CompiledCache {
            dir: root.join("plugin-compiled/p"),
            record: root.join("plugins").join(RECORD_FILE),
            plugin_id: "p".into(),
        }
    }

    fn files(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_compiled_copy_is_recorded_and_older_copies_of_that_file_only_are_removed() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = cache(tmp.path());
        std::fs::create_dir_all(&cache.dir).unwrap();
        // An older copy of the same file, and copies of other files that share its prefix.
        let older = format!("a.wasm.{HASH}.cwasm");
        let longer = format!("a.wasm.b.wasm.{HASH}.cwasm");
        let unrelated = "a.wasm.notes.txt";
        for name in [&older, &longer, &unrelated.to_string()] {
            std::fs::write(cache.dir.join(name), "x").unwrap();
        }
        compile(&engine(), EMPTY_COMPONENT, "a.wasm", &cache).unwrap();
        let name = format!("a.wasm.{}.cwasm", sha256_hex(EMPTY_COMPONENT));
        assert_eq!(files(&cache.dir), {
            let mut expected = vec![name.clone(), longer.clone(), unrelated.to_string()];
            expected.sort();
            expected
        });
        let record = read_record(&cache.record);
        let written = std::fs::read(cache.dir.join(&name)).unwrap();
        assert_eq!(record.len(), 1);
        assert_eq!(record[&format!("p/{name}")], sha256_hex(&written));
    }

    #[test]
    fn a_copy_that_is_not_the_recorded_one_is_compiled_again() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = cache(tmp.path());
        let engine = engine();
        compile(&engine, EMPTY_COMPONENT, "a.wasm", &cache).unwrap();
        let name = format!("a.wasm.{}.cwasm", sha256_hex(EMPTY_COMPONENT));
        let path = cache.dir.join(&name);
        let good = std::fs::read(&path).unwrap();

        // The recorded copy loads as it is.
        let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
        compile(&engine, EMPTY_COMPONENT, "a.wasm", &cache).unwrap();
        assert_eq!(
            std::fs::metadata(&path).unwrap().modified().unwrap(),
            modified
        );

        // A changed copy (same name) is replaced by a fresh compile.
        let mut planted = good.clone();
        let last = planted.len() - 1;
        planted[last] ^= 0xff;
        std::fs::write(&path, &planted).unwrap();
        compile(&engine, EMPTY_COMPONENT, "a.wasm", &cache).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), good);

        // So is a copy without a record (planted before Questkeep ever wrote one).
        std::fs::remove_file(&cache.record).unwrap();
        std::fs::write(&path, &planted).unwrap();
        compile(&engine, EMPTY_COMPONENT, "a.wasm", &cache).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), good);
        assert!(read_record(&cache.record).contains_key(&format!("p/{name}")));

        forget(&cache.record, "p").unwrap();
        assert!(read_record(&cache.record).is_empty());
    }
}
