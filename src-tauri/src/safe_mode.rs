//! Safe mode in the shell: whether this run is one (`--safe-mode`, or the user said yes when the
//! app looked stuck in a restart loop), and the question itself. What it changes is done where it
//! belongs: the plugin manager loads nothing, and the window gets a flag the UI reads before its
//! first paint (default theme, banner). See `questkeep_core::safe_mode` for the start log.

use std::sync::atomic::{AtomicBool, Ordering};

use questkeep_core::paths::DataPaths;
use questkeep_core::safe_mode as log;

use crate::i18n;

static ACTIVE: AtomicBool = AtomicBool::new(false);

/// Whether this run is in safe mode.
pub fn active() -> bool {
    ACTIVE.load(Ordering::SeqCst)
}

/// Notes this start and decides whether the run is in safe mode: asked for on the command line,
/// or accepted in the dialog that appears when the last starts look like a restart loop. Call
/// once, after the library is claimed (no other process writes the log) and before plugins load.
pub fn decide(paths: &DataPaths) -> bool {
    let requested = log::requested(std::env::args());
    let looping = log::begin(&paths.starts_file(), log::now());
    // Debug builds restart all the time while code is edited: no question there (`--safe-mode`
    // still works).
    let ask_now = looping && !cfg!(debug_assertions) && !crate::window::keep_hidden();
    let on = requested || (ask_now && ask());
    if on {
        tracing::warn!(requested, looping, "starting in safe mode");
    }
    ACTIVE.store(on, Ordering::SeqCst);
    on
}

/// Notes that this run ended cleanly (a crash leaves the start without an end).
pub fn note_exit(paths: &DataPaths) {
    log::end(&paths.starts_file(), log::now());
}

/// The native question: true for "Start in safe mode".
fn ask() -> bool {
    let texts = i18n::start_texts(i18n::current(None));
    let yes = texts.start_safe_mode.to_string();
    let choice = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Warning)
        .set_title("Questkeep")
        .set_description(texts.crash_loop)
        .set_buttons(rfd::MessageButtons::OkCancelCustom(
            yes.clone(),
            texts.start_normally.to_string(),
        ))
        .show();
    choice == rfd::MessageDialogResult::Custom(yes)
}

/// Script run in the main window before the page: the UI reads this flag at its first paint.
pub const WINDOW_FLAG_SCRIPT: &str = "window.questkeepSafeMode = true;";
