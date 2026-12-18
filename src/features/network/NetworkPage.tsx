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
import { dateLocale, t } from '../../lib/i18n'

const DESTS: ColumnDef<Destination>[] = [
  {
    id: 'host',
    header: t('Observed DNS'),
    accessorFn: (d) => d.host?.hostname ?? '',
    cell: (c) => <HostEvidence host={c.row.original.host} />,
    meta: { width: 'minmax(170px,1.5fr)' },
  },
  {
    id: 'ip',
    header: t('Remote IP'),
    accessorKey: 'remote_address',
    cell: (c) => <span className="font-mono text-[13px]">{c.getValue<string>()}</span>,
    meta: { width: 'minmax(140px,1.2fr)' },
  },
  { id: 'apps', header: t('Apps'), accessorKey: 'apps', meta: { width: '64px', align: 'right' } },
  { id: 'n', header: t('Connections'), accessorKey: 'connections', meta: { width: '104px', align: 'right' } },
  {
    id: 'last',
    header: t('Last seen'),
    accessorKey: 'last_seen_at',
    cell: (c) => formatDistanceToNowStrict(c.getValue<number>(), { addSuffix: true, locale: dateLocale }),
    meta: { width: '120px', align: 'right' },
  },
]

function UpDown({ recv, sent }: { recv: number; sent: number }) {
  return (
    <span className="flex flex-col text-[19px] leading-snug">
      <span>↓ {formatBytes(recv)}</span>
      <span className="text-fg-2">↑ {formatBytes(sent)}</span>
    </span>
  )
}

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
        <EmptyState icon={false}>{t('No measured traffic.')}</EmptyState>
      ) : (
        <ol className="flex flex-col gap-2.5 text-[14px]">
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
  const sum = (kind: 'physical' | 'vpn') => {
    const rows = (d?.interfaces ?? []).filter((i) => i.kind === kind)
    return {
      recv: rows.reduce((x, i) => x + i.bytes_recv, 0),
      sent: rows.reduce((x, i) => x + i.bytes_sent, 0),
      names: [...new Set(rows.map((i) => i.name))].join(', '),
    }
  }
  const phys = sum('physical')
  const vpn = sum('vpn')
  const physNames = phys.names
  const physSeries = (d?.interface_series ?? []).map((b) => ({
    start: b.start,
    end: b.end,
    active_ms: 0,
    bytes_recv: b.physical_recv,
    bytes_sent: b.physical_sent,
  }))
  const vpnSeries = (d?.interface_series ?? []).map((b) => ({
    start: b.start,
    end: b.end,
    active_ms: 0,
    bytes_recv: b.vpn_recv,
    bytes_sent: b.vpn_sent,
  }))

  return (
    <Page
      title={t('Network')}
      description={t('Default network, VPN and per-app traffic')}
      actions={<DateRangeControl value={selection} onChange={setSelection} />}
    >
      {q.isPending && <LoadingState />}
      {q.isError && <ErrorState error={q.error} onRetry={() => void q.refetch()} />}
      {q.data && !d && <EmptyState>{t('No data yet. Start the collector from the sidebar.')}</EmptyState>}
      {d && (
        <>
          <div className="grid grid-cols-2 gap-(--gap) xl:grid-cols-4">
            <Stat
              label={t('Default network')}
              value={<UpDown recv={phys.recv} sent={phys.sent} />}
              sub={physNames || t('Physical adapters (Ethernet, Wi-Fi)')}
            />
            <Stat
              label={t('VPN network')}
              value={vpn.names ? <UpDown recv={vpn.recv} sent={vpn.sent} /> : t('No VPN in this period')}
              sub={vpn.names || t('Traffic routed through a VPN tunnel')}
            />
            <Stat
              label={t('Measured per app')}
              value={
                !measuring && noBytes ? t('Not measured') : <UpDown recv={d.bytes_recv} sent={d.bytes_sent} />
              }
              sub={
                d.protocols.length === 0
                  ? t('Payload bytes by transport')
                  : d.protocols
                      .map((p) => `${p.protocol.toUpperCase()} ${formatBytes(p.bytes_recv + p.bytes_sent)}`)
                      .join(' · ')
              }
            />
            <Stat
              label={t('Accuracy')}
              value={tunnels.length > 0 ? t('Reduced') : measuring ? t('Normal') : t('Limited')}
              sub={
                tunnels.length > 0
                  ? t('VPN active: {name}', { name: tunnels[0] ?? '' })
                  : measuring
                    ? t('Per-app ETW counters active')
                    : t('Per-app bytes need ETW permission')
              }
            />
          </div>
          <div className="grid grid-cols-1 gap-(--gap) xl:grid-cols-[2fr_1fr]">
            <div className="flex flex-col gap-(--gap)">
              <Card title={t('Default network')}>
                <BucketChart buckets={physSeries} unit={(q.data?.unit ?? 'day')} mode="network" />
              </Card>
              {vpn.names && (
                <Card title={t('VPN network')}>
                  <BucketChart buckets={vpnSeries} unit={(q.data?.unit ?? 'day')} mode="network" />
                </Card>
              )}
            </div>
            <LiveMonitor />
          </div>
          <div className="grid grid-cols-1 gap-(--gap) xl:grid-cols-2">
            <TopList title={t('Top apps by download')} apps={d.apps} field="bytes_recv" />
            <TopList title={t('Top apps by upload')} apps={d.apps} field="bytes_sent" />
          </div>
          <Card title={t('Top remote destinations')}>
            <DataTable
              caption={t('Remote addresses ranked by observed connections')}
              columns={DESTS}
              data={d.destinations}
              height={380}
              initialSort={[{ id: 'n', desc: true }]}
              empty={t('No remote connections in this period.')}
            />
            <p className="mt-2 text-[12px] text-fg-3">
              {t(
                t(
                  t(
                    'Ranked by connection count — bytes per destination are not measured. Hostnames are DNS evidence, not proof of the content accessed.',
                  ),
                ),
              )}
            </p>
          </Card>
        </>
      )}
    </Page>
  )
}
