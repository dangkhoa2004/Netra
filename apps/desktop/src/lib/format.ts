const UNITS = ['B', 'KB', 'MB', 'GB', 'TB'] as const

/** Binary units (1 KB = 1024 B), matching Windows Explorer. */
export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return '—'
  let v = bytes
  let i = 0
  while (v >= 1024 && i < UNITS.length - 1) {
    v /= 1024
    i++
  }
  if (i === 0) return `${Math.round(v)} B`
  return `${v >= 100 ? v.toFixed(0) : v.toFixed(1)} ${UNITS[i]}`
}

export function formatRate(bytesPerSecond: number): string {
  return `${formatBytes(bytesPerSecond)}/s`
}

/** 6h 24m · 52m · 45s */
export function formatDuration(ms: number): string {
  if (!Number.isFinite(ms) || ms < 0) return '—'
  const totalSec = Math.floor(ms / 1000)
  const h = Math.floor(totalSec / 3600)
  const m = Math.floor((totalSec % 3600) / 60)
  const s = totalSec % 60
  if (h > 0) return `${h}h ${String(m).padStart(2, '0')}m`
  if (m > 0) return `${m}m`
  return `${s}s`
}

/** Brackets IPv6 so "addr:port" stays unambiguous. */
export function formatEndpoint(address: string, port: number): string {
  return address.includes(':') ? `[${address}]:${port}` : `${address}:${port}`
}

const TCP_STATES: Record<number, string> = {
  1: 'Closed',
  2: 'Listen',
  3: 'SYN sent',
  4: 'SYN received',
  5: 'Established',
  6: 'FIN wait 1',
  7: 'FIN wait 2',
  8: 'Close wait',
  9: 'Closing',
  10: 'Last ACK',
  11: 'Time wait',
  12: 'Delete TCB',
}

export function tcpStateLabel(state: number): string {
  return TCP_STATES[state] ?? 'Unknown'
}
