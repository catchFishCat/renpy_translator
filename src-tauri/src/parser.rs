use regex::Regex;

use crate::models::{UnitKind, UnitStatus};

#[derive(Debug, Clone)]
pub struct ParsedUnit {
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

pub fn normalize_language(input: &str) -> String {
    let lower = input.to_lowercase();
    match lower.as_str() {
        "chinese" | "schinese" | "zh_cn" | "zh-cn" | "chs" => "chinese".to_string(),
        "tchinese" | "zh_tw" | "zh-tw" | "cht" => "tchinese".to_string(),
        "ja" => "japanese".to_string(),
        "en" => "english".to_string(),
        _ => lower,
    }
}

fn status_from(original: &str, translated: &str) -> UnitStatus {
    if translated.trim().is_empty() {
        UnitStatus::Untranslated
    } else if translated == original {
        if is_placeholder_only_text(original) {
            UnitStatus::Translated
        } else {
            UnitStatus::Untranslated
        }
    } else {
        UnitStatus::Translated
    }
}

pub fn is_placeholder_only_text(input: &str) -> bool {
    let token_re = Regex::new(r"(\[[^\[\]\n]+\]|\{[^{}\n]+\}|<[^<>\n]+>|%[0-9\.]*[sdif])").unwrap();
    let stripped = token_re.replace_all(input, "");
    let mut remain = String::new();
    for ch in stripped.chars() {
        let punctuation = "，。！？、；：,.!?:;\"'`~()（）【】[]{}<>《》-_/\\|+*=&#@";
        if !ch.is_whitespace() && !punctuation.contains(ch) {
            remain.push(ch);
        }
    }
    remain.is_empty()
}

fn find_first_quoted_span(line: &str) -> Option<(usize, usize, String)> {
    let bytes = line.as_bytes();
    let mut start = None;
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'"' && (i == 0 || bytes[i - 1] != b'\\') {
            if let Some(s) = start {
                let raw = &line[s + 1..i];
                let text = unescape_renpy(raw);
                return Some((s + 1, i, text));
            }
            start = Some(i);
        }
        i += 1;
    }
    None
}

pub fn parse_units(content: &str, target_language: &str) -> Vec<ParsedUnit> {
    let header_re =
        Regex::new(r"^\s*translate\s+([A-Za-z0-9_]+)\s+([A-Za-z0-9_]+)\s*:\s*$").unwrap();
    let old_re = Regex::new(r"^\s*old\s+").unwrap();
    let new_re = Regex::new(r"^\s*new\s+").unwrap();

    let mut units = Vec::new();
    let mut mode: Option<UnitKind> = None;
    let mut current_key = String::new();
    let mut in_target_lang = false;
    let target = normalize_language(target_language);
    let mut pending_comment_original: Option<String> = None;
    let mut pending_old: Option<String> = None;
    let mut seq = 0usize;
    let mut offset = 0usize;

    for (idx, raw_line) in content.split('\n').enumerate() {
        let line_no = (idx + 1) as i64;
        let line = raw_line;
        let trimmed = line.trim();

        if let Some(cap) = header_re.captures(trimmed) {
            let lang = normalize_language(&cap[1]);
            current_key = cap[2].to_string();
            in_target_lang =
                lang == target || (lang.contains("chinese") && target.contains("chinese"));
            mode = if current_key == "strings" {
                Some(UnitKind::Strings)
            } else {
                Some(UnitKind::Dialogue)
            };
            pending_comment_original = None;
            pending_old = None;
            offset += raw_line.len() + 1;
            continue;
        }

        if !in_target_lang || mode.is_none() {
            offset += raw_line.len() + 1;
            continue;
        }

        if trimmed.starts_with('#') {
            if let Some((_, _, txt)) = find_first_quoted_span(trimmed) {
                pending_comment_original = Some(txt);
            }
            offset += raw_line.len() + 1;
            continue;
        }

        match mode.as_ref().unwrap() {
            UnitKind::Dialogue => {
                if trimmed.is_empty() {
                    offset += raw_line.len() + 1;
                    continue;
                }
                if let Some((qs, qe, translated_text)) = find_first_quoted_span(line) {
                    seq += 1;
                    let original_text = pending_comment_original
                        .clone()
                        .unwrap_or_else(|| translated_text.clone());
                    let status = status_from(&original_text, &translated_text);
                    units.push(ParsedUnit {
                        sentence_id: format!("{}::{}", current_key, seq),
                        kind: UnitKind::Dialogue,
                        header_key: current_key.clone(),
                        line_no,
                        original_text,
                        translated_text,
                        status,
                        span_start: (offset + qs) as i64,
                        span_end: (offset + qe) as i64,
                    });
                    pending_comment_original = None;
                }
            }
            UnitKind::Strings => {
                if old_re.is_match(trimmed) {
                    pending_old = find_first_quoted_span(line).map(|(_, _, t)| t);
                } else if new_re.is_match(trimmed) {
                    if let Some(old_text) = pending_old.take() {
                        if let Some((qs, qe, translated_text)) = find_first_quoted_span(line) {
                            seq += 1;
                            let status = status_from(&old_text, &translated_text);
                            units.push(ParsedUnit {
                                sentence_id: format!("strings::{}", seq),
                                kind: UnitKind::Strings,
                                header_key: "strings".to_string(),
                                line_no,
                                original_text: old_text,
                                translated_text,
                                status,
                                span_start: (offset + qs) as i64,
                                span_end: (offset + qe) as i64,
                            });
                        }
                    }
                }
            }
        }

        offset += raw_line.len() + 1;
    }

    units
}

pub fn rebuild_content(raw_content: &str, replacements: &[(i64, i64, String)]) -> String {
    let mut out = raw_content.to_string();
    let mut sorted = replacements.to_vec();
    sorted.sort_by(|a, b| b.0.cmp(&a.0));
    for (start, end, new_text) in sorted {
        let escaped = escape_renpy(&new_text);
        let s = start as usize;
        let e = end as usize;
        if s <= e && e <= out.len() {
            out.replace_range(s..e, &escaped);
        }
    }
    out
}

pub fn escape_renpy(input: &str) -> String {
    input
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\t', "\\t")
}

pub fn unescape_renpy(input: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '\\' && i + 1 < chars.len() {
            match chars[i + 1] {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                c => {
                    out.push('\\');
                    out.push(c);
                }
            }
            i += 2;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::{is_placeholder_only_text, normalize_language, parse_units, rebuild_content};

    fn fixture_path(file: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("test-translate-files")
            .join(file)
    }

    #[test]
    fn language_aliases_are_loose_for_chinese() {
        assert_eq!(normalize_language("chinese"), "chinese");
        assert_eq!(normalize_language("Chinese"), "chinese");
        assert_eq!(normalize_language("schinese"), "chinese");
        assert_eq!(normalize_language("zh_cn"), "chinese");
        assert_eq!(normalize_language("zh-CN"), "chinese");
    }

    #[test]
    fn parse_real_files_extracts_units() {
        for name in ["E_katos.rpy", "E_Bull.rpy", "G_cg.rpy"] {
            let path = fixture_path(name);
            let content = fs::read_to_string(&path)
                .unwrap_or_else(|_| panic!("failed reading fixture {}", path.display()));
            let units = parse_units(&content, "chinese");
            assert!(
                !units.is_empty(),
                "expected parsed units from {}, got 0",
                name
            );
        }
    }

    #[test]
    fn rebuild_without_replacements_keeps_original_content() {
        let path = fixture_path("E_katos.rpy");
        let content = fs::read_to_string(&path)
            .unwrap_or_else(|_| panic!("failed reading fixture {}", path.display()));
        let rebuilt = rebuild_content(&content, &[]);
        assert_eq!(rebuilt, content);
    }

    #[test]
    fn placeholder_only_text_detection() {
        assert!(is_placeholder_only_text("[name]"));
        assert!(is_placeholder_only_text("{b}[name]{/b}"));
        assert!(is_placeholder_only_text("[name] %s"));
        assert!(!is_placeholder_only_text("[name] hello"));
    }
}
