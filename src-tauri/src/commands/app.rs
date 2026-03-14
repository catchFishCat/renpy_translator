use std::fs;

use tauri::command;

use crate::db::{
    add_glossary, delete_glossary, get_cache, get_file, get_settings, get_units, glossary_hits,
    list_glossary, replace_units, save_settings, set_cache, update_unit_translation, upsert_file,
};
use crate::llm::{cache_key_with_kind, model_config_hash, request_analysis, request_reference_cards};
use crate::models::{
    CardState, GlossaryEntry, GlossaryHit, ImportResult, ModelConfig, ReferenceCardResult, Settings,
    TranslationUnit,
};
use crate::parser::{parse_units, rebuild_content};

#[command]
pub fn get_settings_command() -> Result<Settings, String> {
    get_settings().map_err(|e| e.to_string())
}

#[command]
pub fn save_settings_command(settings: Settings) -> Result<(), String> {
    save_settings(&settings).map_err(|e| e.to_string())
}

#[command]
pub fn import_from_disk(file_path: String, target_language: String) -> Result<ImportResult, String> {
    let raw = fs::read_to_string(&file_path).map_err(|e| e.to_string())?;
    let parsed = parse_units(&raw, &target_language);
    let file_id = upsert_file(&file_path, &raw, &target_language).map_err(|e| e.to_string())?;

    let units = parsed
        .into_iter()
        .map(|u| TranslationUnit {
            id: 0,
            file_id,
            file_path: file_path.clone(),
            sentence_id: u.sentence_id,
            kind: u.kind,
            header_key: u.header_key,
            line_no: u.line_no,
            original_text: u.original_text,
            translated_text: u.translated_text,
            status: u.status,
            span_start: u.span_start,
            span_end: u.span_end,
        })
        .collect::<Vec<_>>();

    replace_units(file_id, &file_path, &units).map_err(|e| e.to_string())?;
    Ok(ImportResult {
        file_id,
        imported_count: units.len(),
    })
}

#[command]
pub fn get_translation_units(file_id: i64) -> Result<Vec<TranslationUnit>, String> {
    get_units(file_id).map_err(|e| e.to_string())
}

#[command]
pub fn update_translation_command(id: i64, translated_text: String) -> Result<(), String> {
    update_unit_translation(id, &translated_text).map_err(|e| e.to_string())
}

#[command]
pub fn export_to_disk(file_id: i64, output_path: String) -> Result<(), String> {
    let file = get_file(file_id).map_err(|e| e.to_string())?;
    let units = get_units(file_id).map_err(|e| e.to_string())?;
    let replacements = units
        .into_iter()
        .map(|u| (u.span_start, u.span_end, u.translated_text))
        .collect::<Vec<_>>();
    let new_content = rebuild_content(&file.raw_content, &replacements);
    fs::write(output_path, new_content).map_err(|e| e.to_string())?;
    Ok(())
}

#[command]
pub fn get_glossary_command() -> Result<Vec<GlossaryEntry>, String> {
    list_glossary().map_err(|e| e.to_string())
}

#[command]
pub fn add_glossary_command(source_term: String, target_term: String) -> Result<(), String> {
    add_glossary(&source_term, &target_term).map_err(|e| e.to_string())
}

#[command]
pub fn import_glossary_csv_command(file_path: String) -> Result<usize, String> {
    let content = fs::read_to_string(&file_path).map_err(|e| e.to_string())?;
    let mut imported = 0usize;
    for (idx, raw_line) in content.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.splitn(3, ',');
        let source = parts.next().unwrap_or("").trim().trim_matches('"');
        let target = parts.next().unwrap_or("").trim().trim_matches('"');
        if source.is_empty() || target.is_empty() {
            if idx == 0 {
                continue;
            }
            continue;
        }
        add_glossary(source, target).map_err(|e| e.to_string())?;
        imported += 1;
    }
    Ok(imported)
}

#[command]
pub fn delete_glossary_command(id: i64) -> Result<(), String> {
    delete_glossary(id).map_err(|e| e.to_string())
}

#[command]
pub fn get_glossary_hits_command(file_id: i64, unit_id: i64) -> Result<Vec<GlossaryHit>, String> {
    let units = get_units(file_id).map_err(|e| e.to_string())?;
    let text = units
        .into_iter()
        .find(|u| u.id == unit_id)
        .map(|u| u.original_text)
        .unwrap_or_default();
    glossary_hits(&text).map_err(|e| e.to_string())
}

#[command]
pub async fn request_analysis_command(file_id: i64, unit_id: i64) -> Result<String, String> {
    let settings = get_settings().map_err(|e| e.to_string())?;
    let units = get_units(file_id).map_err(|e| e.to_string())?;
    let unit = units
        .into_iter()
        .find(|u| u.id == unit_id)
        .ok_or_else(|| "unit not found".to_string())?;
    let text = unit.original_text.clone();
    let hits = glossary_hits(&text).map_err(|e| e.to_string())?;

    if text.is_empty() {
        return Ok(String::new());
    }

    let cache_key = cache_key_with_kind(
        "analysis",
        &unit.file_path,
        &unit.sentence_id,
        &settings.analysis_model,
    );
    if let Some(cached) = get_cache(&cache_key).map_err(|e| e.to_string())? {
        return Ok(cached);
    }

    let result = request_analysis(
        &settings.analysis_model,
        &text,
        &hits,
        settings.timeout_seconds,
        &settings.source_language,
        &settings.target_language,
    )
    .await
    .map_err(|e| e.to_string())?;

    let model_hash = model_config_hash(&settings.analysis_model);
    let _ = set_cache(
        &cache_key,
        &unit.file_path,
        &unit.sentence_id,
        &model_hash,
        &result.text,
    );

    Ok(result.text)
}

#[command]
pub async fn request_references_command(
    file_id: i64,
    unit_id: i64,
    force_refresh: bool,
) -> Result<Vec<ReferenceCardResult>, String> {
    let settings = get_settings().map_err(|e| e.to_string())?;
    let file = get_file(file_id).map_err(|e| e.to_string())?;
    let units = get_units(file_id).map_err(|e| e.to_string())?;
    let unit = units
        .into_iter()
        .find(|u| u.id == unit_id)
        .ok_or_else(|| "unit not found".to_string())?;
    let text = unit.original_text.clone();
    let hits = glossary_hits(&text).map_err(|e| e.to_string())?;

    if text.is_empty() {
        return Ok(Vec::new());
    }

    let cards = request_reference_cards(
        &settings.reference_models,
        &file.file_path,
        &unit.sentence_id,
        &text,
        &hits,
        settings.timeout_seconds,
        force_refresh,
        &settings.source_language,
        &settings.target_language,
    )
    .await;

    Ok(cards)
}

    let cache_key = cache_key_with_kind(
        "analysis",
        &unit.file_path,
        &unit.sentence_id,
        &settings.analysis_model,
    );
    if let Some(cached) = get_cache(&cache_key).map_err(|e| e.to_string())? {
        return Ok(cached);
    }

    let result = request_analysis(
        &settings.analysis_model,
        &text,
        &hits,
        settings.timeout_seconds,
    )
    .await
    .map_err(|e| e.to_string())?;

    let model_hash = model_config_hash(&settings.analysis_model);
    let _ = set_cache(
        &cache_key,
        &unit.file_path,
        &unit.sentence_id,
        &model_hash,
        &result.text,
    );

    Ok(result.text)
}

#[command]
pub async fn request_references_command(
    file_id: i64,
    unit_id: i64,
    force_refresh: bool,
) -> Result<Vec<ReferenceCardResult>, String> {
    let settings = get_settings().map_err(|e| e.to_string())?;
    let file = get_file(file_id).map_err(|e| e.to_string())?;
    let units = get_units(file_id).map_err(|e| e.to_string())?;
    let unit = units
        .into_iter()
        .find(|u| u.id == unit_id)
        .ok_or_else(|| "unit not found".to_string())?;
    let hits = glossary_hits(&unit.original_text).map_err(|e| e.to_string())?;

    let cards = request_reference_cards(
        &settings.reference_models,
        &file.file_path,
        &unit.sentence_id,
        &unit.original_text,
        &hits,
        settings.timeout_seconds,
        force_refresh,
    )
    .await;
    Ok(cards)
}

#[command]
pub fn get_cached_analysis_command(file_id: i64, unit_id: i64) -> Result<Option<String>, String> {
    let settings = get_settings().map_err(|e| e.to_string())?;
    let units = get_units(file_id).map_err(|e| e.to_string())?;
    let unit = units
        .into_iter()
        .find(|u| u.id == unit_id)
        .ok_or_else(|| "unit not found".to_string())?;
    let key = cache_key_with_kind(
        "analysis",
        &unit.file_path,
        &unit.sentence_id,
        &settings.analysis_model,
    );
    get_cache(&key).map_err(|e| e.to_string())
}

#[command]
pub fn get_cached_references_command(
    file_id: i64,
    unit_id: i64,
) -> Result<Vec<ReferenceCardResult>, String> {
    let settings = get_settings().map_err(|e| e.to_string())?;
    let units = get_units(file_id).map_err(|e| e.to_string())?;
    let unit = units
        .into_iter()
        .find(|u| u.id == unit_id)
        .ok_or_else(|| "unit not found".to_string())?;

    let mut out = Vec::new();
    for model in settings.reference_models.iter().filter(|m| m.enabled) {
        let key = cache_key_with_kind("ref", &unit.file_path, &unit.sentence_id, model);
        if let Some(text) = get_cache(&key).map_err(|e| e.to_string())? {
            out.push(ReferenceCardResult {
                model_name: model.name.clone(),
                state: CardState::Completed,
                text,
                error: String::new(),
            });
        }
    }
    Ok(out)
}

#[command]
pub fn get_recent_untranslated_index(file_id: i64, current_index: usize) -> Result<Option<usize>, String> {
    let units = get_units(file_id).map_err(|e| e.to_string())?;
    if units.is_empty() {
        return Ok(None);
    }
    let len = units.len();
    for i in 1..=len {
        let idx = (current_index + i) % len;
        if matches!(units[idx].status, crate::models::UnitStatus::Untranslated) {
            return Ok(Some(idx));
        }
    }
    Ok(None)
}

#[command]
pub fn get_model_preview_command() -> Result<(ModelConfig, Vec<ModelConfig>), String> {
    let settings = get_settings().map_err(|e| e.to_string())?;
    Ok((settings.analysis_model, settings.reference_models))
}
