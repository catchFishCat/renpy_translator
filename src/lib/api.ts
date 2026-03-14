import { invoke } from '@tauri-apps/api/tauri'
import type {
  GlossaryEntry,
  GlossaryHit,
  ImportResult,
  ReferenceCardResult,
  Settings,
  TranslationUnit,
} from './types'

export const api = {
  getSettings: () => invoke<Settings>('get_settings_command'),
  saveSettings: (settings: Settings) => invoke<void>('save_settings_command', { settings }),
  importFromDisk: (filePath: string, targetLanguage: string) =>
    invoke<ImportResult>('import_from_disk', { filePath, targetLanguage }),
  getUnits: (fileId: number) =>
    invoke<TranslationUnit[]>('get_translation_units', { fileId }),
  updateTranslation: (id: number, translatedText: string) =>
    invoke<void>('update_translation_command', { id, translatedText }),
  exportToDisk: (fileId: number, outputPath: string) =>
    invoke<void>('export_to_disk', { fileId, outputPath }),
  listGlossary: () => invoke<GlossaryEntry[]>('get_glossary_command'),
  addGlossary: (sourceTerm: string, targetTerm: string) =>
    invoke<void>('add_glossary_command', {
      sourceTerm,
      targetTerm,
      source_term: sourceTerm,
      target_term: targetTerm,
    }),
  importGlossaryCsv: (filePath: string) =>
    invoke<number>('import_glossary_csv_command', { filePath }),
  deleteGlossary: (id: number) => invoke<void>('delete_glossary_command', { id }),
  glossaryHits: (fileId: number, unitId: number) =>
    invoke<GlossaryHit[]>('get_glossary_hits_command', { fileId, unitId }),
  analysis: (fileId: number, unitId: number) =>
    invoke<string>('request_analysis_command', { fileId, unitId }),
  cachedAnalysis: (fileId: number, unitId: number) =>
    invoke<string | null>('get_cached_analysis_command', { fileId, unitId }),
  references: (fileId: number, unitId: number, forceRefresh: boolean) =>
    invoke<ReferenceCardResult[]>('request_references_command', { fileId, unitId, forceRefresh }),
  cachedReferences: (fileId: number, unitId: number) =>
    invoke<ReferenceCardResult[]>('get_cached_references_command', { fileId, unitId }),
  recentUntranslated: (fileId: number, currentIndex: number) =>
    invoke<number | null>('get_recent_untranslated_index', { fileId, currentIndex }),
}
