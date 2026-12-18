import { describe, expect, it } from 'vitest'
import { formatBytes, formatDuration, formatEndpoint, tcpStateLabel } from './format'
import { dayRange, presetRange } from './range'

describe('formatBytes', () => {
  it('uses binary units', () => {
    expect(formatBytes(0)).toBe('0 B')
    expect(formatBytes(1023)).toBe('1023 B')
    expect(formatBytes(1024)).toBe('1.0 KB')
    expect(formatBytes(12.8 * 1024 ** 3)).toBe('12.8 GB')
    expect(formatBytes(150 * 1024 ** 2)).toBe('150 MB')
    expect(formatBytes(-1)).toBe('—')
  })
})

describe('formatDuration', () => {
  it('formats hours, minutes, seconds', () => {
    expect(formatDuration((6 * 3600 + 24 * 60) * 1000)).toBe('6h 24m')
    expect(formatDuration(52 * 60 * 1000)).toBe('52m')
    expect(formatDuration(45_000)).toBe('45s')
  })
})

describe('formatEndpoint', () => {
  it('brackets IPv6', () => {
    expect(formatEndpoint('142.250.1.1', 443)).toBe('142.250.1.1:443')
    expect(formatEndpoint('2607:6bc0::10', 443)).toBe('[2607:6bc0::10]:443')
  })
})

describe('tcpStateLabel', () => {
  it('maps MIB states', () => {
    expect(tcpStateLabel(5)).toBe('Established')
    expect(tcpStateLabel(99)).toBe('Unknown')
  })
})

describe('ranges', () => {
  it('today covers local midnight to now', () => {
    const now = new Date(2026, 11, 17, 14, 30)
    const r = presetRange('today', now)
    expect(new Date(r.from).getHours()).toBe(0)
    expect(r.to).toBe(now.getTime())
  })
  it('a local day is 23-25 hours long across DST', () => {
    const r = dayRange(new Date(2026, 2, 29, 12))
    const hours = (r.to - r.from) / 3_600_000
    expect(hours).toBeGreaterThanOrEqual(23)
    expect(hours).toBeLessThanOrEqual(25)
  })
})

describe('custom ranges', () => {
  const now = new Date(2026, 11, 17, 12)
  it('validates', async () => {
    const { validateCustom } = await import('./range')
    expect(validateCustom('2026-12-01', '2026-12-10', now)).toBeNull()
    expect(validateCustom('2026-12-10', '2026-12-01', now)).toMatch(/before/)
    expect(validateCustom('2027-01-01', '2027-01-02', now)).toMatch(/future/)
    expect(validateCustom('2025-01-01', '2026-12-10', now)).toMatch(/400/)
    expect(validateCustom('2026-02-31', '2026-03-01', now)).toMatch(/both/)
  })
  it('resolves inclusive local days, capped at now', async () => {
    const { resolveSelection } = await import('./range')
    const r = resolveSelection({ kind: 'custom', from: '2026-12-16', to: '2026-12-17' }, now)
    expect(new Date(r.from).getDate()).toBe(16)
    expect(r.to).toBe(now.getTime())
    const past = resolveSelection({ kind: 'custom', from: '2026-12-01', to: '2026-12-01' }, now)
    expect((past.to - past.from) / 3_600_000).toBe(24)
  })
})

describe('edgesFor', () => {
  it('hourly for a day, starting at range start and ending at range end', async () => {
    const { edgesFor } = await import('./range')
    const from = new Date(2026, 11, 17, 0, 0).getTime()
    const to = new Date(2026, 11, 17, 14, 30).getTime()
    const { edges, unit } = edgesFor({ from, to })
    expect(unit).toBe('hour')
    expect(edges[0]).toBe(from)
    expect(edges.at(-1)).toBe(to)
    expect(edges.length).toBe(16) // 00..14 + 14:30
  })
  it('daily for 7 days, local midnights', async () => {
    const { edgesFor } = await import('./range')
    const from = new Date(2026, 11, 11).getTime()
    const to = new Date(2026, 11, 17, 9).getTime()
    const { edges, unit } = edgesFor({ from, to })
    expect(unit).toBe('day')
    expect(edges.length).toBe(8)
    expect(edges.slice(0, -1).every((e) => new Date(e).getHours() === 0)).toBe(true)
  })
})
