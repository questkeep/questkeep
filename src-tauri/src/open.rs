//! The shell's one gate for opening paths with the system (see `docs/CONVENTIONS.md`, rule 1,
//! review finding L1): a folder opens only when it is a folder, a document only with a document
//! extension, anything else is shown in the file manager. Links go through
//! `questkeep_core::platform::open_uri`.

use std::path::Path;

use questkeep_core::platform::{UriPolicy, open_uri};
use tauri::{AppHandle, Runtime};
use tauri_plugin_opener::OpenerExt;

/// Opens `folder` in the file manager. Anything that isn't an existing folder (a program, a
/// shortcut) is refused: the system handler would run it.
pub fn open_folder<R: Runtime>(app: &AppHandle<R>, folder: &Path) -> Result<(), String> {
    if !folder.is_dir() {
        tracing::warn!(path = %folder.display(), "refused to open something that is not a folder");
        return Err(format!(
            "{} is not a folder, so it is not opened.",
            folder.display()
        ));
    }
    #[expect(
        clippy::disallowed_methods,
        reason = "the checked helper: the path is an existing folder"
    )]
    app.opener()
        .open_path(folder.display().to_string(), None::<&str>)
        .map_err(|e| e.to_string())
}

/// Opens a document with its system handler; a file of any other type is shown in the file
/// manager instead (see `questkeep_core::manual::is_document`).
pub fn open_document<R: Runtime>(app: &AppHandle<R>, file: &Path) -> Result<(), String> {
    if !file.is_file() || !questkeep_core::manual::is_document(file) {
        return reveal(app, file);
    }
    #[expect(
        clippy::disallowed_methods,
        reason = "the checked helper: the path is an existing document"
    )]
    app.opener()
        .open_path(file.display().to_string(), None::<&str>)
        .map_err(|e| e.to_string())
}

/// Shows `path` selected in the file manager without opening it.
pub fn reveal<R: Runtime>(app: &AppHandle<R>, path: &Path) -> Result<(), String> {
    app.opener()
        .reveal_item_in_dir(path)
        .map_err(|e| e.to_string())
}

/// Opens a web address (http or https) in the browser.
pub fn open_web(url: &str) -> Result<(), String> {
    open_uri(url, &UriPolicy::Web).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    /// The window's pages reach only the app itself and plugin files: a script in it can't send
    /// what it reads anywhere else (review finding L7).
    #[test]
    fn the_window_connects_only_locally() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let csp = conf["app"]["security"]["csp"].as_str().unwrap();
        let connect = csp
            .split(';')
            .map(str::trim)
            .find_map(|d| d.strip_prefix("connect-src "))
            .unwrap();
        for source in connect.split_whitespace() {
            assert!(
                ["'self'", "ipc:", "qkplugin:"].contains(&source) || source.ends_with(".localhost"),
                "connect-src allows {source}"
            );
        }
    }
}
