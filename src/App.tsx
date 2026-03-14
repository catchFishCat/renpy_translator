import { useEffect, useMemo, useRef, useState, type CSSProperties } from 'react'
import { open, save } from '@tauri-apps/api/dialog'
import ReactMarkdown from 'react-markdown'
import { api } from './lib/api'
import type {
  GlossaryHit,
  ReferenceCardResult,
  Settings,
  TranslationUnit,
} from './lib/types'

const isPlaceholderOnlyText = (input: string): boolean => {
  const tokenPattern = /(\[[^\[\]\n]+\]|\{[^{}\n]+\}|<[^<>\n]+>|%[0-9.]*[sdif])/g
  const stripped = input.replace(tokenPattern, '')
  const punctuation = '，。！？、；：,.!?:;"\'`~()（）【】[]{}<>《》-_/\\|+*=&#@'
  const remain = Array.from(stripped).filter(
    (ch) => !/\s/.test(ch) && !punctuation.includes(ch),
  )
  return remain.length === 0
}

function App() {
  const [settings, setSettings] = useState<Settings | null>(null)
  const [showSettings, setShowSettings] = useState(true)
  const [fileId, setFileId] = useState<number | null>(null)
  const [units, setUnits] = useState<TranslationUnit[]>([])
  const [selectedIndex, setSelectedIndex] = useState(0)
  const [analysisByUnit, setAnalysisByUnit] = useState<Record<number, string>>({})
  const [hits, setHits] = useState<GlossaryHit[]>([])
  const [cardsByUnit, setCardsByUnit] = useState<Record<number, ReferenceCardResult[]>>({})
  const [uiError, setUiError] = useState('')
  const [newGlossarySource, setNewGlossarySource] = useState('')
  const [newGlossaryTarget, setNewGlossaryTarget] = useState('')
  const [expandPrev, setExpandPrev] = useState(true)
  const [expandNext, setExpandNext] = useState(true)
  const [leftWidth, setLeftWidth] = useState(300)
  const [rightWidth, setRightWidth] = useState(360)
  const [theme, setTheme] = useState<'light' | 'dark'>('light')
  const timerRef = useRef<number | null>(null)
  const dragRef = useRef<null | 'left' | 'right'>(null)
  const rowRefs = useRef<Record<number, HTMLButtonElement | null>>({})

  const current = units[selectedIndex]

  useEffect(() => {
    ;(async () => {
      const s = await api.getSettings()
      setSettings(s)
    })().catch((err) => setUiError(String(err)))
  }, [])

  useEffect(() => {
    if (!settings || !fileId || !current) {
      return
    }
    if (timerRef.current) {
      window.clearTimeout(timerRef.current)
    }

    timerRef.current = window.setTimeout(async () => {
      try {
        const enabledModels = settings.reference_models.filter((m) => m.enabled)
        const [newHits, cachedAnalysis, cachedRefs] = await Promise.all([
          api.glossaryHits(fileId, current.id),
          api.cachedAnalysis(fileId, current.id),
          api.cachedReferences(fileId, current.id),
        ])

        setHits(newHits)
        if (cachedAnalysis) {
          setAnalysisByUnit((prev) => ({ ...prev, [current.id]: cachedAnalysis }))
        }
        if (cachedRefs.length > 0) {
          setCardsByUnit((prev) => ({ ...prev, [current.id]: cachedRefs }))
        }

        const cachedRefNames = new Set(cachedRefs.map((r) => r.model_name))
        const missingRefModels = enabledModels.filter((m) => !cachedRefNames.has(m.name))

        if (!cachedAnalysis) {
          const analysisText = await api.analysis(fileId, current.id)
          setAnalysisByUnit((prev) => ({ ...prev, [current.id]: analysisText }))
        }

        if (missingRefModels.length > 0) {
          const loadingCards: ReferenceCardResult[] = missingRefModels.map((m) => ({
            model_name: m.name,
            state: 'loading',
            text: '',
            error: '',
          }))
          setCardsByUnit((prev) => ({
            ...prev,
            [current.id]: [
              ...cachedRefs,
              ...loadingCards,
            ],
          }))
          const cards = await api.references(fileId, current.id, false)
          setCardsByUnit((prev) => ({ ...prev, [current.id]: cards }))
        }

        const prefetchCount = settings.prefetch_count || 3
        for (let i = 1; i <= prefetchCount; i += 1) {
          for (const idx of [selectedIndex + i, selectedIndex - i]) {
            if (idx < 0 || idx >= units.length) continue
            const targetUnit = units[idx]

            const [prefetchedAnalysis, prefetchedRefs] = await Promise.all([
              api.cachedAnalysis(fileId, targetUnit.id),
              api.cachedReferences(fileId, targetUnit.id),
            ])

            if (prefetchedAnalysis) {
              setAnalysisByUnit((prev) => ({ ...prev, [targetUnit.id]: prefetchedAnalysis }))
            } else {
              void api.analysis(fileId, targetUnit.id).then((analysisText) => {
                setAnalysisByUnit((prev) => ({ ...prev, [targetUnit.id]: analysisText }))
              })
            }

            const prefetchedNames = new Set(prefetchedRefs.map((r) => r.model_name))
            const missingPrefetchModels = enabledModels.filter((m) => !prefetchedNames.has(m.name))
            if (prefetchedRefs.length > 0) {
              setCardsByUnit((prev) => ({ ...prev, [targetUnit.id]: prefetchedRefs }))
            }
            if (missingPrefetchModels.length > 0) {
              void api.references(fileId, targetUnit.id, false).then((cards) => {
                setCardsByUnit((prev) => ({ ...prev, [targetUnit.id]: cards }))
              })
            }
          }
        }
      } catch (err) {
        setUiError(String(err))
      }
    }, (settings.debounce_seconds || 3) * 1000)

    return () => {
      if (timerRef.current) {
        window.clearTimeout(timerRef.current)
      }
    }
  }, [settings, fileId, selectedIndex, units, current])

  useEffect(() => {
    document.body.classList.toggle('theme-dark', theme === 'dark')
    return () => {
      document.body.classList.remove('theme-dark')
    }
  }, [theme])

  useEffect(() => {
    const handleMove = (event: MouseEvent) => {
      if (!dragRef.current) return
      if (dragRef.current === 'left') {
        const next = Math.min(Math.max(event.clientX, 240), 520)
        setLeftWidth(next)
      } else {
        const next = Math.min(Math.max(window.innerWidth - event.clientX, 280), 620)
        setRightWidth(next)
      }
    }
    const handleUp = () => {
      dragRef.current = null
      document.body.style.cursor = ''
      document.body.style.userSelect = ''
    }
    window.addEventListener('mousemove', handleMove)
    window.addEventListener('mouseup', handleUp)
    return () => {
      window.removeEventListener('mousemove', handleMove)
      window.removeEventListener('mouseup', handleUp)
    }
  }, [])

  useEffect(() => {
    const currentUnit = units[selectedIndex]
    if (!currentUnit) return
    const rowEl = rowRefs.current[currentUnit.id]
    if (rowEl) {
      rowEl.scrollIntoView({ block: 'center', behavior: 'smooth' })
    }
  }, [selectedIndex, units])

  const analysisText = current ? analysisByUnit[current.id] || '' : ''
  const markdownText = useMemo(() => analysisText, [analysisText])

  const untranslatedCount = useMemo(
    () => units.filter((u) => u.status === 'untranslated').length,
    [units],
  )

  const contextPrev = units.slice(Math.max(0, selectedIndex - 2), selectedIndex)
  const contextNext = units.slice(selectedIndex + 1, Math.min(units.length, selectedIndex + 3))

  const handleImport = async () => {
    try {
      setUiError('')
      if (!settings) return
      const selected = await open({
        multiple: false,
        filters: [{ name: 'RenPy Script', extensions: ['rpy'] }],
      })
      if (!selected || typeof selected !== 'string') return
      const result = await api.importFromDisk(selected, settings.target_language)
      const importedUnits = await api.getUnits(result.file_id)
      setFileId(result.file_id)
      setUnits(importedUnits)
      setSelectedIndex(0)
      setAnalysisByUnit({})
    } catch (err) {
      setUiError(String(err))
    }
  }

  const handleExport = async () => {
    try {
      setUiError('')
      if (!fileId) return
      const outputPath = await save({
        filters: [{ name: 'RenPy Script', extensions: ['rpy'] }],
        defaultPath: 'translated.rpy',
      })
      if (!outputPath || typeof outputPath !== 'string') return
      await api.exportToDisk(fileId, outputPath)
    } catch (err) {
      setUiError(String(err))
    }
  }

  const handleImportGlossaryCsv = async () => {
    try {
      setUiError('')
      const selected = await open({
        multiple: false,
        filters: [{ name: 'CSV', extensions: ['csv'] }],
      })
      if (!selected || typeof selected !== 'string') return
      await api.importGlossaryCsv(selected)
    } catch (err) {
      setUiError(String(err))
    }
  }

  const saveCurrentTranslation = async (value: string) => {
    if (!current) return
    await api.updateTranslation(current.id, value)
    setUnits((prev) =>
      prev.map((u) =>
        u.id === current.id
          ? {
              ...u,
              translated_text: value,
              status:
                value.trim().length === 0
                  ? 'untranslated'
                  : value === u.original_text
                    ? isPlaceholderOnlyText(u.original_text)
                      ? 'translated'
                      : 'untranslated'
                    : 'translated',
            }
          : u,
      ),
    )
  }

  const refreshCurrentCards = async () => {
    if (!fileId || !current) return
    const cards = await api.references(fileId, current.id, true)
    setCardsByUnit((prev) => ({ ...prev, [current.id]: cards }))
  }

  const copySettings = async () => {
    if (!settings) return
    await navigator.clipboard.writeText(JSON.stringify(settings, null, 2))
  }

  const pasteSettings = async () => {
    const raw = await navigator.clipboard.readText()
    const parsed = JSON.parse(raw) as Settings
    setSettings(parsed)
  }

  const layoutStyle: CSSProperties = {
    '--left-width': `${leftWidth}px`,
    '--right-width': `${rightWidth}px`,
  } as CSSProperties

  return (
    <div
      className="layout"
      data-theme={theme}
      style={layoutStyle}
    >
      <aside className="panel left-panel">
        <h2>Renpy 翻译器</h2>
        <button type="button" onClick={() => setTheme(theme === 'light' ? 'dark' : 'light')}>
          {theme === 'light' ? '切换深色' : '切换浅色'}
        </button>
        <button type="button" onClick={handleImport}>导入文件</button>
        <button type="button" onClick={handleExport} disabled={!fileId}>导出文件</button>

        <h3>设置</h3>
        <button type="button" onClick={() => setShowSettings((v) => !v)}>
          {showSettings ? '收起设置' : '展开设置'}
        </button>

        <p className="meta">总条目：{units.length}</p>
        <p className="meta">已翻译：<span className="count-translated">{units.length - untranslatedCount}</span></p>
        <p className="meta">未翻译：<span className="count-untranslated">{untranslatedCount}</span></p>
        {uiError && <p className="error">{uiError}</p>}

        {showSettings && settings && (
          <div className="settings-block">
            <h4>API 管理（词义解析模型）</h4>
            <input
              value={settings.analysis_model.name}
              onChange={(e) =>
                setSettings({
                  ...settings,
                  analysis_model: { ...settings.analysis_model, name: e.target.value },
                })
              }
              placeholder="模型别名"
            />
            <input
              value={settings.analysis_model.model}
              onChange={(e) =>
                setSettings({
                  ...settings,
                  analysis_model: { ...settings.analysis_model, model: e.target.value },
                })
              }
              placeholder="模型名称"
            />
            <input
              value={settings.analysis_model.base_url}
              onChange={(e) =>
                setSettings({
                  ...settings,
                  analysis_model: { ...settings.analysis_model, base_url: e.target.value },
                })
              }
              placeholder="Base URL"
            />
            <input
              value={settings.analysis_model.api_key}
              onChange={(e) =>
                setSettings({
                  ...settings,
                  analysis_model: { ...settings.analysis_model, api_key: e.target.value },
                })
              }
              placeholder="API Key"
            />

            <h4>参考翻译模型（可多个）</h4>
            {settings.reference_models.map((m, idx) => (
              <div className="model-card" key={`${m.name}-${idx}`}>
                <input
                  value={m.name}
                  onChange={(e) => {
                    const next = [...settings.reference_models]
                    next[idx] = { ...m, name: e.target.value }
                    setSettings({ ...settings, reference_models: next })
                  }}
                  placeholder="模型别名"
                />
                <input
                  value={m.model}
                  onChange={(e) => {
                    const next = [...settings.reference_models]
                    next[idx] = { ...m, model: e.target.value }
                    setSettings({ ...settings, reference_models: next })
                  }}
                  placeholder="模型名称"
                />
                <input
                  value={m.base_url}
                  onChange={(e) => {
                    const next = [...settings.reference_models]
                    next[idx] = { ...m, base_url: e.target.value }
                    setSettings({ ...settings, reference_models: next })
                  }}
                  placeholder="Base URL"
                />
                <input
                  value={m.api_key}
                  onChange={(e) => {
                    const next = [...settings.reference_models]
                    next[idx] = { ...m, api_key: e.target.value }
                    setSettings({ ...settings, reference_models: next })
                  }}
                  placeholder="API Key"
                />
                <label>
                  <input
                    type="checkbox"
                    checked={m.enabled}
                    onChange={(e) => {
                      const next = [...settings.reference_models]
                      next[idx] = { ...m, enabled: e.target.checked }
                      setSettings({ ...settings, reference_models: next })
                    }}
                  />
                  启用
                </label>
                <button
                  type="button"
                  onClick={() => {
                    const next = settings.reference_models.filter((_, i) => i !== idx)
                    setSettings({ ...settings, reference_models: next })
                  }}
                >
                  删除该模型
                </button>
              </div>
            ))}
            <button
              type="button"
              onClick={() =>
                setSettings({
                  ...settings,
                  reference_models: [
                    ...settings.reference_models,
                    {
                      name: '新模型',
                      model: 'gpt-4o-mini',
                      base_url: 'https://api.openai.com/v1',
                      api_key: '',
                      enabled: true,
                    },
                  ],
                })
              }
            >
              新增参考模型
            </button>

            <h4>语言设置</h4>
            <div className="language-settings">
              <div className="language-row">
                <label>
                  源语言:
                  <select
                    value={settings.source_language}
                    onChange={(e) =>
                      setSettings({ ...settings, source_language: e.target.value })
                    }
                  >
                    <option value="english">English</option>
                    <option value="chinese">中文</option>
                    <option value="japanese">日文</option>
                  </select>
                </label>
              </div>
              <div className="language-row">
                <label>
                  目标语言:
                  <select
                    value={settings.target_language}
                    onChange={(e) =>
                      setSettings({ ...settings, target_language: e.target.value })
                    }
                  >
                    <option value="english">English</option>
                    <option value="chinese">中文</option>
                    <option value="japanese">日文</option>
                  </select>
                </label>
              </div>
            </div>

            <button type="button" onClick={() => api.saveSettings(settings)}>
              保存设置
            </button>
            <button type="button" onClick={() => void copySettings()}>
              一键复制设置
            </button>
            <button type="button" onClick={() => void pasteSettings()}>
              一键粘贴设置
            </button>

            <h4>词表导入</h4>
            <button type="button" onClick={() => void handleImportGlossaryCsv()}>
              导入 CSV（第一列原文，第二列中文）
            </button>
            <div className="glossary-add">
              <input
                value={newGlossarySource}
                onChange={(e) => setNewGlossarySource(e.target.value)}
                placeholder="英文词条"
              />
              <input
                value={newGlossaryTarget}
                onChange={(e) => setNewGlossaryTarget(e.target.value)}
                placeholder="中文固定译法"
              />
              <button
                type="button"
                onClick={async () => {
                  try {
                    await api.addGlossary(newGlossarySource.trim(), newGlossaryTarget.trim())
                    setNewGlossarySource('')
                    setNewGlossaryTarget('')
                  } catch (err) {
                    setUiError(String(err))
                  }
                }}
              >
                ADD
              </button>
            </div>

            <p className="meta">拖拽中间分隔线可调整左右边栏宽度</p>
          </div>
        )}
      </aside>

      <button
        type="button"
        className="resize-handle left-handle"
        aria-label="调整左侧栏宽度"
        onMouseDown={() => {
          dragRef.current = 'left'
          document.body.style.cursor = 'col-resize'
          document.body.style.userSelect = 'none'
        }}
      />

      <main className="panel center-panel">
        <section className="context-section">
          <div className="section-head">
            <h3>上文</h3>
            <button type="button" onClick={() => setExpandPrev((v) => !v)}>
              {expandPrev ? '折叠' : '展开'}
            </button>
          </div>
          {expandPrev && (
            <div className="context-list">
              {contextPrev.map((u) => (
                <button
                  type="button"
                  key={u.id}
                  className="context-item"
                  onClick={() => {
                    const idx = units.findIndex((x) => x.id === u.id)
                    if (idx >= 0) setSelectedIndex(idx)
                  }}
                >
                  <div>{u.sentence_id}</div>
                  <div>{u.original_text}</div>
                  <div>{u.translated_text}</div>
                </button>
              ))}
            </div>
          )}
        </section>

        <section className="translation-section">
          <h3>翻译中</h3>
          <textarea readOnly value={current?.original_text ?? ''} />
          <textarea
            value={current?.translated_text ?? ''}
            onChange={(e) => void saveCurrentTranslation(e.target.value)}
            placeholder="在这里输入翻译"
          />
          <div className="nav-row">
            <button
              type="button"
              onClick={async () => {
                if (!fileId) return
                const idx = await api.recentUntranslated(fileId, selectedIndex)
                if (typeof idx === 'number') setSelectedIndex(idx)
              }}
            >
              最近未翻译
            </button>
            <button
              type="button"
              disabled={selectedIndex <= 0}
              onClick={() => setSelectedIndex((n) => Math.max(0, n - 1))}
            >
              上一条
            </button>
            <button
              type="button"
              disabled={selectedIndex >= units.length - 1}
              onClick={() => setSelectedIndex((n) => Math.min(units.length - 1, n + 1))}
            >
              下一条
            </button>
          </div>
        </section>

        <section className="context-section">
          <div className="section-head">
            <h3>下文</h3>
            <button type="button" onClick={() => setExpandNext((v) => !v)}>
              {expandNext ? '折叠' : '展开'}
            </button>
          </div>
          {expandNext && (
            <div className="context-list">
              {contextNext.map((u) => (
                <button
                  type="button"
                  key={u.id}
                  className="context-item"
                  onClick={() => {
                    const idx = units.findIndex((x) => x.id === u.id)
                    if (idx >= 0) setSelectedIndex(idx)
                  }}
                >
                  <div>{u.sentence_id}</div>
                  <div>{u.original_text}</div>
                  <div>{u.translated_text}</div>
                </button>
              ))}
            </div>
          )}
        </section>

        <section className="full-list">
          {units.map((u, idx) => (
            <button
              type="button"
              key={u.id}
              ref={(el) => {
                rowRefs.current[u.id] = el
              }}
              className={`unit-row ${idx === selectedIndex ? 'active' : ''}`}
              onClick={() => setSelectedIndex(idx)}
            >
              <span>{u.line_no}</span>
              <span>{u.original_text}</span>
              <span className={u.status === 'translated' ? 'status-translated' : 'status-untranslated'}>
                {u.status === 'translated' ? '已翻译' : '未翻译'}
              </span>
            </button>
          ))}
        </section>
      </main>

      <button
        type="button"
        className="resize-handle right-handle"
        aria-label="调整右侧栏宽度"
        onMouseDown={() => {
          dragRef.current = 'right'
          document.body.style.cursor = 'col-resize'
          document.body.style.userSelect = 'none'
        }}
      />

      <aside className="panel right-panel">
        <section>
          <h3>专有词表</h3>
          <div className="term-head">
            <span>英文</span>
            <span>中文</span>
          </div>
          {hits.map((h) => (
            <div className="term-row" key={h.source_term}>
              <span>{h.source_term}</span>
              <span>{h.target_term}</span>
            </div>
          ))}
        </section>

        <section className="analysis-section">
          <h3>词意解析</h3>
          <div className="markdown">
            <ReactMarkdown>{markdownText}</ReactMarkdown>
          </div>
        </section>

        <section>
          <div className="ref-head">
            <h3>参考翻译</h3>
            <button type="button" onClick={() => void refreshCurrentCards()}>刷新</button>
          </div>
          {(current ? cardsByUnit[current.id] || [] : []).map((card) => (
            <div className="ref-card" key={card.model_name}>
              <div className="ref-top">
                <strong>{card.model_name}</strong>
                <span>
                  {card.state === 'loading'
                    ? '加载中'
                    : card.state === 'timeout'
                      ? '超时'
                      : '已完成'}
                </span>
              </div>
              <p>{card.text || card.error}</p>
              <button
                type="button"
                disabled={!card.text || !current}
                onClick={() => void saveCurrentTranslation(card.text)}
              >
                采纳
              </button>
            </div>
          ))}
        </section>

      </aside>
    </div>
  )
}

export default App
