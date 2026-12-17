import { enUS, vi as viLocale, zhCN } from 'date-fns/locale'
import vi from '../i18n/vi.json'
import zh from '../i18n/zh.json'

/* Lightweight i18n. Keys are the English source strings, so untranslated text
   falls back to English. The language is read once at start-up (from the
   persisted UI store, else Windows' language); changing it reloads the UI so
   module-level labels (menus, table columns) are re-evaluated too. */

export type Lang = 'en' | 'vi' | 'zh'
export const LANGS: { value: Lang; label: string }[] = [
  { value: 'en', label: 'English' },
  { value: 'vi', label: 'Tiếng Việt' },
  { value: 'zh', label: '简体中文' },
]

const DICTS: Record<Lang, Record<string, string>> = { en: {}, vi, zh }

export function detectLang(): Lang {
  const n = (navigator.language || 'en').toLowerCase()
  return n.startsWith('vi') ? 'vi' : n.startsWith('zh') ? 'zh' : 'en'
}

function initialLang(): Lang {
  try {
    const raw = localStorage.getItem('netra.ui')
    const l = raw ? (JSON.parse(raw) as { state?: { language?: unknown } }).state?.language : undefined
    if (l === 'en' || l === 'vi' || l === 'zh') return l
  } catch {
    /* corrupt storage: fall back to detection */
  }
  return detectLang()
}

export const lang: Lang = initialLang()

/** Translate an English source string; `{name}` placeholders are filled from `vars`. */
export function t(s: string, vars?: Record<string, string | number>): string {
  let out = DICTS[lang][s] ?? s
  if (vars) for (const [k, v] of Object.entries(vars)) out = out.replaceAll(`{${k}}`, String(v))
  return out
}

/** date-fns locale for the active language. */
export const dateLocale = lang === 'vi' ? viLocale : lang === 'zh' ? zhCN : enUS
