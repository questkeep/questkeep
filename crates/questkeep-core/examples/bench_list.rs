//! Measures what the library list sends to the UI on a large library: the full games
//! (`list_games`) against the list entries (`list_game_items`), all of them and a few changed
//! ones. Works on a copy of a demo library (see `demo_library`), multiplied with fake games that
//! get store metadata (a 1,200-character description, links, tags) and a cover file each.
//! Writes both lists as JSON (`games.json`, `items.json`) into the work dir for the UI harness.
//!
//! cargo run --release -p questkeep-core --example bench_list -- <demo data dir> <work dir>
//!
//! `<work dir>` must not exist; the demo library is only read.
#![allow(clippy::print_stdout)]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::Utc;
use questkeep_core::Library;
use questkeep_core::auth::MemoryTokenStore;
use questkeep_core::db::Database;
use questkeep_core::events::EventBus;
use questkeep_core::model::{GameLink, GameMetadata, GameQuery};
use questkeep_core::paths::DataPaths;
use questkeep_core::providers::ProviderRegistry;
use uuid::Uuid;

const FAKE: usize = 5_000;
const RUNS: usize = 10;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let usage = "usage: bench_list <demo dir> <work dir>";
    let demo: PathBuf = args.next().ok_or(usage)?.into();
    let work: PathBuf = args.next().ok_or(usage)?.into();
    if work.exists() {
        return Err("the work dir exists already".into());
    }
    let paths = DataPaths::new(work.join("data"));
    paths.ensure_dirs()?;
    let path = paths.absolute("library.sqlite");
    Database::open(&demo.join("library.sqlite"))?.copy_to(&path)?;
    let db = Arc::new(Database::open(&path)?);
    db.insert_many(&questkeep_core::seed::fake_games(FAKE), Utc::now())?;
    let lib = Library::with_database(
        paths.clone(),
        db.clone(),
        ProviderRegistry::default(),
        EventBus::new(),
        Arc::new(MemoryTokenStore::default()),
    );

    let fakes: Vec<Uuid> = db
        .list_games(&GameQuery::default())?
        .into_iter()
        .filter(|g| g.source == questkeep_core::seed::FAKE_SOURCE)
        .map(|g| g.id)
        .collect();
    std::fs::create_dir_all(paths.absolute("images/covers"))?;
    let now = Utc::now();
    let text = "A long store description, as stores write them. ".repeat(25);
    for (n, id) in fakes.iter().enumerate() {
        let meta = GameMetadata {
            description: Some(text.clone()),
            developers: vec![format!("Studio {}", n % 300)],
            publishers: vec![format!("Publisher {}", n % 80)],
            genres: vec!["Action".into(), format!("Genre {}", n % 20)],
            tags: (0..8).map(|t| format!("Tag {}", (n + t) % 120)).collect(),
            links: vec![
                GameLink::new("Store", format!("https://store.example.com/app/{n}")),
                GameLink::new("Wiki", format!("https://wiki.example.com/{n}")),
                GameLink::new("Forum", format!("https://forum.example.com/{n}")),
            ],
            ..GameMetadata::default()
        };
        db.set_source_metadata(*id, "steam", Some(&meta), now)?;
        lib.resolver().resolve(*id)?;
        let cover = format!("images/covers/{id}.jpg");
        std::fs::write(paths.absolute(&cover), b"jpg")?;
        db.set_cover_path(*id, Some(&cover))?;
    }
    let query = GameQuery::default();
    let games = lib.list_games(&query)?;
    let items = lib.list_game_items(&query, None)?;
    println!("library: {} entries in the all-games view", games.len());

    let games_json = serde_json::to_vec(&games)?;
    let items_json = serde_json::to_vec(&items)?;
    std::fs::write(work.join("games.json"), &games_json)?;
    std::fs::write(work.join("items.json"), &items_json)?;
    println!(
        "whole view: list_games {} KB, list_game_items {} KB",
        games_json.len() / 1024,
        items_json.len() / 1024
    );
    let full = time(|| Ok(serde_json::to_vec(&lib.list_games(&query)?)?.len()))?;
    let slim = time(|| Ok(serde_json::to_vec(&lib.list_game_items(&query, None)?)?.len()))?;
    println!(
        "whole view incl. JSON: list_games {} ms ({} file checks), list_game_items {} ms (none)",
        full.as_millis(),
        games.len() * 4,
        slim.as_millis()
    );
    let one = [fakes[FAKE / 2]];
    let changed =
        time(|| Ok(serde_json::to_vec(&lib.list_game_items(&query, Some(&one))?)?.len()))?;
    let one_json = serde_json::to_vec(&lib.list_game_items(&query, Some(&one))?)?;
    println!(
        "one changed game: list_game_items {} bytes in {} us",
        one_json.len(),
        changed.as_micros()
    );
    Ok(())
}

type Measured = Result<usize, Box<dyn std::error::Error>>;

/// The median of `RUNS` runs.
fn time(mut f: impl FnMut() -> Measured) -> Result<Duration, Box<dyn std::error::Error>> {
    let mut runs = Vec::with_capacity(RUNS);
    for _ in 0..RUNS {
        let start = Instant::now();
        std::hint::black_box(f()?);
        runs.push(start.elapsed());
    }
    runs.sort();
    Ok(runs[RUNS / 2])
}
