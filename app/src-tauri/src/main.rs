//! The cas desktop app (CAS-DOC-62): one window, cas-lsp as a child process,
//! and the page talking to it through two server commands and one Channel,
//! plus four file commands (files.rs).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod files;
mod server;

use tauri::RunEvent;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(server::AppState::default())
        .invoke_handler(tauri::generate_handler![
            server::server_start,
            server::server_send,
            files::read_text,
            files::write_text,
            files::write_bytes,
            files::pick_path
        ])
        .build(tauri::generate_context!())?;
    app.run(|app, event| {
        if let RunEvent::Exit = event {
            server::stop(app);
        }
    });
    Ok(())
}
