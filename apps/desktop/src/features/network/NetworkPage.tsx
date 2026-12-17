import { useQuery } from '@tanstack/react-query'
import { formatDistanceToNowStrict } from 'date-fns'
import { Link } from 'react-router'
import { BucketChart } from '../../components/charts/BucketChart'
import { HostEvidence } from '../../components/HostEvidence'
import { Card, Page, Stat } from '../../components/ui/card'
import { DataTable, type ColumnDef } from '../../components/ui/data-table'
import { DateRangeControl } from '../../components/ui/date-range'
import { EmptyState, ErrorState, LoadingState } from '../../components/ui/states'
import { useCollectorStatus } from '../../hooks/useCollector'
import { usePageRange, useRangeKey } from '../../hooks/useRange'
import { formatBytes } from '../../lib/format'
import { getNetwork, type AppSummary, type Destination } from '../../lib/ipc'
import { LiveMonitor } from './LiveMonitor'

const DESTS: ColumnDef<Destination, unknown>[] = [
  {
    id: 'host',
    header: 'Observed DNS',
    accessorFn: (d) => d.host?.hostname ?? '',
    cell: (c) => <HostEvidence host={c.row.original.host} />,
    meta: { width: 'minmax(170px,1.5fr)' },
  },
  {
    id: 'ip',
    header: 'Remote IP',
    accessorKey: 'remote_address',
    cell: (c) => <span className="font-mono text-[12px]">{c.getValue<string>()}</span>,
    meta: { width: 'minmax(140px,1.2fr)' },
  },
  { id: 'apps', header: 'Apps', accessorKey: 'apps', meta: { width: '64px', align: 'right' } },
  { id: 'n', header: 'Connections', accessorKey: 'connections', meta: { width: '104px', align: 'right' } },
  {
    id: 'last',
    header: 'Last seen',
    accessorKey: 'last_seen_at',
    cell: (c) => formatDistanceToNowStrict(c.getValue<number>(), { addSuffix: true }),
    meta: { width: '120px', align: 'right' },
  },
]

function TopList({
  title,
  apps,
  field,
}: {
  title: string
  apps: AppSummary[]
  field: 'bytes_recv' | 'bytes_sent'
}) {
  const rows = apps
    .filter((a) => !a.is_tunnel && a[field] > 0)
    .sort((a, b) => b[field] - a[field])
    .slice(0, 8)
  const max = rows[0]?.[field] ?? 1
  return (
    <Card title={title}>
      {rows.length === 0 ? (
        <EmptyState icon={false}>No measured traffic.</EmptyState>
      ) : (
        <ol className="flex flex-col gap-2.5 text-[13px]">
          {rows.map((a) => (
            <li key={a.application_id} className="flex flex-col gap-1">
              <div className="flex justify-between gap-2">
                <Link to={`/applications/${a.application_id}`} className="truncate hover:text-primary">
                  {a.display_name}
                </Link>
                <span className="text-fg-2">{formatBytes(a[field])}</span>
              </div>
              <div className="h-1 overflow-hidden rounded-full bg-elevated" aria-hidden>
                <div
                  className={field === 'bytes_recv' ? 'h-full bg-primary/70' : 'h-full bg-secondary/70'}
                  style={{ width: `${(a[field] / max) * 100}%` }}
                />
              </div>
            </li>
          ))}
        </ol>
      )}
    </Card>
  )
}

export function NetworkPage() {
  const { selection, setSelection, live, resolve } = usePageRange('network')
  const key = useRangeKey(selection)
  const status = useCollectorStatus()
  const measuring = status.data?.capabilities?.network_bytes === 'active'
  const q = useQuery({
    queryKey: ['network', key],
    queryFn: async () => {
      const r = resolve()
      return { data: await getNetwork(r.edges), unit: r.unit }
    },
    refetchInterval: live ? 15_000 : false,
  })
  const d = q.data?.data
  const tunnels = status.data?.accuracy?.tunnel_interfaces ?? []
  const noBytes = d ? d.bytes_recv + d.bytes_sent === 0 : true

  return (
    <Page
      title="Network"
      description="Payload bytes per application from Windows network events"
      actions={<DateRangeControl value={selection} onChange={setSelection} />}
    >
      {q.isPending && <LoadingState />}
      {q.isError && <ErrorState error={q.error} onRetry={() => void q.refetch()} />}
      {q.data && !d && <EmptyState>No data yet. Start the collector from the sidebar.</EmptyState>}
      {d && (
        <>
          <div className="grid grid-cols-2 gap-(--gap) xl:grid-cols-4">
            <Stat
              label="Download"
              value={!measuring && noBytes ? 'Not measured' : formatBytes(d.bytes_recv)}
            />
            <Stat label="Upload" value={!measuring && noBytes ? 'Not measured' : formatBytes(d.bytes_sent)} />
            <Stat
              label="TCP / UDP"
              value={
                d.protocols.length === 0
                  ? '—'
                  : d.protocols
                      .map((p) => `${p.protocol.toUpperCase()} ${formatBytes(p.bytes_recv + p.bytes_sent)}`)
                      .join(' · ')
              }
              sub="Payload bytes by transport"
            />
            <Stat
              label="Accuracy"
              value={tunnels.length > 0 ? 'Reduced' : measuring ? 'Normal' : 'Limited'}
              sub={
                tunnels.length > 0
                  ? `VPN active: ${tunnels[0]}`
                  : measuring
                    ? 'Per-app ETW counters active'
                    : 'Per-app bytes need ETW permission'
              }
            />
          </div>
          <div className="grid grid-cols-1 gap-(--gap) xl:grid-cols-[2fr_1fr]">
            <Card title={q.data!.unit === 'hour' ? 'Traffic by hour' : 'Traffic by day'}>
              <BucketChart buckets={d.series} unit={q.data!.unit} mode="network" />
            </Card>
            <LiveMonitor />
          </div>
          <div className="grid grid-cols-1 gap-(--gap) xl:grid-cols-2">
            <TopList title="Top apps by download" apps={d.apps} field="bytes_recv" />
            <TopList title="Top apps by upload" apps={d.apps} field="bytes_sent" />
          </div>
          <Card title="Top remote destinations">
            <DataTable
              caption="Remote addresses ranked by observed connections"
              columns={DESTS}
              data={d.destinations}
              height={380}
              initialSort={[{ id: 'n', desc: true }]}
              empty="No remote connections in this period."
            />
            <p className="mt-2 text-[11px] text-fg-3">
              Ranked by connection count — bytes per destination are not measured. Hostnames are DNS evidence,
              not proof of the content accessed.
            </p>
          </Card>
        </>
      )}
    </Page>
  )
}
