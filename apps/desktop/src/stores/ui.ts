import { create } from 'zustand'
import { persist } from 'zustand/middleware'
import type { RangeSelection } from '../lib/range'

export type ThemePref = 'dark' | 'light' | 'system'
export type Density = 'comfortable' | 'compact'

/** Transient UI preferences only. Data lives in TanStack Query. */
interface UiState {
  sidebarCollapsed: boolean
  toggleSidebar: () => void
  theme: ThemePref
  setTheme: (t: ThemePref) => void
  density: Density
  setDensity: (d: Density) => void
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
