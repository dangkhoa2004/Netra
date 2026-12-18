import { addDays, addHours, format, startOfDay, startOfHour, subDays } from 'date-fns'
import { t as tr } from './i18n'

/** Half-open [from, to) in UTC epoch ms; days follow the user's local time zone. */
export interface TimeRange {
  from: number
  to: number
}

export type RangePreset = 'today' | 'yesterday' | '7d' | '30d'

export const RANGE_LABELS: Record<RangePreset, string> = {
  today: tr('Today'),
  yesterday: tr('Yesterday'),
  '7d': tr('Last 7 days'),
  '30d': tr('Last 30 days'),
}

/** One local calendar day (handles DST: may be 23 or 25 hours). */
export function dayRange(day: Date): TimeRange {
  const start = startOfDay(day)
  return { from: start.getTime(), to: addDays(start, 1).getTime() }
}

export function presetRange(p: RangePreset, now: Date = new Date()): TimeRange {
  const today = startOfDay(now)
  switch (p) {
    case 'today':
      return { from: today.getTime(), to: now.getTime() }
    case 'yesterday':
      return dayRange(subDays(today, 1))
    case '7d':
      return { from: subDays(today, 6).getTime(), to: now.getTime() }
    case '30d':
      return { from: subDays(today, 29).getTime(), to: now.getTime() }
  }
}

/** Chart bucket: 5 min for ≤ 1 day, 1 h for ≤ 7 days, else 1 day. */
export function bucketFor(r: TimeRange): number {
  const span = r.to - r.from
  if (span <= 86_400_000 + 3_600_000) return 5 * 60_000
  if (span <= 7 * 86_400_000 + 3_600_000) return 3_600_000
  return 86_400_000
}

/** What the user picked; custom dates are local `yyyy-MM-dd` (inclusive). */
export type RangeSelection =
  { kind: 'preset'; preset: RangePreset } | { kind: 'custom'; from: string; to: string }

export const MAX_RANGE_DAYS = 400

function parseLocalDate(s: string): Date | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(s)
  if (!m) return null
  const d = new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3]))
  return d.getMonth() === Number(m[2]) - 1 ? d : null // rejects 2026-02-31
}

/** Returns an error message, or null when the custom range is valid. */
export function validateCustom(from: string, to: string, now: Date = new Date()): string | null {
  const f = parseLocalDate(from)
  const t = parseLocalDate(to)
  if (!f || !t) return tr('Enter both dates.')
  if (f > t) return tr('Start date must be on or before end date.')
  if (f > now) return tr('Start date is in the future.')
  if ((t.getTime() - f.getTime()) / 86_400_000 + 1 > MAX_RANGE_DAYS)
    return `Ranges are limited to ${MAX_RANGE_DAYS} days.`
  return null
}

export function resolveSelection(sel: RangeSelection, now: Date = new Date()): TimeRange {
  if (sel.kind === 'preset') return presetRange(sel.preset, now)
  const f = parseLocalDate(sel.from)
  const t = parseLocalDate(sel.to)
  if (!f || !t || validateCustom(sel.from, sel.to, now)) return presetRange('today', now)
  const end = Math.min(addDays(startOfDay(t), 1).getTime(), now.getTime())
  return { from: startOfDay(f).getTime(), to: Math.max(end, startOfDay(f).getTime() + 1) }
}

export function isLiveRange(sel: RangeSelection, now: Date = new Date()): boolean {
  return resolveSelection(sel, now).to >= now.getTime() - 1000
}

export function describeSelection(sel: RangeSelection): string {
  if (sel.kind === 'preset') return RANGE_LABELS[sel.preset]
  const r = resolveSelection(sel)
  return `${format(r.from, 'MMM d')} – ${format(r.to - 1, 'MMM d, yyyy')}`
}

/**
 * Local bucket boundaries for charts: hourly when the range is ≤ 36 h,
 * otherwise local calendar days. First edge = range start, last = range end;
 * DST days naturally come out 23 or 25 hours long.
 */
export function edgesFor(r: TimeRange): { edges: number[]; unit: 'hour' | 'day' } {
  const hourly = r.to - r.from <= 36 * 3_600_000
  const edges = [r.from]
  let cursor = hourly ? addHours(startOfHour(r.from), 1) : addDays(startOfDay(r.from), 1)
  while (cursor.getTime() < r.to) {
    edges.push(cursor.getTime())
    cursor = hourly ? addHours(cursor, 1) : addDays(cursor, 1)
  }
  edges.push(r.to)
  return { edges, unit: hourly ? 'hour' : 'day' }
}
