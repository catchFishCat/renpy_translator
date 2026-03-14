#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

mod commands;
mod db;
mod llm;
mod models;
mod parser;

use commands::app::*;

fn main() {
    drop(db::DB.lock());
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_settings_command,
            save_settings_command,
            import_from_disk,
            get_translation_units,
            update_translation_command,
            export_to_disk,
            get_glossary_command,
            add_glossary_command,
            import_glossary_csv_command,
            delete_glossary_command,
            get_glossary_hits_command,
            request_analysis_command,
            request_references_command,
            get_cached_analysis_command,
            get_cached_references_command,
            get_recent_untranslated_index,
            get_model_preview_command,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
