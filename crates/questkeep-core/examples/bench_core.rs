//! Times the core's hot paths on a large library: an activity-recorded single-game edit, a
//! recorded cover job and listing the all-games view. Works on a copy of a demo library (see
//! `demo_library`), multiplied with fake games to about 5,000 entries, 300 of them combined.
//!
//! cargo run --release -p questkeep-core --example bench_core -- <demo data dir> <work dir>
//!
//! `<work dir>` must not exist; the demo library is only read.
#![allow(clippy::print_stdout)]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::Utc;
use questkeep_core::activity::{ActivityLog, Actor, Change, reason};
use questkeep_core::db::Database;
use questkeep_core::model::{
    GameLink, GameMetadata, GameQuery, GameUpdate, HiddenFilter, KindFilter,
};
use uuid::Uuid;

const FAKE: usize = 5_000;
const COMBINED: usize = 300;
const RUNS: usize = 30;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let demo: PathBuf = args
        .next()
        .ok_or("usage: bench_core <demo dir> <work dir>")?
        .into();
    let work: PathBuf = args
        .next()
        .ok_or("usage: bench_core <demo dir> <work dir>")?
        .into();
    if work.exists() {
        return Err("the work dir exists already".into());
    }
    std::fs::create_dir_all(&work)?;
    let path = work.join("library.sqlite");
    // A consistent copy of the demo library (WAL included).
    Database::open(&demo.join("library.sqlite"))?.copy_to(&path)?;
    let db = Database::open(&path)?;

    // Multiply: fake games, some of them combined in pairs with store metadata that has links.
    db.insert_many(&questkeep_core::seed::fake_games(FAKE), Utc::now())?;
    let fakes: Vec<Uuid> = db
        .list_games(&all())?
        .into_iter()
        .filter(|g| g.source == questkeep_core::seed::FAKE_SOURCE)
        .map(|g| g.id)
        .collect();
    let now = Utc::now();
    let category = db.create_category("Bench")?;
    for (n, pair) in fakes.chunks(2).take(COMBINED).enumerate() {
        let [into, other] = pair else { continue };
        for (i, id) in [into, other].into_iter().enumerate() {
            let meta = GameMetadata {
                description: Some(format!("Fake game {n} copy {i}. ").repeat(40)),
                tags: vec!["Bench".into(), format!("Tag {}", n % 50)],
                links: vec![
                    GameLink::new("Store", format!("https://example.com/{n}/{i}")),
                    GameLink::new("Wiki", format!("https://wiki.example.com/{n}")),
                ],
                ..GameMetadata::default()
            };
            db.set_source_metadata(*id, "steam", Some(&meta), now)?;
        }
        db.combine_games(*into, &[*other])?;
        db.set_game_categories(*into, std::slice::from_ref(&category.id))?;
    }
    let entries = db.count_games()?;
    println!("library: {entries} entries ({COMBINED} combined pairs)");

    db.attach_activity(Arc::new(ActivityLog::open(&work.join("activity.sqlite"))?));
    // A combined entry: its snapshot needs copies, links and categories.
    let target = fakes[0];

    let edit = time(|n| {
        let change = Change::new(Actor::user(), reason::EDIT);
        db.record(&change, &[target], || {
            db.update_game(
                target,
                &GameUpdate {
                    favorite: Some(n % 2 == 0),
                    ..GameUpdate::default()
                },
            )
        })
        .map(|_| ())
    })?;
    let cover = time(|n| {
        let change = Change::new(Actor::app(), reason::ARTWORK_FETCH);
        let path = format!("images/covers/bench-{n}.png");
        db.record_long(&change, &[target], || {
            db.set_cover_path(target, Some(&path))
        })
    })?;
    let list = time(|_| db.list_games(&GameQuery::default()).map(|_| ()))?;
    println!("recorded single-game edit: {}", show(&edit));
    println!("recorded cover job:        {}", show(&cover));
    println!("list_games (all games):    {}", show(&list));
    drop(db);
    print_plans(&path)?;
    Ok(())
}

/// `EXPLAIN QUERY PLAN` of the per-game category list of the game lists (review M20).
fn print_plans(path: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    let conn = rusqlite::Connection::open(path)?;
    let sql = "EXPLAIN QUERY PLAN SELECT games.id, \
        (SELECT group_concat(category_id, char(31)) FROM game_category_links \
         WHERE game_id = games.id) AS category_ids \
        FROM library_entries AS games WHERE hidden = 0";
    println!("plan of the category_ids subquery:");
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, i64>(1)?,
            r.get::<_, String>(3)?,
        ))
    })?;
    let mut depth: std::collections::HashMap<i64, usize> = std::collections::HashMap::new();
    for row in rows {
        let (id, parent, detail) = row?;
        let level = depth.get(&parent).map_or(0, |d| d + 1);
        depth.insert(id, level);
        println!("  {}{detail}", "  ".repeat(level));
    }
    Ok(())
}

fn all() -> GameQuery {
    GameQuery {
        hidden: HiddenFilter::All,
        kind: KindFilter::Both,
        ..GameQuery::default()
    }
}

/// Run times of `RUNS` calls, sorted.
fn time(
    mut run: impl FnMut(usize) -> questkeep_core::Result<()>,
) -> questkeep_core::Result<Vec<Duration>> {
    run(RUNS)?; // warm the statement cache
    let mut times = Vec::with_capacity(RUNS);
    for n in 0..RUNS {
        let start = Instant::now();
        run(n)?;
        times.push(start.elapsed());
    }
    times.sort();
    Ok(times)
}

fn show(times: &[Duration]) -> String {
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    format!(
        "median {:.2} ms, min {:.2} ms, max {:.2} ms",
        ms(times[times.len() / 2]),
        ms(times[0]),
        ms(times[times.len() - 1])
    )
}
