//! What keeps Questkeep from starting, and telling the user. Until there is a window, a native
//! message box is the only way to say anything: without it the app would just not open.
//!
//! The library's pipe ([`claim_library`]) is also its lock: a second process on the same data
//! folder (a development build next to the installed app, two copies of a portable folder) is
//! refused before it opens the database.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use questkeep_core::CoreError;
use questkeep_core::paths::DataPaths;
use questkeep_ipc::protocol::HelloReply;
use questkeep_ipc::{ClaimError, Client, Listener};

use tracing_appender::non_blocking::WorkerGuard;

use crate::i18n;

/// How long a start waits for the library to become free: a restart (update, restore) starts
/// the new process while the old one is still closing.
const CLAIM_WAIT: Duration = Duration::from_secs(10);
/// How long the holder of a library gets to say who it is.
const PROBE_WAIT: Duration = Duration::from_secs(1);
const RELEASES_URL: &str = "https://github.com/questkeep/questkeep/releases/latest";

#[derive(Debug)]
pub enum StartError {
    /// Another process holds the library (`other`: what it said about itself, if it answered).
    InUse {
        folder: PathBuf,
        other: Option<HelloReply>,
    },
    /// The library was opened by a newer Questkeep.
    NewerLibrary {
        found: u32,
        supported: u32,
    },
    Other(String),
}

impl std::fmt::Display for StartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&message(self, i18n::start_texts(i18n::Lang::En)))
    }
}

impl From<CoreError> for StartError {
    fn from(err: CoreError) -> Self {
        match err {
            CoreError::NewerLibrary { found, supported } => {
                StartError::NewerLibrary { found, supported }
            }
            other => StartError::Other(other.to_string()),
        }
    }
}

impl From<String> for StartError {
    fn from(err: String) -> Self {
        StartError::Other(err)
    }
}

/// Tells the user why Questkeep can't start and ends the process. Called from setup: Tauri
/// panics on a setup error instead of returning it. `log_guard` is dropped first, so the log file
/// gets the reason.
pub fn abort(err: &StartError, log_guard: Option<WorkerGuard>) -> ! {
    report(err);
    drop(log_guard);
    std::process::exit(1)
}

/// Claims the library's pipe, waiting a moment for a closing predecessor.
pub fn claim_library(paths: &DataPaths) -> Result<Listener, StartError> {
    let endpoint = paths.endpoint();
    let started = Instant::now();
    loop {
        match Listener::claim(&endpoint) {
            Ok(listener) => {
                tracing::info!(pipe = %endpoint.address(), "claimed the library");
                return Ok(listener);
            }
            Err(ClaimError::InUse) if started.elapsed() < CLAIM_WAIT => {
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(ClaimError::InUse) => {
                return Err(StartError::InUse {
                    folder: paths.root().to_path_buf(),
                    other: probe(&endpoint),
                });
            }
            Err(ClaimError::Io(err)) => {
                return Err(StartError::Other(format!(
                    "Could not open the pipe of this library ({}): {err}",
                    endpoint.address()
                )));
            }
        }
    }
}

/// Asks the holder of the library who it is (it may hang while starting: then nothing).
fn probe(endpoint: &questkeep_ipc::Endpoint) -> Option<HelloReply> {
    let endpoint = endpoint.clone();
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let reply = Client::connect(&endpoint, &questkeep_core::app_version())
            .ok()
            .map(|client| client.app().clone());
        let _ = tx.send(reply);
    });
    rx.recv_timeout(PROBE_WAIT).ok().flatten()
}

fn message(err: &StartError, texts: i18n::StartTexts) -> String {
    let folder = |path: &Path| path.display().to_string();
    match err {
        StartError::InUse {
            folder: dir,
            other: Some(other),
        } => texts
            .in_use
            .replace("{version}", &other.version)
            .replace(
                "{path}",
                other
                    .executable
                    .as_deref()
                    .unwrap_or(&format!("pid {}", other.pid)),
            )
            .replace("{folder}", &folder(dir)),
        StartError::InUse {
            folder: dir,
            other: None,
        } => texts.in_use_unknown.replace("{folder}", &folder(dir)),
        StartError::NewerLibrary { found, supported } => texts
            .newer_library
            .replace("{found}", &found.to_string())
            .replace("{supported}", &supported.to_string()),
        StartError::Other(error) => texts.failed.replace("{error}", error),
    }
}

/// Tells the user why Questkeep doesn't start. Hidden test instances only log it.
pub fn report(err: &StartError) {
    tracing::error!("Questkeep cannot start: {err}");
    if crate::window::keep_hidden() {
        return;
    }
    let texts = i18n::start_texts(i18n::current(None));
    let dialog = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("Questkeep")
        .set_description(message(err, texts));
    if matches!(err, StartError::NewerLibrary { .. }) {
        let download = texts.download_update.to_string();
        let choice = dialog
            .set_buttons(rfd::MessageButtons::OkCancelCustom(
                download.clone(),
                texts.close.to_string(),
            ))
            .show();
        if choice == rfd::MessageDialogResult::Custom(download)
            && let Err(err) = questkeep_core::platform::open_uri(
                RELEASES_URL,
                &questkeep_core::platform::UriPolicy::Web,
            )
        {
            tracing::warn!(%err, "could not open the release page");
        }
    } else {
        dialog
            .set_buttons(rfd::MessageButtons::OkCustom(texts.close.to_string()))
            .show();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_name_the_other_copy_and_the_folder() {
        let texts = i18n::start_texts(i18n::Lang::En);
        let err = StartError::InUse {
            folder: PathBuf::from("lib"),
            other: Some(HelloReply {
                protocol: 1,
                version: "0.7.0".into(),
                executable: Some("C:\\Q\\questkeep.exe".into()),
                data_dir: "lib".into(),
                pid: 7,
            }),
        };
        let text = message(&err, texts);
        assert!(
            text.contains("Questkeep 0.7.0 (C:\\Q\\questkeep.exe)"),
            "{text}"
        );
        assert!(text.contains("lib"), "{text}");
        let newer = message(
            &StartError::NewerLibrary {
                found: 90,
                supported: 80,
            },
            texts,
        );
        assert!(newer.contains("90") && newer.contains("80"), "{newer}");
    }

    #[test]
    fn newer_library_errors_keep_their_kind() {
        let err = StartError::from(CoreError::NewerLibrary {
            found: 2,
            supported: 1,
        });
        assert!(matches!(err, StartError::NewerLibrary { found: 2, .. }));
    }
}
