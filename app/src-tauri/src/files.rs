//! Open and save (CAS-DOC-62 §2, §7): reading and writing a document through
//! `std::fs`, so tauri-plugin-fs and its scopes are not needed, and picking a
//! path with tauri-plugin-dialog from Rust, so the capability grants no dialog
//! permission.
//!
//! `CAS_APP_PICK_PATH`, when set and not empty, replaces the dialog: the e2e job
//! sets it, so a scenario opens and saves one known file.

use std::ffi::OsString;

use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

/// The environment variable that replaces the native dialog (tests only).
const PICK_ENV: &str = "CAS_APP_PICK_PATH";

/// The picked path when `env` is set and not empty, else `None` (use the dialog).
/// Takes its input as an argument so tests need no `std::env::set_var`.
pub fn pick_override(env: Option<OsString>) -> Option<String> {
    match env {
        Some(path) if !path.is_empty() => Some(path.to_string_lossy().into_owned()),
        _ => None,
    }
}

#[tauri::command]
pub fn read_text(path: String) -> Result<String, String> {
    std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))
}

#[tauri::command]
pub fn write_text(path: String, text: String) -> Result<(), String> {
    std::fs::write(&path, text).map_err(|error| format!("{path}: {error}"))
}

/// A path for `kind` "open" or "save"; `Ok(None)` when the user cancels.
/// Async, so the blocking dialog call runs off the main thread.
#[tauri::command]
pub async fn pick_path(app: AppHandle, kind: String) -> Result<Option<String>, String> {
    if let Some(path) = pick_override(std::env::var_os(PICK_ENV)) {
        return Ok(Some(path));
    }
    let dialog = app.dialog().file().add_filter("CAS", &["cas"]);
    let picked = match kind.as_str() {
        "open" => dialog.blocking_pick_file(),
        "save" => dialog.blocking_save_file(),
        other => return Err(format!("pick_path: unknown kind {other:?}")),
    };
    picked
        .map(|path| {
            path.into_path()
                .map(|path| path.to_string_lossy().into_owned())
                .map_err(|error| error.to_string())
        })
        .transpose()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn override_when_set() {
        assert_eq!(
            pick_override(Some(OsString::from("/tmp/doc.cas"))),
            Some("/tmp/doc.cas".to_string())
        );
    }

    #[test]
    fn dialog_when_unset_or_empty() {
        assert_eq!(pick_override(None), None);
        assert_eq!(pick_override(Some(OsString::new())), None);
    }
}
