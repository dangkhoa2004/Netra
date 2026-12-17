import { useMemo } from 'react'
import { edgesFor, isLiveRange, resolveSelection, type RangeSelection } from '../lib/range'
import { useUi } from '../stores/ui'

const DEFAULT: RangeSelection = { kind: 'preset', preset: 'today' }

/** Range state for a page plus derived local bucket edges. */
export function usePageRange(page: string, fallback: RangeSelection = DEFAULT) {
  const selection = useUi((s) => s.ranges[page]) ?? fallback
  const setRange = useUi((s) => s.setRange)
  const live = isLiveRange(selection)
  return {
    selection,
    setSelection: (r: RangeSelection) => setRange(page, r),
    live,
    /** Recomputed at fetch time so "today" keeps advancing. */
    resolve: () => {
      const range = resolveSelection(selection)
      return { range, ...edgesFor(range) }
    },
  }
}

/** Stable query key part for a selection. */
export function useRangeKey(selection: RangeSelection) {
  return useMemo(() => JSON.stringify(selection), [selection])
}
