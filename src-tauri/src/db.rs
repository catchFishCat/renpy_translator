use anyhow::Result;
use once_cell::sync::Lazy;
use rusqlite::{params, Connection};
use std::sync::Mutex;

use crate::models::{
    GlossaryEntry, GlossaryHit, ImportedFile, Settings, TranslationUnit, UnitKind, UnitStatus,
};
use crate::parser::is_placeholder_only_text;

pub static DB: Lazy<Mutex<Connection>> = Lazy::new(|| {
    let conn = init_db().expect("failed to init db");
    Mutex::new(conn)
});

fn init_db() -> Result<Connection> {
    let base = dirs::data_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("renpy-translator");
    std::fs::create_dir_all(&base)?;
    let path = base.join("app.db");
    let conn = Connection::open(path)?;
    conn.execute_batch(
        r#"
CREATE TABLE IF NOT EXISTS files (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  file_path TEXT UNIQUE NOT NULL,
  raw_content TEXT NOT NULL,
  target_language TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS translation_units (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  file_id INTEGER NOT NULL,
  file_path TEXT NOT NULL,
  sentence_id TEXT NOT NULL,
  kind TEXT NOT NULL,
  header_key TEXT NOT NULL,
  line_no INTEGER NOT NULL,
  original_text TEXT NOT NULL,
  translated_text TEXT NOT NULL,
  status TEXT NOT NULL,
  span_start INTEGER NOT NULL,
  span_end INTEGER NOT NULL,
  UNIQUE(file_id, sentence_id)
);

CREATE TABLE IF NOT EXISTS settings (
  id INTEGER PRIMARY KEY CHECK(id = 1),
  payload TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS glossary (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  source_term TEXT UNIQUE NOT NULL,
  target_term TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS translation_cache (
  cache_key TEXT PRIMARY KEY,
  file_path TEXT NOT NULL,
  sentence_id TEXT NOT NULL,
  model_hash TEXT NOT NULL,
  text TEXT NOT NULL,
  created_at INTEGER NOT NULL
);
"#,
    )?;

    let count: i64 = conn.query_row("SELECT COUNT(*) FROM settings", [], |r| r.get(0))?;
    if count == 0 {
        let payload = serde_json::to_string(&Settings::default())?;
        conn.execute(
            "INSERT INTO settings (id, payload) VALUES (1, ?)",
            [payload],
        )?;
    }

    Ok(conn)
}

pub fn upsert_file(file_path: &str, raw_content: &str, target_language: &str) -> Result<i64> {
    let conn = DB.lock().unwrap();
    conn.execute(
        "INSERT INTO files (file_path, raw_content, target_language) VALUES (?, ?, ?)\
         ON CONFLICT(file_path) DO UPDATE SET raw_content = excluded.raw_content, target_language = excluded.target_language",
        params![file_path, raw_content, target_language],
    )?;
    let id = conn.query_row(
        "SELECT id FROM files WHERE file_path = ?",
        [file_path],
        |r| r.get(0),
    )?;
    Ok(id)
}

pub fn get_file(file_id: i64) -> Result<ImportedFile> {
    let conn = DB.lock().unwrap();
    let item = conn.query_row(
        "SELECT id, file_path, raw_content, target_language FROM files WHERE id = ?",
        [file_id],
        |r| {
            Ok(ImportedFile {
                id: r.get(0)?,
                file_path: r.get(1)?,
                raw_content: r.get(2)?,
                target_language: r.get(3)?,
            })
        },
    )?;
    Ok(item)
}

pub fn replace_units(file_id: i64, file_path: &str, units: &[TranslationUnit]) -> Result<()> {
    let conn = DB.lock().unwrap();
    conn.execute("DELETE FROM translation_units WHERE file_id = ?", [file_id])?;
    let mut stmt = conn.prepare(
        "INSERT INTO translation_units (file_id,file_path,sentence_id,kind,header_key,line_no,original_text,translated_text,status,span_start,span_end)\
         VALUES (?,?,?,?,?,?,?,?,?,?,?)",
    )?;
    for u in units {
        let kind = match u.kind {
            UnitKind::Dialogue => "dialogue",
            UnitKind::Strings => "strings",
        };
        let status = match u.status {
            UnitStatus::Untranslated => "untranslated",
            UnitStatus::Translated => "translated",
        };
        stmt.execute(params![
            file_id,
            file_path,
            u.sentence_id,
            kind,
            u.header_key,
            u.line_no,
            u.original_text,
            u.translated_text,
            status,
            u.span_start,
            u.span_end
        ])?;
    }
    Ok(())
}

pub fn get_units(file_id: i64) -> Result<Vec<TranslationUnit>> {
    let conn = DB.lock().unwrap();
    let mut stmt = conn.prepare(
        "SELECT id,file_id,file_path,sentence_id,kind,header_key,line_no,original_text,translated_text,status,span_start,span_end \
         FROM translation_units WHERE file_id = ? ORDER BY line_no, id",
    )?;
    let rows = stmt.query_map([file_id], |r| {
        let kind: String = r.get(4)?;
        let status: String = r.get(9)?;
        Ok(TranslationUnit {
            id: r.get(0)?,
            file_id: r.get(1)?,
            file_path: r.get(2)?,
            sentence_id: r.get(3)?,
            kind: if kind == "strings" {
                UnitKind::Strings
            } else {
                UnitKind::Dialogue
            },
            header_key: r.get(5)?,
            line_no: r.get(6)?,
            original_text: r.get(7)?,
            translated_text: r.get(8)?,
            status: if status == "translated" {
                UnitStatus::Translated
            } else {
                UnitStatus::Untranslated
            },
            span_start: r.get(10)?,
            span_end: r.get(11)?,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

pub fn update_unit_translation(id: i64, translated_text: &str) -> Result<()> {
    let conn = DB.lock().unwrap();
    let original: String = conn.query_row(
        "SELECT original_text FROM translation_units WHERE id = ?",
        [id],
        |r| r.get(0),
    )?;
    let status = if translated_text.trim().is_empty() {
        "untranslated"
    } else if translated_text == original {
        if is_placeholder_only_text(&original) {
            "translated"
        } else {
            "untranslated"
        }
    } else {
        "translated"
    };
    conn.execute(
        "UPDATE translation_units SET translated_text = ?, status = ? WHERE id = ?",
        params![translated_text, status, id],
    )?;
    Ok(())
}

pub fn get_settings() -> Result<Settings> {
    let conn = DB.lock().unwrap();
    let payload: String = conn.query_row("SELECT payload FROM settings WHERE id = 1", [], |r| {
        r.get(0)
    })?;
    Ok(serde_json::from_str(&payload)?)
}

pub fn save_settings(settings: &Settings) -> Result<()> {
    let conn = DB.lock().unwrap();
    let payload = serde_json::to_string(settings)?;
    conn.execute(
        "INSERT INTO settings (id,payload) VALUES (1, ?) ON CONFLICT(id) DO UPDATE SET payload = excluded.payload",
        [payload],
    )?;
    Ok(())
}

pub fn list_glossary() -> Result<Vec<GlossaryEntry>> {
    let conn = DB.lock().unwrap();
    let mut stmt =
        conn.prepare("SELECT id,source_term,target_term FROM glossary ORDER BY source_term")?;
    let rows = stmt.query_map([], |r| {
        Ok(GlossaryEntry {
            id: r.get(0)?,
            source_term: r.get(1)?,
            target_term: r.get(2)?,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

pub fn add_glossary(source_term: &str, target_term: &str) -> Result<()> {
    let conn = DB.lock().unwrap();
    conn.execute(
        "INSERT INTO glossary (source_term,target_term) VALUES (?, ?) ON CONFLICT(source_term) DO UPDATE SET target_term = excluded.target_term",
        params![source_term, target_term],
    )?;
    Ok(())
}

pub fn delete_glossary(id: i64) -> Result<()> {
    let conn = DB.lock().unwrap();
    conn.execute("DELETE FROM glossary WHERE id = ?", [id])?;
    Ok(())
}

pub fn glossary_hits(text: &str) -> Result<Vec<GlossaryHit>> {
    let entries = list_glossary()?;
    let lower = text.to_lowercase();
    let hits = entries
        .into_iter()
        .filter(|e| lower.contains(&e.source_term.to_lowercase()))
        .map(|e| GlossaryHit {
            source_term: e.source_term,
            target_term: e.target_term,
        })
        .collect();
    Ok(hits)
}

pub fn get_cache(cache_key: &str) -> Result<Option<String>> {
    let conn = DB.lock().unwrap();
    let mut stmt = conn.prepare("SELECT text FROM translation_cache WHERE cache_key = ?")?;
    let mut rows = stmt.query([cache_key])?;
    if let Some(row) = rows.next()? {
        let text: String = row.get(0)?;
        Ok(Some(text))
    } else {
        Ok(None)
    }
}

pub fn set_cache(
    cache_key: &str,
    file_path: &str,
    sentence_id: &str,
    model_hash: &str,
    text: &str,
) -> Result<()> {
    let conn = DB.lock().unwrap();
    conn.execute(
        "INSERT INTO translation_cache (cache_key,file_path,sentence_id,model_hash,text,created_at) VALUES (?,?,?,?,?,strftime('%s','now'))\
         ON CONFLICT(cache_key) DO UPDATE SET text = excluded.text, created_at = excluded.created_at",
        params![cache_key, file_path, sentence_id, model_hash, text],
    )?;
    Ok(())
}

pub fn clear_cache_by_key(cache_key: &str) -> Result<()> {
    let conn = DB.lock().unwrap();
    conn.execute(
        "DELETE FROM translation_cache WHERE cache_key = ?",
        [cache_key],
    )?;
    Ok(())
}
