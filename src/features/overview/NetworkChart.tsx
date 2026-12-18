import { format } from 'date-fns'
import { Area, AreaChart, CartesianGrid, ResponsiveContainer, Tooltip, XAxis, YAxis } from 'recharts'
import { Card } from '../../components/ui/card'
import { EmptyState as Empty } from '../../components/ui/states'
import { formatBytes } from '../../lib/format'
import type { Overview } from '../../lib/ipc'
import type { TimeRange } from '../../lib/range'
import { dateLocale, t } from '../../lib/i18n'

export function NetworkChart({ points, range }: { points: Overview['network_series']; range: TimeRange }) {
  const span = range.to - range.from
  const fmt = span <= 36 * 3_600_000 ? 'HH:mm' : 'MMM d'
  const totalDown = points.reduce((s, p) => s + p.bytes_recv, 0)
  const totalUp = points.reduce((s, p) => s + p.bytes_sent, 0)
  const peak = points.reduce<(typeof points)[number] | undefined>(
    (m, p) => (m === undefined || p.bytes_recv > m.bytes_recv ? p : m),
    undefined,
  )

  return (
    <Card title={t('Network activity')}>
      {points.length === 0 ? (
        <Empty>{t('No measured traffic in this period.')}</Empty>
      ) : (
        <>
          {/* Text summary for screen readers and quick reading. */}
          <p className="mb-2 text-[13px] text-fg-3">
            ↓ {formatBytes(totalDown)} · ↑ {formatBytes(totalUp)}
            {peak &&
              ` · busiest: ${format(peak.bucket_start, fmt, { locale: dateLocale })} (↓ ${formatBytes(peak.bytes_recv)})`}
          </p>
          <div className="h-56" aria-hidden>
            <ResponsiveContainer width="100%" height="100%">
              <AreaChart data={points} margin={{ top: 4, right: 8, bottom: 0, left: 8 }}>
                <CartesianGrid stroke="var(--color-border)" strokeDasharray="3 3" vertical={false} />
                <XAxis
                  dataKey="bucket_start"
                  type="number"
                  domain={[range.from, range.to]}
                  tickFormatter={(t: number) => format(t, fmt, { locale: dateLocale })}
                  stroke="var(--color-fg-3)"
                  fontSize={11}
                />
                <YAxis
                  tickFormatter={(v: number) => formatBytes(v)}
                  stroke="var(--color-fg-3)"
                  fontSize={11}
                  width={64}
                />
                <Tooltip
                  contentStyle={{
                    background: 'var(--color-elevated)',
                    border: '1px solid var(--color-border)',
                    borderRadius: 8,
                  }}
                  labelFormatter={(t) => format(Number(t), 'MMM d, HH:mm', { locale: dateLocale })}
                  formatter={(v, name) => [
                    formatBytes(Number(v)),
                    name === 'bytes_recv' ? t('Download') : t('Upload'),
                  ]}
                />
                <Area
                  type="monotone"
                  dataKey="bytes_recv"
                  stroke="var(--color-primary)"
                  fill="var(--color-primary)"
                  fillOpacity={0.15}
                  isAnimationActive={false}
                />
                <Area
                  type="monotone"
                  dataKey="bytes_sent"
                  stroke="var(--color-secondary)"
                  fill="var(--color-secondary)"
                  fillOpacity={0.1}
                  isAnimationActive={false}
                />
              </AreaChart>
            </ResponsiveContainer>
          </div>
        </>
      )}
    </Card>
  )
}
