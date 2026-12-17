import { format } from 'date-fns'
import { useMemo } from 'react'
import { Card } from '../../components/ui/card'
import { EmptyState as Empty } from '../../components/ui/states'
import { formatDuration } from '../../lib/format'
import type { Overview } from '../../lib/ipc'
import type { TimeRange } from '../../lib/range'
import { dateLocale, t } from '../../lib/i18n'

const LANES = 6

/** One lane per top app; each session is a positioned bar across the range. */
export function UsageTimeline({ sessions, range }: { sessions: Overview['sessions']; range: TimeRange }) {
  const lanes = useMemo(() => {
    const totals = new Map<number, { name: string; ms: number }>()
    for (const s of sessions) {
      const t = totals.get(s.application_id) ?? { name: s.display_name, ms: 0 }
      t.ms += s.ended_at - s.started_at
      totals.set(s.application_id, t)
    }
    const top = [...totals.entries()].sort((a, b) => b[1].ms - a[1].ms).slice(0, LANES)
    return top.map(([id, t]) => ({ id, ...t, sessions: sessions.filter((s) => s.application_id === id) }))
  }, [sessions])

  const span = range.to - range.from
  const ticks = [0, 0.25, 0.5, 0.75, 1].map((f) => range.from + f * span)
  const tickFmt = span <= 36 * 3_600_000 ? 'HH:mm' : 'MMM d'

  return (
    <Card title={t('Usage timeline')}>
      {lanes.length === 0 ? (
        <Empty>{t('No sessions in this period.')}</Empty>
      ) : (
        <div className="flex flex-col gap-1.5">
          {lanes.map((lane) => (
            <div key={lane.id} className="grid grid-cols-[140px_1fr_64px] items-center gap-3 text-[14px]">
              <span className="truncate text-fg-2">{lane.name}</span>
              <div className="relative h-5 rounded bg-elevated/60">
                {lane.sessions.map((s, i) => {
                  const left = ((s.started_at - range.from) / span) * 100
                  const width = Math.max(0.15, ((s.ended_at - s.started_at) / span) * 100)
                  return (
                    <div
                      key={i}
                      className="absolute inset-y-0.5 rounded-sm bg-primary/75"
                      style={{ left: `${left}%`, width: `${width}%` }}
                      title={`${lane.name}: ${format(s.started_at, 'HH:mm', { locale: dateLocale })}–${format(s.ended_at, 'HH:mm', { locale: dateLocale })} (${formatDuration(s.ended_at - s.started_at)})`}
                    />
                  )
                })}
              </div>
              <span className="text-right text-fg-3">{formatDuration(lane.ms)}</span>
            </div>
          ))}
          <div className="grid grid-cols-[140px_1fr_64px] gap-3 text-[12px] text-fg-3" aria-hidden>
            <span />
            <div className="flex justify-between">
              {ticks.map((t) => (
                <span key={t}>{format(t, tickFmt, { locale: dateLocale })}</span>
              ))}
            </div>
            <span />
          </div>
        </div>
      )}
    </Card>
  )
}
