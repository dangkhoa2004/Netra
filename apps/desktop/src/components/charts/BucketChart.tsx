import { format } from 'date-fns'
import { Bar, BarChart, CartesianGrid, ResponsiveContainer, Tooltip, XAxis, YAxis } from 'recharts'
import { formatBytes, formatDuration } from '../../lib/format'
import type { Bucket } from '../../lib/ipc'
import { EmptyState } from '../ui/states'
import { dateLocale, t } from '../../lib/i18n'

const tooltipStyle = {
  background: 'var(--color-elevated)',
  border: '1px solid var(--color-border)',
  borderRadius: 8,
  color: 'var(--color-fg)',
}

/** Bars per local hour/day for active time or download/upload, with a text summary. */
export function BucketChart({
  buckets,
  unit,
  mode,
  height = 220,
}: {
  buckets: Bucket[]
  unit: 'hour' | 'day'
  mode: 'usage' | 'network'
  height?: number
}) {
  const fmt = unit === 'hour' ? 'HH:mm' : 'MMM d'
  const total =
    mode === 'usage'
      ? buckets.reduce((s, b) => s + b.active_ms, 0)
      : buckets.reduce((s, b) => s + b.bytes_recv + b.bytes_sent, 0)
  if (total === 0)
    return (
      <EmptyState>
        {mode === 'usage' ? t('No active use in this period.') : t('No measured traffic in this period.')}
      </EmptyState>
    )

  const peak = buckets.reduce<Bucket | undefined>((m, b) => {
    const v = mode === 'usage' ? b.active_ms : b.bytes_recv + b.bytes_sent
    const mv = m === undefined ? -1 : mode === 'usage' ? m.active_ms : m.bytes_recv + m.bytes_sent
    return v > mv ? b : m
  }, undefined)
  const data = buckets.map((b) => ({ ...b, minutes: b.active_ms / 60_000 }))

  return (
    <div>
      <p className="mb-2 text-[13px] text-fg-3">
        {mode === 'usage'
          ? t('Total {v}', { v: formatDuration(total) })
          : `↓ ${formatBytes(buckets.reduce((s, b) => s + b.bytes_recv, 0))} · ↑ ${formatBytes(buckets.reduce((s, b) => s + b.bytes_sent, 0))}`}
        {peak &&
          ` · busiest ${unit === 'hour' ? 'hour' : 'day'}: ${format(peak.start, unit === 'hour' ? 'HH:mm' : 'EEE MMM d', { locale: dateLocale })}`}
      </p>
      <div style={{ height }} aria-hidden>
        <ResponsiveContainer width="100%" height="100%">
          <BarChart data={data} margin={{ top: 4, right: 8, bottom: 0, left: 8 }} barCategoryGap="20%">
            <CartesianGrid stroke="var(--color-border)" strokeDasharray="3 3" vertical={false} />
            <XAxis
              dataKey="start"
              tickFormatter={(t: number) => format(t, fmt, { locale: dateLocale })}
              stroke="var(--color-fg-3)"
              fontSize={11}
              minTickGap={16}
            />
            <YAxis
              stroke="var(--color-fg-3)"
              fontSize={11}
              width={56}
              tickFormatter={(v: number) => (mode === 'usage' ? `${Math.round(v)}m` : formatBytes(v))}
            />
            <Tooltip
              contentStyle={tooltipStyle}
              cursor={{ fill: 'var(--color-elevated)' }}
              labelFormatter={(t) =>
                format(Number(t), unit === 'hour' ? 'MMM d, HH:mm' : 'EEE, MMM d', { locale: dateLocale })
              }
              formatter={(v, name) =>
                mode === 'usage'
                  ? [formatDuration(Number(v) * 60_000), t('Active')]
                  : [formatBytes(Number(v)), name === 'bytes_recv' ? t('Download') : t('Upload')]
              }
            />
            {mode === 'usage' ? (
              <Bar
                dataKey="minutes"
                fill="var(--color-primary)"
                radius={[3, 3, 0, 0]}
                isAnimationActive={false}
              />
            ) : (
              <>
                <Bar dataKey="bytes_recv" stackId="n" fill="var(--color-primary)" isAnimationActive={false} />
                <Bar
                  dataKey="bytes_sent"
                  stackId="n"
                  fill="var(--color-secondary)"
                  radius={[3, 3, 0, 0]}
                  isAnimationActive={false}
                />
              </>
            )}
          </BarChart>
        </ResponsiveContainer>
      </div>
    </div>
  )
}
