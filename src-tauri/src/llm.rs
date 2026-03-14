use anyhow::{anyhow, Result};
use futures::future::join_all;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::time::{timeout, Duration};

use crate::db::{clear_cache_by_key, get_cache, set_cache};
use crate::models::{AnalysisResult, CardState, GlossaryHit, ModelConfig, ReferenceCardResult};

#[derive(Debug, Clone, Serialize)]
struct OpenAIMessage {
    role: String,
    content: String,
}

#[derive(Debug, Clone, Serialize)]
struct OpenAIRequest {
    model: String,
    messages: Vec<OpenAIMessage>,
    temperature: f32,
}

#[derive(Debug, Clone, Deserialize)]
struct OpenAIChoiceMessage {
    content: String,
}

#[derive(Debug, Clone, Deserialize)]
struct OpenAIChoice {
    message: OpenAIChoiceMessage,
}

#[derive(Debug, Clone, Deserialize)]
struct OpenAIResponse {
    choices: Vec<OpenAIChoice>,
}

pub fn model_config_hash(model: &ModelConfig) -> String {
    let raw = format!("{}|{}|{}", model.base_url, model.model, model.name);
    let mut h = Sha256::new();
    h.update(raw.as_bytes());
    hex::encode(h.finalize())[..16].to_string()
}

pub fn cache_key_with_kind(kind: &str, file_path: &str, sentence_id: &str, model: &ModelConfig) -> String {
    format!("{}:{}:{}:{}", kind, file_path, sentence_id, model_config_hash(model))
}

fn build_endpoint(base_url: &str) -> String {
    let mut base = base_url.trim_end_matches('/').to_string();
    if base.ends_with("/v1") {
        base.push_str("/chat/completions");
    } else if base.ends_with("/chat/completions") {
        // keep
    } else {
        base.push_str("/v1/chat/completions");
    }
    base
}

async fn chat_completion(model: &ModelConfig, prompt: &str, timeout_seconds: u64) -> Result<String> {
    let req = OpenAIRequest {
        model: model.model.clone(),
        messages: vec![
            OpenAIMessage {
                role: "system".to_string(),
                content: "你是专业游戏本地化助手。严格按用户要求输出，不要额外解释。".to_string(),
            },
            OpenAIMessage {
                role: "user".to_string(),
                content: prompt.to_string(),
            },
        ],
        temperature: 0.2,
    };

    let client = Client::new();
    let endpoint = build_endpoint(&model.base_url);
    let fut = client
        .post(endpoint)
        .header("Authorization", format!("Bearer {}", model.api_key))
        .json(&req)
        .send();

    let resp = timeout(Duration::from_secs(timeout_seconds), fut)
        .await
        .map_err(|_| anyhow!("timeout"))??;

    if !resp.status().is_success() {
        let code = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(anyhow!("api error {}: {}", code, body));
    }

    let payload: OpenAIResponse = resp.json().await?;
    let text = payload
        .choices
        .first()
        .map(|c| c.message.content.clone())
        .unwrap_or_default();
    Ok(text.trim().to_string())
}

pub fn language_display_name(lang: &str) -> &'static str {
    static LANGUAGE_NAMES: once_cell::sync::Lazy<HashMap<&'static str, &'static str>> = once_cell::sync::Lazy::new(|| {
        let mut m = HashMap::new();
        m.insert("english", "英文");
        m.insert("chinese", "中文");
        m.insert("japanese", "日文");
        m
    });
    
    LANGUAGE_NAMES.get(lang).map(|s| *s).unwrap_or(lang)
}

pub async fn request_analysis(
    model: &ModelConfig,
    text: &str,
    glossary_hits: &[GlossaryHit],
    timeout_seconds: u64,
    source_language: &str,
    target_language: &str,
) -> Result<AnalysisResult> {
    let glossary = glossary_hits
        .iter()
        .map(|g| format!("{} => {}", g.source_term, g.target_term))
        .collect::<Vec<_>>()
        .join("; ");

    let source_lang_name = language_display_name(source_language);
    let target_lang_name = language_display_name(target_language);

    let prompt = format!(
        "任务：请用{}分析当前{}句子中较难词组/短语。句子：{}。术语表：{}。\n输出要求：使用 Markdown；每个词组单独一条，包含词性/含义/在句中语气作用。",
        target_lang_name, source_lang_name, text, glossary
    );

    let text = chat_completion(model, &prompt, timeout_seconds).await?;
    Ok(AnalysisResult { text })
}

pub async fn request_reference_cards(
    models: &[ModelConfig],
    file_path: &str,
    sentence_id: &str,
    source_text: &str,
    glossary_hits: &[GlossaryHit],
    timeout_seconds: u64,
    force_refresh: bool,
    source_language: &str,
    target_language: &str,
) -> Vec<ReferenceCardResult> {
    let glossary = glossary_hits
        .iter()
        .map(|g| format!("{} => {}", g.source_term, g.target_term))
        .collect::<Vec<_>>()
        .join("; ");

    let source_lang_name = language_display_name(source_language);
    let target_lang_name = language_display_name(target_language);

    let tasks = models
        .iter()
        .filter(|m| m.enabled)
        .map(|model| {
            let model = model.clone();
            let fp = file_path.to_string();
            let sid = sentence_id.to_string();
            let source = source_text.to_string();
            let glossary = glossary.clone();
            let src_lang = source_language.to_string();
            let tgt_lang = target_language.to_string();

            async move {
                let key = cache_key_with_kind("ref", &fp, &sid, &model);
                if force_refresh {
                    let _ = clear_cache_by_key(&key);
                } else if let Ok(Some(cached)) = get_cache(&key) {
                    return ReferenceCardResult {
                        model_name: model.name.clone(),
                        state: CardState::Completed,
                        text: cached,
                        error: String::new(),
                    };
                }

                let prompt = format!(
                    "将以下 Ren'Py 句子从{}翻译成{}。保持占位符和标签原样不变（如 {{}} [] %s \\n）。句子：{}。术语表：{}。只返回翻译结果，不要解释。",
                    source_lang_name, target_lang_name, source, glossary
                );

                match chat_completion(&model, &prompt, timeout_seconds).await {
                    Ok(text) => {
                        let _ = set_cache(&key, &fp, &sid, &model_config_hash(&model), &text);
                        ReferenceCardResult {
                            model_name: model.name.clone(),
                            state: CardState::Completed,
                            text,
                            error: String::new(),
                        }
                    }
                    Err(err) => {
                        let msg = err.to_string();
                        if msg.contains("timeout") {
                            ReferenceCardResult {
                                model_name: model.name.clone(),
                                state: CardState::Timeout,
                                text: String::new(),
                                error: msg,
                            }
                        } else {
                            ReferenceCardResult {
                                model_name: model.name.clone(),
                                state: CardState::Completed,
                                text: String::new(),
                                error: msg,
                            }
                        }
                    }
                }
            }
        })
        .collect::<Vec<_>>();

    join_all(tasks).await
}
