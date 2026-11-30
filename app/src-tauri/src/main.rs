//! The cas desktop app (CAS-DOC-62): one window, cas-lsp as a child process,
//! and the page talking to it through two commands and one Channel.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod server;

use tauri::RunEvent;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let app = tauri::Builder::default()
        .manage(server::AppState::default())
        .invoke_handler(tauri::generate_handler![
            server::server_start,
            server::server_send
        ])
        .build(tauri::generate_context!())?;
    app.run(|app, event| {
        if let RunEvent::Exit = event {
            server::stop(app);
        }
    });
    Ok(())
}
