import { useQuery } from '@tanstack/react-query'
import { format } from 'date-fns'
import { useMemo } from 'react'
import { Link } from 'react-router'
import { BucketChart } from '../../components/charts/BucketChart'
import { Card, Page, Stat } from '../../components/ui/card'
import { DataTable, type ColumnDef } from '../../components/ui/data-table'
import { DateRangeControl } from '../../components/ui/date-range'
import { EmptyState, ErrorState, LoadingState } from '../../components/ui/states'
import { usePageRange, useRangeKey } from '../../hooks/useRange'
import { formatDuration } from '../../lib/format'
import { getActivity, type SessionRow } from '../../lib/ipc'
import { dateLocale, t } from '../../lib/i18n'

const SESSION_COLS: ColumnDef<SessionRow, unknown>[] = [
  {
    id: 'app',
    header: t('Application'),
    accessorKey: 'display_name',
    cell: (c) => (
      <Link
        to={`/applications/${c.row.original.application_id}`}
        className="hover:text-primary hover:underline"
        onClick={(e) => e.stopPropagation()}
      >
        {c.getValue<string>()}
      </Link>
    ),
  },
  {
    id: 'start',
    header: t('Started'),
    accessorKey: 'started_at',
    cell: (c) => format(c.getValue<number>(), 'MMM d, HH:mm:ss', { locale: dateLocale }),
    meta: { width: '160px' },
  },
  {
    id: 'end',
    header: t('Ended'),
    accessorKey: 'ended_at',
    cell: (c) => format(c.getValue<number>(), 'HH:mm:ss', { locale: dateLocale }),
    meta: { width: '110px' },
  },
  {
    id: 'dur',
    header: t('Duration'),
    accessorFn: (s) => s.ended_at - s.started_at,
    cell: (c) => formatDuration(c.getValue<number>()),
    meta: { width: '110px', align: 'right' },
  },
]

export function ActivityPage() {
  const { selection, setSelection, live, resolve } = usePageRange('activity')
  const key = useRangeKey(selection)
  const q = useQuery({
    queryKey: ['activity', key],
    queryFn: async () => {
      const r = resolve()
      return { data: await getActivity(r.edges), unit: r.unit }
    },
    refetchInterval: live ? 15_000 : false,
  })

  const longest = useMemo(
    () => (q.data?.data?.sessions ?? []).reduce((m, s) => Math.max(m, s.ended_at - s.started_at), 0),
    [q.data],
  )

  return (
    <Page
      title={t('Activity')}
      description={t('Foreground use, with idle and locked time excluded')}
      actions={<DateRangeControl value={selection} onChange={setSelection} />}
    >
      {q.isPending && <LoadingState />}
      {q.isError && <ErrorState error={q.error} onRetry={() => void q.refetch()} />}
      {q.data && !q.data.data && (
        <EmptyState>{t('No data yet. Start the collector from the sidebar.')}</EmptyState>
      )}
      {q.data?.data && (
        <>
          <div className="grid grid-cols-2 gap-(--gap) xl:grid-cols-4">
            <Stat label={t('Active time')} value={formatDuration(q.data.data.total_active_ms)} />
            <Stat label={t('Applications used')} value={q.data.data.apps.length} />
            <Stat
              label={t('Sessions')}
              value={q.data.data.sessions.length}
              sub={q.data.data.sessions.length === 2000 ? t('Showing latest 2,000') : undefined}
            />
            <Stat label={t('Longest session')} value={formatDuration(longest)} />
          </div>
          <Card title={q.data.unit === 'hour' ? t('Active time by hour') : t('Active time by day')}>
            <BucketChart buckets={q.data.data.series} unit={q.data.unit} mode="usage" />
          </Card>
          <div className="grid grid-cols-1 gap-(--gap) xl:grid-cols-[1fr_2fr]">
            <Card title={t('By application')}>
              {q.data.data.apps.length === 0 ? (
                <EmptyState>{t('No foreground activity.')}</EmptyState>
              ) : (
                <ol className="flex flex-col gap-2.5">
                  {q.data.data.apps.slice(0, 15).map((a) => (
                    <li key={a.application_id} className="flex flex-col gap-1 text-[14px]">
                      <div className="flex justify-between gap-2">
                        <Link
                          to={`/applications/${a.application_id}`}
                          className="truncate hover:text-primary"
                        >
                          {a.display_name}
                        </Link>
                        <span className="text-fg-2">{formatDuration(a.active_ms)}</span>
                      </div>
                      <div className="h-1 overflow-hidden rounded-full bg-elevated" aria-hidden>
                        <div
                          className="h-full rounded-full bg-primary/70"
                          style={{
                            width: `${Math.max(2, (a.active_ms / (q.data?.data?.total_active_ms || 1)) * 100)}%`,
                          }}
                        />
                      </div>
                    </li>
                  ))}
                </ol>
              )}
            </Card>
            <Card title={t('Session history')}>
              <DataTable
                caption={t('Foreground sessions, newest first')}
                columns={SESSION_COLS}
                data={q.data.data.sessions}
                height={420}
                initialSort={[{ id: 'start', desc: true }]}
                empty={t('No sessions in this period.')}
              />
            </Card>
          </div>
        </>
      )}
    </Page>
  )
}
