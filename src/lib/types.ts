export type UnitStatus = 'untranslated' | 'translated'
export type UnitKind = 'dialogue' | 'strings'

export interface TranslationUnit {
  id: number
  file_id: number
  file_path: string
  sentence_id: string
  kind: UnitKind
  header_key: string
  line_no: number
  original_text: string
  translated_text: string
  status: UnitStatus
  span_start: number
  span_end: number
}

export interface ModelConfig {
  name: string
  model: string
  base_url: string
  api_key: string
  enabled: boolean
}

export interface Settings {
  analysis_model: ModelConfig
  reference_models: ModelConfig[]
  timeout_seconds: number
  debounce_seconds: number
  prefetch_count: number
  source_language: string
  target_language: string
}

export interface GlossaryEntry {
  id: number
  source_term: string
  target_term: string
}

export interface GlossaryHit {
  source_term: string
  target_term: string
}

export type CardState = 'loading' | 'completed' | 'timeout'

export interface ReferenceCardResult {
  model_name: string
  state: CardState
  text: string
  error: string
}

export interface ImportResult {
  file_id: number
  imported_count: number
}
