//! Open and save (CAS-DOC-62 §2, §7): reading and writing a document through
//! `std::fs`, so tauri-plugin-fs and its scopes are not needed, and picking a
//! path with tauri-plugin-dialog from Rust, so the capability grants no dialog
//! permission.
//!
//! `CAS_APP_PICK_PATH`, when set and not empty, replaces the dialog: the e2e job
//! sets it, so a scenario opens and saves one known file. Graph export (§17)
//! picks with kind "svg" or "png" (`CAS_APP_PICK_SVG`, `CAS_APP_PICK_PNG`) and
//! writes the image with `write_bytes`.

use std::ffi::OsString;

use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

/// The environment variable that replaces the native dialog for `kind` (tests only).
pub fn pick_env(kind: &str) -> Option<&'static str> {
    match kind {
        "open" | "save" => Some("CAS_APP_PICK_PATH"),
        "svg" => Some("CAS_APP_PICK_SVG"),
        "png" => Some("CAS_APP_PICK_PNG"),
        _ => None,
    }
}

/// The dialog filter for `kind`: its name and extensions.
pub fn filter(kind: &str) -> Option<(&'static str, &'static [&'static str])> {
    match kind {
        "open" | "save" => Some(("CAS", &["cas"])),
        "svg" => Some(("SVG image", &["svg"])),
        "png" => Some(("PNG image", &["png"])),
        _ => None,
    }
}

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

#[tauri::command]
pub fn write_bytes(path: String, bytes: Vec<u8>) -> Result<(), String> {
    std::fs::write(&path, bytes).map_err(|error| format!("{path}: {error}"))
}

/// A path for `kind` "open", "save", "svg" or "png"; `Ok(None)` when the user
/// cancels. `name` is the suggested file name of an svg or png save.
/// Async, so the blocking dialog call runs off the main thread.
#[tauri::command]
pub async fn pick_path(
    app: AppHandle,
    kind: String,
    name: Option<String>,
) -> Result<Option<String>, String> {
    let (Some(env), Some((label, extensions))) = (pick_env(&kind), filter(&kind)) else {
        return Err(format!("pick_path: unknown kind {kind:?}"));
    };
    if let Some(path) = pick_override(std::env::var_os(env)) {
        return Ok(Some(path));
    }
    let dialog = app.dialog().file().add_filter(label, extensions);
    let picked = match kind.as_str() {
        "open" => dialog.blocking_pick_file(),
        "save" => dialog.blocking_save_file(),
        _ => match name {
            Some(name) => dialog.set_file_name(name).blocking_save_file(),
            None => dialog.blocking_save_file(),
        },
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

    #[test]
    fn env_per_kind() {
        assert_eq!(pick_env("open"), Some("CAS_APP_PICK_PATH"));
        assert_eq!(pick_env("save"), Some("CAS_APP_PICK_PATH"));
        assert_eq!(pick_env("svg"), Some("CAS_APP_PICK_SVG"));
        assert_eq!(pick_env("png"), Some("CAS_APP_PICK_PNG"));
        assert_eq!(pick_env("jpeg"), None);
    }

    #[test]
    fn filter_per_kind() {
        assert_eq!(filter("open"), Some(("CAS", &["cas"][..])));
        assert_eq!(filter("save"), Some(("CAS", &["cas"][..])));
        assert_eq!(filter("svg"), Some(("SVG image", &["svg"][..])));
        assert_eq!(filter("png"), Some(("PNG image", &["png"][..])));
        assert_eq!(filter("jpeg"), None);
    }

    #[test]
    fn write_bytes_round_trip() {
        let path =
            std::env::temp_dir().join(format!("cas-app-write-bytes-{}.bin", std::process::id()));
        let bytes = vec![0x89, b'P', b'N', b'G', 0, 255];
        write_bytes(path.to_string_lossy().into_owned(), bytes.clone()).unwrap();
        let read = std::fs::read(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(read, bytes);
    }
}
