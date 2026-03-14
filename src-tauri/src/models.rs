use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum UnitStatus {
    Untranslated,
    Translated,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum UnitKind {
    Dialogue,
    Strings,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslationUnit {
    pub id: i64,
    pub file_id: i64,
    pub file_path: String,
    pub sentence_id: String,
    pub kind: UnitKind,
    pub header_key: String,
    pub line_no: i64,
    pub original_text: String,
    pub translated_text: String,
    pub status: UnitStatus,
    pub span_start: i64,
    pub span_end: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportedFile {
    pub id: i64,
    pub file_path: String,
    pub raw_content: String,
    pub target_language: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportResult {
    pub file_id: i64,
    pub imported_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelConfig {
    pub name: String,
    pub model: String,
    pub base_url: String,
    pub api_key: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    pub analysis_model: ModelConfig,
    pub reference_models: Vec<ModelConfig>,
    pub timeout_seconds: u64,
    pub debounce_seconds: u64,
    pub prefetch_count: usize,
    pub source_language: String,
    pub target_language: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            analysis_model: ModelConfig {
                name: "Analysis".to_string(),
                model: "gpt-4o-mini".to_string(),
                base_url: "https://api.openai.com/v1".to_string(),
                api_key: String::new(),
                enabled: true,
            },
            reference_models: Vec::new(),
            timeout_seconds: 30,
            debounce_seconds: 3,
            prefetch_count: 3,
            source_language: "english".to_string(),
            target_language: "chinese".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlossaryEntry {
    pub id: i64,
    pub source_term: String,
    pub target_term: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlossaryHit {
    pub source_term: String,
    pub target_term: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardState {
    Loading,
    Completed,
    Timeout,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReferenceCardResult {
    pub model_name: String,
    pub state: CardState,
    pub text: String,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalysisResult {
    pub text: String,
}
