import { useQuery } from '@tanstack/react-query'
import { formatDistanceToNowStrict } from 'date-fns'
import { Search } from 'lucide-react'
import { useMemo, useState } from 'react'
import { useNavigate } from 'react-router'
import { Badge } from '../../components/ui/badge'
import { Card, Page } from '../../components/ui/card'
import { DataTable, type ColumnDef } from '../../components/ui/data-table'
import { DateRangeControl } from '../../components/ui/date-range'
import { Segmented } from '../../components/ui/form'
import { EmptyState, ErrorState, LoadingState } from '../../components/ui/states'
import { useCollectorStatus } from '../../hooks/useCollector'
import { usePageRange, useRangeKey } from '../../hooks/useRange'
import { formatBytes, formatDuration } from '../../lib/format'
import { getApplications, type AppSummary } from '../../lib/ipc'

type Filter = 'all' | 'used' | 'network'

export function ApplicationsPage() {
  const nav = useNavigate()
  const { selection, setSelection, live, resolve } = usePageRange('applications')
  const key = useRangeKey(selection)
  const [search, setSearch] = useState('')
  const [filter, setFilter] = useState<Filter>('all')
  const bytesMeasured = useCollectorStatus().data?.capabilities?.network_bytes === 'active'
  const q = useQuery({
    queryKey: ['applications', key],
    queryFn: () => getApplications(resolve().edges),
    refetchInterval: live ? 15_000 : false,
  })

  const columns = useMemo<ColumnDef<AppSummary, unknown>[]>(
    () => [
      {
        id: 'name',
        header: 'Application',
        accessorKey: 'display_name',
        cell: (c) => (
          <span className="flex min-w-0 items-center gap-2">
            <span className="truncate">{c.getValue<string>()}</span>
            {c.row.original.is_tunnel && <Badge tone="warning">VPN transport</Badge>}
            <span className="truncate text-[12px] text-fg-3">{c.row.original.exe_name}</span>
          </span>
        ),
        meta: { width: 'minmax(220px,2fr)' },
      },
      {
        id: 'active',
        header: 'Active time',
        accessorKey: 'active_ms',
        cell: (c) =>
          c.getValue<number>() > 0 ? (
            formatDuration(c.getValue<number>())
          ) : (
            <span className="text-fg-3">—</span>
          ),
        meta: { align: 'right', width: '110px' },
      },
      {
        id: 'down',
        header: 'Download',
        accessorKey: 'bytes_recv',
        cell: (c) =>
          bytesMeasured || c.getValue<number>() > 0 ? (
            formatBytes(c.getValue<number>())
          ) : (
            <span className="text-fg-3">n/m</span>
          ),
        meta: { align: 'right', width: '110px' },
      },
      {
        id: 'up',
        header: 'Upload',
        accessorKey: 'bytes_sent',
        cell: (c) =>
          bytesMeasured || c.getValue<number>() > 0 ? (
            formatBytes(c.getValue<number>())
          ) : (
            <span className="text-fg-3">n/m</span>
          ),
        meta: { align: 'right', width: '110px' },
      },
      {
        id: 'conns',
        header: 'Connections',
        accessorKey: 'connections',
        meta: { align: 'right', width: '110px' },
      },
      {
        id: 'last',
        header: 'Last activity',
        accessorFn: (a) => a.last_activity_at ?? 0,
        cell: (c) =>
          c.getValue<number>() ? formatDistanceToNowStrict(c.getValue<number>(), { addSuffix: true }) : '—',
        meta: { align: 'right', width: '130px' },
      },
    ],
    [bytesMeasured],
  )

  const rows = useMemo(() => {
    const s = search.trim().toLowerCase()
    return (q.data ?? []).filter(
      (a) =>
        (filter === 'all' ||
          (filter === 'used' ? a.active_ms > 0 : a.bytes_recv + a.bytes_sent + a.connections > 0)) &&
        (!s || a.display_name.toLowerCase().includes(s) || a.exe_name.toLowerCase().includes(s)),
    )
  }, [q.data, search, filter])

  return (
    <Page
      title="Applications"
      description="Processes grouped by executable"
      actions={<DateRangeControl value={selection} onChange={setSelection} />}
    >
      {q.isPending && <LoadingState rows={1} />}
      {q.isError && <ErrorState error={q.error} onRetry={() => void q.refetch()} />}
      {q.data === null && <EmptyState>No data yet. Start the collector from the sidebar.</EmptyState>}
      {q.data && (
        <Card
          title={`${rows.length} of ${q.data.length} applications`}
          aside={
            <div className="flex items-center gap-2">
              <Segmented<Filter>
                label="Filter"
                value={filter}
                onChange={setFilter}
                options={[
                  { value: 'all', label: 'All' },
                  { value: 'used', label: 'Used' },
                  { value: 'network', label: 'Network' },
                ]}
              />
              <label className="relative">
                <span className="sr-only">Search applications</span>
                <Search
                  size={14}
                  className="absolute top-1/2 left-2.5 -translate-y-1/2 text-fg-3"
                  aria-hidden
                />
                <input
                  value={search}
                  onChange={(e) => setSearch(e.target.value)}
                  placeholder="Search name or .exe"
                  className="h-8 w-56 rounded-md border border-border bg-surface pr-2 pl-8 text-[13px] placeholder:text-fg-3"
                />
              </label>
            </div>
          }
        >
          {!bytesMeasured && (
            <p className="mb-2 text-[12px] text-fg-3">
              n/m = not measured: per-app traffic needs ETW permission.
            </p>
          )}
          <DataTable
            caption="Applications"
            columns={columns}
            data={rows}
            height={560}
            initialSort={[{ id: 'active', desc: true }]}
            onRowClick={(a) => void nav(`/applications/${a.application_id}`)}
            empty="No applications match."
          />
        </Card>
      )}
    </Page>
  )
}
