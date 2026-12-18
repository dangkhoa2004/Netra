import { useQuery } from '@tanstack/react-query'
import { format, getISOWeek, getISOWeekYear } from 'date-fns'
import { useMemo, useState } from 'react'
import { Link } from 'react-router'
import {
  Bar,
  BarChart,
  CartesianGrid,
  Legend,
  Line,
  LineChart,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from 'recharts'
import { BucketChart } from '../../components/charts/BucketChart'
import { HostEvidence } from '../../components/HostEvidence'
import { Card, Page } from '../../components/ui/card'
import { DateRangeControl } from '../../components/ui/date-range'
import { Segmented } from '../../components/ui/form'
import { EmptyState, ErrorState, LoadingState } from '../../components/ui/states'
import { usePageRange, useRangeKey } from '../../hooks/useRange'
import { formatBytes, formatDuration } from '../../lib/format'
import { getAnalytics, type Analytics, type Bucket } from '../../lib/ipc'
import { dateLocale, t } from '../../lib/i18n'

const CAT = [
  'var(--color-cat-1)',
  'var(--color-cat-2)',
  'var(--color-cat-3)',
  'var(--color-cat-4)',
  'var(--color-cat-5)',
]
const tooltipStyle = {
  background: 'var(--color-elevated)',
  border: '1px solid var(--color-border)',
  borderRadius: 8,
}

/** "+12% vs previous period" — neutral wording, no judgement. */
function Delta({ now, before, kind }: { now: number; before: number; kind: 'time' | 'bytes' | 'count' }) {
  if (before === 0) return <span className="text-fg-3">{t('no data in the previous period')}</span>
  const pct = Math.round(((now - before) / before) * 100)
  const fmt =
    kind === 'time' ? formatDuration(before) : kind === 'bytes' ? formatBytes(before) : String(before)
  return (
    <span className="text-fg-3">
      {pct === 0 ? 'same as' : `${pct > 0 ? '+' : ''}${pct}% vs`} previous period ({fmt})
    </span>
  )
}

function Compare({ a }: { a: Analytics }) {
  const items = [
    {
      label: t('Screen time'),
      now: a.current.active_ms,
      before: a.previous.active_ms,
      kind: 'time' as const,
      text: formatDuration(a.current.active_ms),
    },
    {
      label: t('Download'),
      now: a.current.bytes_recv,
      before: a.previous.bytes_recv,
      kind: 'bytes' as const,
      text: formatBytes(a.current.bytes_recv),
    },
    {
      label: t('Upload'),
      now: a.current.bytes_sent,
      before: a.previous.bytes_sent,
      kind: 'bytes' as const,
      text: formatBytes(a.current.bytes_sent),
    },
    {
      label: t('Apps used'),
      now: a.current.apps,
      before: a.previous.apps,
      kind: 'count' as const,
      text: String(a.current.apps),
    },
  ]
  return (
    <div className="grid grid-cols-2 gap-(--gap) xl:grid-cols-4">
      {items.map((i) => (
        <Card key={i.label}>
          <div className="text-[13px] text-fg-3">{i.label}</div>
          <div className="mt-1 text-[26px] font-semibold tracking-tight">{i.text}</div>
          <div className="mt-1 text-[13px]">
            <Delta now={i.now} before={i.before} kind={i.kind} />
          </div>
        </Card>
      ))}
    </div>
  )
}

type Period = 'day' | 'week' | 'month'

/** Groups daily buckets into ISO weeks or calendar months (local time). */
function groupBuckets(series: Bucket[], period: Period): { label: string; active_ms: number }[] {
  if (period === 'day')
    return series.map((b) => ({
      label: format(b.start, 'EEE MMM d', { locale: dateLocale }),
      active_ms: b.active_ms,
    }))
  const m = new Map<string, number>()
  for (const b of series) {
    const key =
      period === 'week'
        ? `W${getISOWeek(b.start)} ${getISOWeekYear(b.start)}`
        : format(b.start, 'MMM yyyy', { locale: dateLocale })
    m.set(key, (m.get(key) ?? 0) + b.active_ms)
  }
  return [...m].map(([label, active_ms]) => ({ label, active_ms }))
}

function ScreenTime({ a }: { a: Analytics }) {
  const [period, setPeriod] = useState<Period>('day')
  const rows = groupBuckets(a.series, period)
  const avg = rows.length ? rows.reduce((s, r) => s + r.active_ms, 0) / rows.length : 0
  return (
    <Card
      title={t('Screen time')}
      aside={
        <Segmented<Period>
          label={t('Group by')}
          value={period}
          onChange={setPeriod}
          options={[
            { value: 'day', label: t('Daily') },
            { value: 'week', label: t('Weekly') },
            { value: 'month', label: t('Monthly') },
          ]}
        />
      }
    >
      <p className="mb-2 text-[13px] text-fg-3">
        Average {formatDuration(avg)} per {period}
      </p>
      <div className="h-56" aria-hidden>
        <ResponsiveContainer width="100%" height="100%">
          <BarChart
            data={rows.map((r) => ({ ...r, minutes: r.active_ms / 60_000 }))}
            margin={{ left: 8, right: 8 }}
          >
            <CartesianGrid stroke="var(--color-border)" strokeDasharray="3 3" vertical={false} />
            <XAxis dataKey="label" stroke="var(--color-fg-3)" fontSize={11} minTickGap={12} />
            <YAxis
              stroke="var(--color-fg-3)"
              fontSize={11}
              width={56}
              tickFormatter={(v: number) => formatDuration(v * 60_000)}
            />
            <Tooltip
              contentStyle={tooltipStyle}
              cursor={{ fill: 'var(--color-elevated)' }}
              formatter={(v) => [formatDuration(Number(v) * 60_000), t('Active')]}
            />
            <Bar
              dataKey="minutes"
              fill="var(--color-primary)"
              radius={[3, 3, 0, 0]}
              isAnimationActive={false}
            />
          </BarChart>
        </ResponsiveContainer>
      </div>
    </Card>
  )
}

function Trends({ a }: { a: Analytics }) {
  const data = a.series.map((b, i) => {
    const row: Record<string, number | string> = { label: format(b.start, 'MMM d', { locale: dateLocale }) }
    for (const t of a.trends) row[t.display_name] = (t.series[i] ?? 0) / 60_000
    return row
  })
  return (
    <Card title={t('App usage trends (top 5)')}>
      {a.trends.length === 0 ? (
        <EmptyState>{t('No usage in this period.')}</EmptyState>
      ) : (
        <>
          <p className="mb-2 text-[13px] text-fg-3">
            {a.trends
              .map((t) => `${t.display_name} ${formatDuration(t.series.reduce((s, v) => s + v, 0))}`)
              .join(' · ')}
          </p>
          <div className="h-60" aria-hidden>
            <ResponsiveContainer width="100%" height="100%">
              <LineChart data={data} margin={{ left: 8, right: 8 }}>
                <CartesianGrid stroke="var(--color-border)" strokeDasharray="3 3" vertical={false} />
                <XAxis dataKey="label" stroke="var(--color-fg-3)" fontSize={11} minTickGap={12} />
                <YAxis
                  stroke="var(--color-fg-3)"
                  fontSize={11}
                  width={56}
                  tickFormatter={(v: number) => formatDuration(v * 60_000)}
                />
                <Tooltip
                  contentStyle={tooltipStyle}
                  formatter={(v, n) => [formatDuration(Number(v) * 60_000), n]}
                />
                <Legend wrapperStyle={{ fontSize: 12 }} />
                {a.trends.map((t, i) => (
                  <Line
                    key={t.application_id}
                    dataKey={t.display_name}
                    stroke={CAT[i % CAT.length]}
                    dot={false}
                    strokeWidth={2}
                    isAnimationActive={false}
                  />
                ))}
              </LineChart>
            </ResponsiveContainer>
          </div>
        </>
      )}
    </Card>
  )
}

function ActiveHours({ hours }: { hours: number[] }) {
  const total = hours.reduce((s, v) => s + v, 0)
  const peak = hours.indexOf(Math.max(...hours))
  return (
    <Card title={t('Active hours')}>
      {total === 0 ? (
        <EmptyState>{t('No usage in this period.')}</EmptyState>
      ) : (
        <>
          <p className="mb-2 text-[13px] text-fg-3">
            Most active around {String(peak).padStart(2, '0')}:00 (local time)
          </p>
          <div
            className="flex h-32 items-end gap-0.5"
            role="img"
            aria-label={`Usage by hour of day; busiest hour ${peak}:00`}
          >
            {hours.map((v, h) => (
              <div
                key={h}
                className="flex flex-1 flex-col items-center gap-1"
                title={`${String(h).padStart(2, '0')}:00 — ${formatDuration(v)}`}
              >
                <div
                  className="w-full rounded-t-sm bg-primary/70"
                  style={{ height: `${Math.max(1, (v / (hours[peak] || 1)) * 100)}%` }}
                />
              </div>
            ))}
          </div>
          <div className="mt-1 flex justify-between text-[12px] text-fg-3" aria-hidden>
            <span>00</span>
            <span>06</span>
            <span>12</span>
            <span>18</span>
            <span>23</span>
          </div>
        </>
      )}
    </Card>
  )
}

export function AnalyticsPage() {
  const { selection, setSelection, resolve } = usePageRange('analytics', { kind: 'preset', preset: '30d' })
  const key = useRangeKey(selection)
  const q = useQuery({
    queryKey: ['analytics', key],
    queryFn: async () => {
      const r = resolve()
      return { data: await getAnalytics(r.edges), unit: r.unit }
    },
  })
  const a = q.data?.data
  const ratio = useMemo(() => {
    if (!a || a.current.bytes_recv === 0) return null
    return a.current.bytes_sent / a.current.bytes_recv
  }, [a])

  return (
    <Page
      title={t('Analytics')}
      description={t('Trends over time. Netra observes; it does not score or judge.')}
      actions={<DateRangeControl value={selection} onChange={setSelection} />}
    >
      {q.isPending && <LoadingState />}
      {q.isError && <ErrorState error={q.error} onRetry={() => void q.refetch()} />}
      {q.data && !a && <EmptyState>{t('No data yet.')}</EmptyState>}
      {a && (
        <>
          <Compare a={a} />
          {(q.data?.unit ?? 'day') === 'day' ? (
            <ScreenTime a={a} />
          ) : (
            <Card title={t('Screen time by hour')}>
              <BucketChart buckets={a.series} unit="hour" mode="usage" />
            </Card>
          )}
          <div className="grid grid-cols-1 gap-(--gap) xl:grid-cols-[2fr_1fr]">
            <Trends a={a} />
            <ActiveHours hours={a.hours} />
          </div>
          <div className="grid grid-cols-1 gap-(--gap) xl:grid-cols-[2fr_1fr]">
            <Card title={t('Network trend')}>
              <BucketChart buckets={a.series} unit={(q.data?.unit ?? 'day')} mode="network" />
            </Card>
            <Card title={t('Upload / download')}>
              {ratio === null ? (
                <EmptyState icon={false}>{t('No measured download in this period.')}</EmptyState>
              ) : (
                <div className="py-4">
                  <div className="text-[26px] font-semibold">{ratio.toFixed(2)}</div>
                  <p className="text-[13px] text-fg-3">
                    bytes uploaded per byte downloaded ({formatBytes(a.current.bytes_sent)} ↑ /{' '}
                    {formatBytes(a.current.bytes_recv)} ↓)
                  </p>
                </div>
              )}
            </Card>
          </div>
          <div className="grid grid-cols-1 gap-(--gap) xl:grid-cols-2">
            <Card title={t('Top applications')}>
              <ol className="flex flex-col gap-1.5 text-[14px]">
                {a.top_apps.map((t) => (
                  <li key={t.application_id} className="flex justify-between gap-2">
                    <Link to={`/applications/${t.application_id}`} className="truncate hover:text-primary">
                      {t.display_name}
                    </Link>
                    <span className="shrink-0 text-fg-2">
                      {formatDuration(t.active_ms)} · ↓ {formatBytes(t.bytes_recv)}
                    </span>
                  </li>
                ))}
              </ol>
            </Card>
            <Card title={t('Top destinations (by connections)')}>
              {a.destinations.length === 0 ? (
                <EmptyState icon={false}>{t('No connections.')}</EmptyState>
              ) : (
                <ol className="flex flex-col gap-1.5 text-[14px]">
                  {a.destinations.map((d) => (
                    <li key={d.remote_address} className="flex items-center justify-between gap-2">
                      <span className="flex min-w-0 flex-col">
                        <span className="truncate font-mono text-[13px]">{d.remote_address}</span>
                        {d.host && <HostEvidence host={d.host} />}
                      </span>
                      <span className="shrink-0 text-fg-2">{d.connections}</span>
                    </li>
                  ))}
                </ol>
              )}
            </Card>
          </div>
        </>
      )}
    </Page>
  )
}
