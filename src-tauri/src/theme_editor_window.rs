//! The theme editor lives in a window of its own, so the main window shows the theme while it is
//! edited. The page of that window is the same UI bundle, started with
//! `?window=theme-editor`; the two windows talk through events (see `ui/src/lib/themeEditorWindow.ts`).
//! What lives here: creating the window, handing it the editor's state, and telling the main
//! window when it is gone. The commands are async: building a window from a synchronous command
//! blocks the main thread on Windows.

use std::sync::Mutex;

use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use crate::commands::CmdResult;

/// The label of the editor window.
pub const LABEL: &str = "theme-editor";
/// Tells the main window the editor window is gone (closed, or the app is quitting).
const GONE_EVENT: &str = "qk:theme-editor-gone";

/// The editor state (JSON) the new window picks up when it starts.
#[derive(Default)]
pub struct Handoff(Mutex<Option<String>>);

/// Opens the editor window with `state`, or brings the open one to the front.
#[tauri::command]
pub async fn open_theme_editor_window(
    app: AppHandle,
    handoff: tauri::State<'_, Handoff>,
    title: String,
    state: Option<String>,
) -> CmdResult<()> {
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.unminimize();
        window.show().map_err(|e| e.to_string())?;
        window.set_focus().map_err(|e| e.to_string())?;
        return Ok(());
    }
    *handoff.0.lock().unwrap_or_else(|e| e.into_inner()) = state;
    let keep_hidden = crate::window::keep_hidden();
    let mut builder = WebviewWindowBuilder::new(
        &app,
        LABEL,
        WebviewUrl::App("index.html?window=theme-editor".into()),
    )
    .title(title)
    .inner_size(780.0, 840.0)
    .min_inner_size(520.0, 480.0)
    // Like the main window, it draws its own title bar and buttons.
    .decorations(false);
    if keep_hidden {
        // The test instance never shows a window (see AGENTS.md).
        builder = builder.visible(false).focused(false).skip_taskbar(true);
    }
    let window = builder.build().map_err(|e| {
        tracing::warn!(error = %e, "could not open the theme editor window");
        format!("Could not open the theme editor window: {e}")
    })?;
    let handle = app.clone();
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Destroyed) {
            let _ = handle.emit(GONE_EVENT, ());
        }
    });
    Ok(())
}

/// The state the window was opened with (once).
#[tauri::command]
pub fn take_theme_editor_state(handoff: tauri::State<'_, Handoff>) -> Option<String> {
    handoff.0.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// Closes the editor window.
#[tauri::command]
pub async fn close_theme_editor_window(app: AppHandle) -> CmdResult<()> {
    if let Some(window) = app.get_webview_window(LABEL) {
        window.destroy().map_err(|e| e.to_string())?;
    }
    Ok(())
}
