import { useQuery } from '@tanstack/react-query'
import { format, formatDistanceToNowStrict } from 'date-fns'
import { ArrowLeft } from 'lucide-react'
import { useMemo, useState } from 'react'
import { Link, useParams } from 'react-router'
import { BucketChart } from '../../components/charts/BucketChart'
import { CopyButton } from '../../components/CopyButton'
import { HostEvidence } from '../../components/HostEvidence'
import { Badge } from '../../components/ui/badge'
import { Card, Page, Stat } from '../../components/ui/card'
import { DataTable, type ColumnDef } from '../../components/ui/data-table'
import { DateRangeControl } from '../../components/ui/date-range'
import { TabPanel, Tabs } from '../../components/ui/form'
import { EmptyState, ErrorState, LoadingState } from '../../components/ui/states'
import { useCollectorStatus } from '../../hooks/useCollector'
import { usePageRange, useRangeKey } from '../../hooks/useRange'
import { formatBytes, formatDuration } from '../../lib/format'
import { getAppDetail, type Destination, type SessionRow } from '../../lib/ipc'
import { ConnectionsExplorer } from '../connections/ConnectionsExplorer'

type Tab = 'usage' | 'network' | 'connections' | 'destinations'

const SESSIONS: ColumnDef<SessionRow, unknown>[] = [
  {
    id: 'start',
    header: 'Started',
    accessorKey: 'started_at',
    cell: (c) => format(c.getValue<number>(), 'MMM d, HH:mm:ss'),
  },
  {
    id: 'end',
    header: 'Ended',
    accessorKey: 'ended_at',
    cell: (c) => format(c.getValue<number>(), 'HH:mm:ss'),
  },
  { id: 'pid', header: 'PID', accessorKey: 'pid', meta: { width: '90px', align: 'right' } },
  {
    id: 'dur',
    header: 'Duration',
    accessorFn: (s) => s.ended_at - s.started_at,
    cell: (c) => formatDuration(c.getValue<number>()),
    meta: { width: '110px', align: 'right' },
  },
]

const DESTS: ColumnDef<Destination, unknown>[] = [
  {
    id: 'host',
    header: 'Observed DNS',
    accessorFn: (d) => d.host?.hostname ?? '',
    cell: (c) => <HostEvidence host={c.row.original.host} />,
    meta: { width: 'minmax(180px,1.6fr)' },
  },
  {
    id: 'ip',
    header: 'Remote IP',
    accessorKey: 'remote_address',
    cell: (c) => (
      <span className="group flex items-center gap-1">
        <span className="truncate font-mono text-[12px]">{c.getValue<string>()}</span>
        <span className="opacity-0 group-hover:opacity-100 focus-within:opacity-100">
          <CopyButton value={c.getValue<string>()} label="IP address" />
        </span>
      </span>
    ),
    meta: { width: 'minmax(150px,1.2fr)' },
  },
  {
    id: 'ports',
    header: 'Ports',
    accessorFn: (d) => d.ports.join(', '),
    cell: (c) => <span className="font-mono text-[12px] text-fg-2">{c.getValue<string>()}</span>,
    meta: { width: '120px' },
  },
  { id: 'n', header: 'Connections', accessorKey: 'connections', meta: { width: '110px', align: 'right' } },
  {
    id: 'last',
    header: 'Last seen',
    accessorKey: 'last_seen_at',
    cell: (c) => formatDistanceToNowStrict(c.getValue<number>(), { addSuffix: true }),
    meta: { width: '130px', align: 'right' },
  },
]

export function AppDetailPage() {
  const id = Number(useParams().id)
  const [tab, setTab] = useState<Tab>('usage')
  const { selection, setSelection, live, resolve } = usePageRange('app')
  const key = useRangeKey(selection)
  const bytesMeasured = useCollectorStatus().data?.capabilities?.network_bytes === 'active'
  const q = useQuery({
    queryKey: ['app', id, key],
    queryFn: async () => {
      const r = resolve()
      return { data: await getAppDetail(id, r.edges), unit: r.unit }
    },
    enabled: Number.isInteger(id) && id > 0,
    refetchInterval: live ? 15_000 : false,
  })
  const rangeFn = useMemo(() => () => resolve().range, [resolve])

  const d = q.data?.data
  const s = d?.summary
  return (
    <Page
      title={d?.info.display_name ?? 'Application'}
      description={
        <Link to="/applications" className="inline-flex items-center gap-1 hover:text-fg">
          <ArrowLeft size={13} aria-hidden /> All applications
        </Link>
      }
      actions={<DateRangeControl value={selection} onChange={setSelection} />}
    >
      {q.isPending && <LoadingState rows={2} />}
      {q.isError && <ErrorState error={q.error} onRetry={() => void q.refetch()} />}
      {q.data && !d && <EmptyState>No data yet.</EmptyState>}
      {d && (
        <>
          <Card>
            <dl className="grid grid-cols-[110px_1fr] gap-x-4 gap-y-1.5 text-[13px]">
              <dt className="text-fg-3">Executable</dt>
              <dd className="flex items-center gap-2">
                {d.info.exe_name || '—'}
                {d.info.is_tunnel && <Badge tone="warning">VPN transport — excluded from totals</Badge>}
              </dd>
              <dt className="text-fg-3">Path</dt>
              <dd className="flex min-w-0 items-center gap-1">
                <span className="truncate font-mono text-[12px] text-fg-2">
                  {d.info.exe_path ?? 'Not accessible'}
                </span>
                {d.info.exe_path && <CopyButton value={d.info.exe_path} label="path" />}
              </dd>
              <dt className="text-fg-3">Publisher</dt>
              <dd className="text-fg-2">{d.info.publisher ?? 'Not read yet (planned: file version info)'}</dd>
              <dt className="text-fg-3">First seen</dt>
              <dd className="text-fg-2">{format(d.info.first_seen_at, 'PPp')}</dd>
            </dl>
          </Card>
          <div className="grid grid-cols-2 gap-(--gap) xl:grid-cols-4">
            <Stat label="Active time" value={formatDuration(s?.active_ms ?? 0)} />
            <Stat
              label="Download"
              value={
                bytesMeasured || (s?.bytes_recv ?? 0) > 0 ? formatBytes(s?.bytes_recv ?? 0) : 'Not measured'
              }
            />
            <Stat
              label="Upload"
              value={
                bytesMeasured || (s?.bytes_sent ?? 0) > 0 ? formatBytes(s?.bytes_sent ?? 0) : 'Not measured'
              }
            />
            <Stat
              label="Connections"
              value={s?.connections ?? 0}
              sub={`${d.destinations.length} remote addresses`}
            />
          </div>
          <Card>
            <Tabs
              value={tab}
              onChange={setTab}
              tabs={[
                { value: 'usage', label: 'Usage' },
                { value: 'network', label: 'Network' },
                { value: 'connections', label: 'Connections' },
                { value: 'destinations', label: 'Destinations' },
              ]}
            >
              <TabPanel value="usage" className="flex flex-col gap-4">
                <BucketChart buckets={d.series} unit={q.data!.unit} mode="usage" />
                <DataTable
                  caption="Sessions"
                  columns={SESSIONS}
                  data={d.sessions}
                  height={320}
                  initialSort={[{ id: 'start', desc: true }]}
                  empty="No sessions in this period."
                />
              </TabPanel>
              <TabPanel value="network" className="flex flex-col gap-4">
                {!bytesMeasured && (
                  <p className="text-[12px] text-fg-3">
                    Per-app traffic is not being measured (ETW permission required).
                  </p>
                )}
                <BucketChart buckets={d.series} unit={q.data!.unit} mode="network" />
                {d.protocols.length > 0 && (
                  <div className="flex gap-6 text-[13px]">
                    {d.protocols.map((p) => (
                      <div key={p.protocol}>
                        <span className="mr-2 text-fg-3 uppercase">{p.protocol}</span>↓{' '}
                        {formatBytes(p.bytes_recv)} · ↑ {formatBytes(p.bytes_sent)}
                      </div>
                    ))}
                  </div>
                )}
              </TabPanel>
              <TabPanel value="connections">
                <ConnectionsExplorer range={rangeFn} rangeKey={key} live={live} appId={id} />
              </TabPanel>
              <TabPanel value="destinations">
                <DataTable
                  caption="Remote addresses this application connected to"
                  columns={DESTS}
                  data={d.destinations}
                  height={420}
                  initialSort={[{ id: 'n', desc: true }]}
                  empty="No remote connections observed."
                />
                <p className="mt-2 text-[11px] text-fg-3">
                  Ranked by number of observed connections. "Observed DNS (this app)" means this application
                  resolved that name to this address; it does not prove which site or content was accessed.
                </p>
              </TabPanel>
            </Tabs>
          </Card>
        </>
      )}
    </Page>
  )
}
