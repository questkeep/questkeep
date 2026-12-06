//! Safe mode: Questkeep starts with every plugin switched off and the default theme, to get out
//! of a plugin that crashes the app or a theme that makes it unusable. It is asked for with
//! `--safe-mode`, or offered when the app was started and closed again and again in a short time.
//!
//! The start log (`starts.log` in the data folder) has one line per start: the start time and the
//! time it ended, both as Unix seconds (`-` while the run has not ended cleanly, which is what a
//! crash leaves behind). Only the last few runs are kept.

use std::path::Path;

/// The command line argument that starts Questkeep in safe mode.
pub const SAFE_MODE_ARG: &str = "--safe-mode";

/// How many starts the log remembers.
const KEPT_RUNS: usize = 8;
/// A start counts as one of a loop when the runs before it were this many...
const LOOP_RUNS: usize = 2;
/// ...all began within this many seconds of the new start...
const LOOP_WINDOW_SECS: u64 = 10 * 60;
/// ...and each ended (or crashed) within this many seconds of beginning.
const SHORT_RUN_SECS: u64 = 2 * 60;

/// Whether the command line asks for safe mode.
pub fn requested<I, S>(args: I) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    args.into_iter()
        .any(|a| a.as_ref().eq_ignore_ascii_case(SAFE_MODE_ARG))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Run {
    start: u64,
    /// `None`: never ended cleanly (a crash, or the process was killed).
    end: Option<u64>,
}

fn parse(text: &str) -> Vec<Run> {
    text.lines()
        .filter_map(|line| {
            let (start, end) = line.split_once(' ')?;
            Some(Run {
                start: start.parse().ok()?,
                end: end.parse().ok(),
            })
        })
        .collect()
}

fn render(runs: &[Run]) -> String {
    runs.iter()
        .map(|r| match r.end {
            Some(end) => format!("{} {end}\n", r.start),
            None => format!("{} -\n", r.start),
        })
        .collect()
}

/// Whether the runs so far (not counting the one that starts at `now`) look like a restart loop.
fn is_loop(runs: &[Run], now: u64) -> bool {
    let Some(recent) = runs.len().checked_sub(LOOP_RUNS).map(|from| &runs[from..]) else {
        return false;
    };
    recent.iter().all(|run| {
        now.saturating_sub(run.start) <= LOOP_WINDOW_SECS
            && run
                .end
                .is_none_or(|end| end.saturating_sub(run.start) <= SHORT_RUN_SECS)
    })
}

/// Notes a start at `now` (Unix seconds) and says whether the recent runs look like a restart
/// loop. When they do the log is cleared first, so the question is asked once, not at every start
/// after it. A log that cannot be read or written counts as no history.
pub fn begin(path: &Path, now: u64) -> bool {
    let mut runs = std::fs::read_to_string(path)
        .map(|text| parse(&text))
        .unwrap_or_default();
    let looping = is_loop(&runs, now);
    if looping {
        runs.clear();
    }
    runs.push(Run {
        start: now,
        end: None,
    });
    let skip = runs.len().saturating_sub(KEPT_RUNS);
    if let Err(err) = std::fs::write(path, render(&runs[skip..])) {
        tracing::warn!(%err, "could not write the start log");
    }
    looping
}

/// Notes that the run that began last ended cleanly at `now`.
pub fn end(path: &Path, now: u64) {
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };
    let mut runs = parse(&text);
    if let Some(last) = runs.last_mut() {
        last.end = Some(now);
        let _ = std::fs::write(path, render(&runs));
    }
}

/// The current time as Unix seconds.
pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn log() -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("starts.log");
        (dir, file)
    }

    #[test]
    fn the_argument_is_found_in_any_case() {
        assert!(requested(["questkeep.exe", "--Safe-Mode"]));
        assert!(!requested(["questkeep.exe", "--minimized"]));
    }

    #[test]
    fn crashes_in_a_row_are_a_loop() {
        let (_dir, file) = log();
        assert!(!begin(&file, 1000));
        assert!(!begin(&file, 1030));
        // Two earlier runs that never ended cleanly.
        assert!(begin(&file, 1060));
        // Asked once: the next start begins a fresh history.
        assert!(!begin(&file, 1090));
    }

    #[test]
    fn quick_open_and_close_is_a_loop() {
        let (_dir, file) = log();
        begin(&file, 1000);
        end(&file, 1005);
        begin(&file, 1020);
        end(&file, 1024);
        assert!(begin(&file, 1040));
    }

    #[test]
    fn normal_use_is_not() {
        let (_dir, file) = log();
        begin(&file, 1000);
        end(&file, 1000 + 3 * 3600);
        begin(&file, 1000 + 4 * 3600);
        end(&file, 1000 + 5 * 3600);
        assert!(!begin(&file, 1000 + 6 * 3600));
    }

    #[test]
    fn old_crashes_do_not_count() {
        let (_dir, file) = log();
        begin(&file, 1000);
        begin(&file, 1010);
        assert!(!begin(&file, 1010 + LOOP_WINDOW_SECS + 1));
    }

    #[test]
    fn only_the_last_runs_are_kept() {
        let (_dir, file) = log();
        for i in 0..20 {
            end(&file, 5);
            begin(&file, 100_000 + i * 100_000);
        }
        assert_eq!(
            parse(&std::fs::read_to_string(&file).unwrap()).len(),
            KEPT_RUNS
        );
    }
}
