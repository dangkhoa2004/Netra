import { create } from 'zustand'
import { persist } from 'zustand/middleware'
import { detectLang, type Lang } from '../lib/i18n'
import type { RangeSelection } from '../lib/range'

export type ThemePref = 'dark' | 'light' | 'system'
export type Density = 'comfortable' | 'compact'
export type Accent = 'sky' | 'lavender' | 'purple' | 'pink' | 'mint'
export type Season = 'off' | 'christmas'

/** Transient UI preferences only. Data lives in TanStack Query. */
interface UiState {
  sidebarCollapsed: boolean
  toggleSidebar: () => void
  theme: ThemePref
  setTheme: (t: ThemePref) => void
  density: Density
  setDensity: (d: Density) => void
  accent: Accent
  setAccent: (a: Accent) => void
  season: Season
  setSeason: (s: Season) => void
  snowfall: boolean
  setSnowfall: (v: boolean) => void
  language: Lang
  setLanguage: (l: Lang) => void
  overviewRange: RangeSelection
  setOverviewRange: (r: RangeSelection) => void
  /** Per-page range (activity, applications, network, connections, app). */
  ranges: Record<string, RangeSelection>
  setRange: (page: string, r: RangeSelection) => void
}

export const useUi = create<UiState>()(
  persist(
    (set) => ({
      sidebarCollapsed: false,
      toggleSidebar: () => set((s) => ({ sidebarCollapsed: !s.sidebarCollapsed })),
      theme: 'dark',
      setTheme: (theme) => set({ theme }),
      density: 'comfortable',
      setDensity: (density) => set({ density }),
      accent: 'lavender',
      setAccent: (accent) => set({ accent }),
      season: 'off',
      setSeason: (season) => set({ season }),
      snowfall: true,
      setSnowfall: (snowfall) => set({ snowfall }),
      language: detectLang(),
      setLanguage: (language) => set({ language }),
      overviewRange: { kind: 'preset', preset: 'today' },
      setOverviewRange: (overviewRange) => set({ overviewRange }),
      ranges: {},
      setRange: (page, r) => set((s) => ({ ranges: { ...s.ranges, [page]: r } })),
    }),
    {
      name: 'netra.ui',
      version: 1,
      // v0 stored overviewRange as a bare preset string.
      migrate: (old, version) => {
        const s = (old ?? {}) as Record<string, unknown>
        if (version < 1 && typeof s.overviewRange === 'string') {
          s.overviewRange = { kind: 'preset', preset: s.overviewRange }
        }
        return s as unknown as UiState
      },
    },
  ),
)
