import { formatDistanceToNowStrict } from 'date-fns'
import { useMemo } from 'react'
import { Card } from '../../components/ui/card'
import { DataTable, type ColumnDef } from '../../components/ui/data-table'
import { EmptyState } from '../../components/ui/states'
import { formatEndpoint, tcpStateLabel } from '../../lib/format'
import type { ConnectionView } from '../../lib/ipc'
import { dateLocale, t } from '../../lib/i18n'

/** Hostname wording reflects evidence strength; never "website visited". */
function HostCell({ host }: { host: ConnectionView['host'] }) {
  if (!host) return <span className="text-fg-3">—</span>
  return (
    <span className="flex min-w-0 flex-col leading-tight">
      <span className="truncate">{host.hostname}</span>
      <span className="text-[12px] text-fg-3">
        {host.same_app ? t('Observed DNS (this app)') : t('Observed DNS (other app)')}
      </span>
    </span>
  )
}

export function RecentConnections({ rows, compact = false }: { rows: ConnectionView[]; compact?: boolean }) {
  const columns = useMemo<ColumnDef<ConnectionView, unknown>[]>(() => {
    const all: (ColumnDef<ConnectionView, unknown> | false)[] = [
      { id: 'app', header: t('App'), accessorKey: 'display_name', meta: { width: 'minmax(110px,1fr)' } },
      {
        id: 'endpoint',
        header: t('Remote endpoint'),
        accessorFn: (c) => formatEndpoint(c.remote_address, c.remote_port),
        cell: (c) => <span className="font-mono text-[13px] text-fg-2">{c.getValue<string>()}</span>,
        meta: { width: 'minmax(150px,1.4fr)' },
      },
      !compact && {
        id: 'host',
        header: t('Hostname evidence'),
        accessorFn: (c) => c.host?.hostname ?? '',
        cell: (c) => <HostCell host={c.row.original.host} />,
        meta: { width: 'minmax(160px,1.4fr)' },
      },
      !compact && {
        id: 'state',
        header: t('State'),
        accessorFn: (c) => tcpStateLabel(c.state),
        cell: (c) => <span className="text-fg-2">{c.getValue<string>()}</span>,
        meta: { width: '110px' },
      },
      {
        id: 'last',
        header: t('Last seen'),
        accessorKey: 'last_seen_at',
        cell: (c) => (
          <span className="text-fg-3">
            {formatDistanceToNowStrict(c.getValue<number>(), { addSuffix: true, locale: dateLocale })}
          </span>
        ),
        meta: { width: '120px', align: 'right' },
      },
    ]
    return all.filter((c): c is ColumnDef<ConnectionView, unknown> => c !== false)
  }, [compact])

  return (
    <Card title={t('Recent connections')}>
      {rows.length === 0 ? (
        <EmptyState>{t('No remote connections observed.')}</EmptyState>
      ) : (
        <DataTable
          caption={t('Most recently observed remote connections')}
          columns={columns}
          data={rows}
          height={compact ? 240 : 460}
          initialSort={[{ id: 'last', desc: true }]}
        />
      )}
    </Card>
  )
}
